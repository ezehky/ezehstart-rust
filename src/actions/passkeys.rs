//! Passkeys: WebAuthn key pairs held on the account holder's device.
//!
//! `webauthn_rs` does the cryptography. This module signs people in the way the rest of the app
//! does (status check, throttle and audit trail live with the caller) and keeps the ceremony
//! state in the session, one key per ceremony, so enrolling a key can't overwrite a sign-in that
//! is half-way through. State is pulled rather than read, so an answer is checked once.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use webauthn_rs::prelude::{
    DiscoverableAuthentication, DiscoverableKey, Passkey as Credential, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, Url, Uuid, Webauthn, WebauthnBuilder,
};

use crate::actions::notifications;
use crate::models::{ActivityAction, ActivityLog, Passkey, SiteConfig, User};

const REGISTRATION_KEY: &str = "passkeys.registration";
const AUTHENTICATION_KEY: &str = "passkeys.authentication";
const SIGNUP_KEY: &str = "passkeys.signup";

#[derive(Serialize, Deserialize)]
struct PendingSignup {
    email: String,
    handle: Uuid,
    state: PasskeyRegistration,
}

/// A key made during sign-up, checked and ready to keep once its account exists.
pub struct NewKey {
    credential_id: String,
    handle: Uuid,
    credential: String,
}

#[derive(Serialize, Deserialize)]
struct PendingRegistration {
    handle: Uuid,
    state: PasskeyRegistration,
}

pub async fn is_available() -> laravel::Result<bool> {
    Ok(SiteConfig::load().await?.security.passkeys)
}

/// The options the browser needs to create a key for this account. The device is asked for a
/// discoverable key with user verification, because sign-in offers no address to look one up by
/// and skips the TOTP prompt: the fingerprint, face or PIN is the second factor.
pub async fn registration_options(user: &User, session: &Session) -> laravel::Result<Value> {
    let existing = user.passkeys().get().await?;
    let handle = existing
        .first()
        .and_then(|passkey| Uuid::parse_str(&passkey.user_handle).ok())
        .unwrap_or_else(Uuid::new_v4);
    let exclude = existing
        .iter()
        .filter_map(|passkey| URL_SAFE_NO_PAD.decode(&passkey.credential_id).ok())
        .collect::<Vec<_>>();

    let (challenge, state) = webauthn()
        .await?
        .start_passkey_registration(handle, &user.email, &user.name, Some(exclude))
        .map_err(failed)?;

    session.put(REGISTRATION_KEY, PendingRegistration { handle, state });

    discoverable(challenge.public_key)
}

/// The options for a key on an account that doesn't exist yet: sign-up with no password. The
/// address is kept with the challenge, so an answer for another address creates nothing.
pub async fn signup_options(name: &str, email: &str, session: &Session) -> laravel::Result<Value> {
    let handle = Uuid::new_v4();
    let (challenge, state) = webauthn()
        .await?
        .start_passkey_registration(handle, email, name, None)
        .map_err(failed)?;

    session.put(
        SIGNUP_KEY,
        PendingSignup {
            email: email.to_owned(),
            handle,
            state,
        },
    );

    discoverable(challenge.public_key)
}

/// Check a sign-up answer. `None` for a cancelled prompt, an expired challenge, another
/// address, or a key already registered here.
pub async fn finish_signup(session: &Session, email: &str, credential: &str) -> laravel::Result<Option<NewKey>> {
    let Some(pending) = session
        .pull::<PendingSignup>(SIGNUP_KEY)
        .filter(|pending| pending.email == email)
    else {
        return Ok(None);
    };
    let Ok(answer) = serde_json::from_str::<RegisterPublicKeyCredential>(credential) else {
        return Ok(None);
    };
    let key = match webauthn().await?.finish_passkey_registration(&answer, &pending.state) {
        Ok(key) => key,
        Err(error) => {
            tracing::warn!(%error, "passkey sign-up failed");
            return Ok(None);
        }
    };

    let credential_id = URL_SAFE_NO_PAD.encode(key.cred_id());
    if Passkey::query()
        .filter(Passkey::credential_id.eq(&credential_id))
        .exists()
        .await?
    {
        return Ok(None);
    }

    Ok(Some(NewKey {
        credential_id,
        handle: pending.handle,
        credential: serde_json::to_string(&key)?,
    }))
}

/// Keep a sign-up key on the account just made for it.
pub async fn keep(user: &User, key: NewKey) -> laravel::Result<Passkey> {
    create!(Passkey {
        user_id: user.id,
        name: "Passkey",
        credential_id: key.credential_id,
        user_handle: key.handle.to_string(),
        credential: key.credential,
    })
    .await
}

/// Sign-in offers no address to find a key by, so every key must be discoverable.
fn discoverable(public_key: impl Serialize) -> laravel::Result<Value> {
    let mut options = serde_json::to_value(public_key)?;
    options["authenticatorSelection"]["residentKey"] = "required".into();
    options["authenticatorSelection"]["requireResidentKey"] = true.into();

    Ok(options)
}

/// Check the device's answer and keep the public key. `None` when it doesn't check out: a
/// cancelled prompt, an expired challenge or a key made for another site all land here.
pub async fn register(
    user: &User,
    session: &Session,
    credential: &str,
    name: &str,
    request: &Request,
) -> laravel::Result<Option<Passkey>> {
    let Some(pending) = session.pull::<PendingRegistration>(REGISTRATION_KEY) else {
        return Ok(None);
    };
    let Ok(answer) = serde_json::from_str::<RegisterPublicKeyCredential>(credential) else {
        return Ok(None);
    };
    let key = match webauthn().await?.finish_passkey_registration(&answer, &pending.state) {
        Ok(key) => key,
        Err(error) => {
            tracing::warn!(user = user.id, %error, "passkey enrolment failed");
            return Ok(None);
        }
    };

    let credential_id = URL_SAFE_NO_PAD.encode(key.cred_id());
    if Passkey::query()
        .filter(Passkey::credential_id.eq(&credential_id))
        .exists()
        .await?
    {
        return Ok(None);
    }

    let passkey = create!(Passkey {
        user_id: user.id,
        name: name.trim().chars().take(100).collect::<String>(),
        credential_id: credential_id,
        user_handle: pending.handle.to_string(),
        credential: serde_json::to_string(&key)?,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::PasskeyCreate,
        format!("Added the passkey \"{}\".", passkey.name),
    )
    .by(user)
    .from(request)
    .save()
    .await?;
    notifications::security_alert(user, &format!("The passkey \"{}\" was added.", passkey.name)).await;

    Ok(Some(passkey))
}

/// The challenge for a sign-in. No allow-list: the browser offers whichever keys it holds for
/// this site, and the account is found from the one that answers.
pub async fn authentication_options(session: &Session) -> laravel::Result<Value> {
    let (challenge, state) = webauthn().await?.start_discoverable_authentication().map_err(failed)?;

    session.put(AUTHENTICATION_KEY, state);

    // Only the publicKey half: the library asks for conditional (autofill) mediation, and this
    // ceremony starts from a button.
    Ok(serde_json::to_value(challenge.public_key)?)
}

/// The account whose key signed the challenge, or `None`. The key's handle must match the one
/// stored beside it, so a credential id copied onto another device's answer finds nothing.
pub async fn authenticate(session: &Session, credential: &str) -> laravel::Result<Option<User>> {
    let Some(state) = session.pull::<DiscoverableAuthentication>(AUTHENTICATION_KEY) else {
        return Ok(None);
    };
    let Ok(answer) = serde_json::from_str::<PublicKeyCredential>(credential) else {
        return Ok(None);
    };

    let webauthn = webauthn().await?;
    let Ok((handle, credential_id)) = webauthn.identify_discoverable_authentication(&answer) else {
        return Ok(None);
    };
    let Some(mut passkey) = Passkey::query()
        .filter(Passkey::credential_id.eq(URL_SAFE_NO_PAD.encode(credential_id)))
        .filter(Passkey::user_handle.eq(handle.to_string()))
        .first()
        .await?
    else {
        return Ok(None);
    };
    let mut key: Credential = serde_json::from_str(&passkey.credential)?;

    #[allow(deprecated)]
    let result = match webauthn.finish_discoverable_authentication(&answer, state, &[DiscoverableKey::from(&key)]) {
        Ok(result) => result,
        Err(error) => {
            tracing::warn!(passkey = passkey.id, %error, "passkey sign-in failed");
            return Ok(None);
        }
    };

    // A counter that went backwards may be a cloned key; the library refuses it above. Keep the
    // new one so the next answer is held to it.
    key.update_credential(&result);
    update!(passkey {
        credential: serde_json::to_string(&key)?,
        last_used_at: Some(laravel::now().timestamp()),
    })
    .await?;

    User::find(passkey.user_id).await
}

/// Remove one of this account's keys. `false` for somebody else's, which is left alone.
pub async fn delete(user: &User, passkey: Passkey, request: &Request) -> laravel::Result<bool> {
    if passkey.user_id != user.id {
        return Ok(false);
    }
    let name = passkey.name.clone();
    passkey.delete().await?;

    ActivityLog::entry(
        ActivityAction::PasskeyDelete,
        format!("Removed the passkey \"{name}\"."),
    )
    .by(user)
    .from(request)
    .save()
    .await?;
    notifications::security_alert(user, &format!("The passkey \"{name}\" was removed.")).await;

    Ok(true)
}

/// The relying party is this site: its host is the id every key is bound to, so a key made for
/// a look-alike domain can't sign in here.
async fn webauthn() -> laravel::Result<Webauthn> {
    let origin = Url::parse(&laravel::config().app.url).map_err(|error| laravel::Error::msg(error.to_string()))?;
    let rp_id = origin
        .host_str()
        .ok_or_else(|| laravel::Error::msg("APP_URL has no host for passkeys"))?
        .to_owned();
    let name = SiteConfig::load().await?.general.name;

    WebauthnBuilder::new(&rp_id, &origin)
        .and_then(|builder| builder.rp_name(&name).build())
        .map_err(failed)
}

fn failed(error: webauthn_rs::prelude::WebauthnError) -> laravel::Error {
    laravel::Error::msg(format!("passkey ceremony could not start: {error}"))
}
