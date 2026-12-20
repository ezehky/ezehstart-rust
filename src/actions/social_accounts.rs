//! Social sign-in with Google, GitHub and Facebook. `laravel::auth::social` runs the OAuth
//! round trip (state, PKCE, token exchange, profile); Facebook is a driver of our own.
//!
//! An identity is matched by the provider's own id first, because that is the one thing that
//! can't change on the provider's side. An email links to an existing account only when the
//! provider vouches for it, or anyone who opened a provider account in somebody else's name
//! would walk into theirs. No token is kept: the provider is asked who someone is, once.
//!
//! Administrators are refused: a provider sign-in hands the account to whoever holds that
//! identity, on the provider's recovery rules rather than ours.

use laravel::auth::social::{self, Driver, Email, Profile, Tokens};
use laravel::db;
use laravel::http::client;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::Value;

use crate::actions::notifications;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, SocialProvider, User, UserConnectedAccount};

pub const ADMIN_REFUSAL: &str =
    "Administrator accounts can't use social sign-in. Please sign in with your password or a passkey.";

/// Who the provider says this is.
#[derive(Clone, Debug)]
pub struct Identity {
    pub id: String,
    pub name: Option<String>,
    pub nickname: Option<String>,
    pub email: Option<String>,
    /// Whether the provider checked the address belongs to them.
    pub email_verified: bool,
}

pub enum Resolution {
    SignIn(Box<User>),
    Register,
    Refused(String),
}

/// The providers offered right now: the site switch on, the provider's own switch on, and both
/// of its keys in `.env`. A provider with no keys would be a button that only reaches an error.
pub fn enabled_providers(config: &SiteConfig) -> Vec<SocialProvider> {
    SocialProvider::ALL
        .into_iter()
        .filter(|provider| is_enabled(config, *provider))
        .collect()
}

/// The sign-in buttons: each enabled provider's slug and name.
pub fn buttons(config: &SiteConfig) -> Value {
    enabled_providers(config)
        .into_iter()
        .map(|provider| serde_json::json!({ "slug": provider.slug(), "label": provider.label() }))
        .collect()
}

/// The security page's list: every enabled provider, plus any connected one since switched off,
/// so a member can still remove it.
pub async fn connections(user: &User, config: &SiteConfig) -> laravel::Result<Value> {
    let connected = user.connected_accounts().get().await?;

    Ok(SocialProvider::ALL
        .into_iter()
        .filter_map(|provider| {
            let connection = connected.iter().find(|connection| connection.provider == provider);
            (connection.is_some() || is_enabled(config, provider)).then(|| {
                serde_json::json!({
                    "slug": provider.slug(),
                    "label": provider.label(),
                    "connection": connection,
                })
            })
        })
        .collect())
}

pub fn is_enabled(config: &SiteConfig, provider: SocialProvider) -> bool {
    config.security.social_sign_in
        && !config.security.social_providers_off.contains(&provider)
        && credentials_set(provider)
}

pub fn is_configured(provider: SocialProvider) -> bool {
    credentials_set(provider)
}

/// Send the browser to the provider. The framework keeps the login's state in the session.
pub fn redirect(provider: SocialProvider) -> laravel::Result<Redirect> {
    social::redirect(provider.driver_name())
}

/// The identity behind a callback, or `None` when it doesn't check out: a cancelled consent
/// screen, a stale or forged state, or a provider that couldn't be reached all land here.
pub async fn identity(provider: SocialProvider) -> Option<Identity> {
    match social::user(provider.driver_name()).await {
        Ok(user) => Some(Identity {
            id: user.id,
            name: user.name,
            nickname: user.nickname,
            email_verified: user.email.as_ref().is_some_and(|email| email.verified),
            email: user.email.map(|email| email.address),
        }),
        Err(social::Error::Denied | social::Error::InvalidState) => None,
        Err(error) => {
            tracing::warn!(%error, provider = provider.slug(), "Social sign-in could not be completed");
            None
        }
    }
}

/// Which account a guest's identity signs in to, if any.
pub async fn resolve(provider: SocialProvider, identity: &Identity, request: &Request) -> laravel::Result<Resolution> {
    if let Some(connection) = find(provider, &identity.id).await? {
        let Some(user) = User::find(connection.user_id).await? else {
            return Ok(Resolution::Refused(failed()));
        };
        // A link made before the account was promoted stops working the moment it was...
        if user.is_admin() {
            return Ok(Resolution::Refused(ADMIN_REFUSAL.into()));
        }

        update!(UserConnectedAccount::query().filter(UserConnectedAccount::id.eq(connection.id)) {
            nickname: nickname(identity),
            email: identity.email.clone(),
            last_used_at: Some(laravel::now()),
        })
        .await?;

        return Ok(Resolution::SignIn(Box::new(user)));
    }

    let Some(email) = identity.email.as_deref() else {
        return Ok(Resolution::Refused(format!(
            "Your {} account didn't share an email address, so we can't sign you in with it.",
            provider.label()
        )));
    };

    let Some(user) = User::first_where(User::email.eq(email.to_lowercase())).await? else {
        return Ok(Resolution::Register);
    };
    if user.is_admin() {
        return Ok(Resolution::Refused(ADMIN_REFUSAL.into()));
    }
    if !identity.email_verified {
        return Ok(Resolution::Refused(format!(
            "An account already uses this email. Sign in with your password, then connect {} from your security page.",
            provider.label()
        )));
    }
    // Whoever registered an address they never proved is the one who knows its password. The
    // provider just proved who owns it, so that password and every session it opened go...
    if !user.has_verified_email() {
        claim_unverified(&user).await?;
    }

    Ok(match link(&user, provider, identity, request).await? {
        Ok(()) => Resolution::SignIn(Box::new(user)),
        Err(refusal) => Resolution::Refused(refusal),
    })
}

/// A new member from a provider identity, with no password. The address arrives verified when
/// the provider vouches for it.
pub async fn register(provider: SocialProvider, identity: &Identity, request: &Request) -> laravel::Result<User> {
    let name = identity
        .name
        .clone()
        .or_else(|| identity.nickname.clone())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| "New member".into());
    let email = identity.email.clone().unwrap_or_default().to_lowercase();
    let verified_at = identity.email_verified.then(laravel::now);

    let user = db::transaction(async |_| {
        let user = create!(User {
            name: &name,
            email: &email,
            email_verified_at: verified_at,
        })
        .await?;

        create!(UserConnectedAccount {
            user_id: user.id,
            provider,
            provider_id: &identity.id,
            nickname: nickname(identity),
            email: identity.email.clone(),
            last_used_at: Some(laravel::now()),
        })
        .await?;

        Ok(user)
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::Register,
        format!("Created an account with {}.", provider.label()),
    )
    .by(&user)
    .from(request)
    .save()
    .await?;

    Ok(user)
}

/// Attach an identity to an account. Refused, with the reason, when another account holds it.
pub async fn link(
    user: &User,
    provider: SocialProvider,
    identity: &Identity,
    request: &Request,
) -> laravel::Result<Result<(), String>> {
    if let Some(existing) = find(provider, &identity.id).await?
        && existing.user_id != user.id
    {
        return Ok(Err(format!(
            "That {} account is already connected to another account.",
            provider.label()
        )));
    }

    UserConnectedAccount::update_or_create(
        UserConnectedAccount::user_id.eq(user.id) & UserConnectedAccount::provider.eq(provider),
        create!(UserConnectedAccount {
            user_id: user.id,
            provider,
            provider_id: &identity.id,
            nickname: nickname(identity),
            email: identity.email.clone(),
            last_used_at: Some(laravel::now()),
        }),
    )
    .await?;

    ActivityLog::entry(
        ActivityAction::SocialAccountLink,
        format!("Connected {}.", provider.label()),
    )
    .by(user)
    .from(request)
    .save()
    .await?;
    notifications::security_alert(user, &format!("{} was connected to your account.", provider.label())).await;

    Ok(Ok(()))
}

/// Why this provider can't be detached, if it can't: it is the only way in to an account with
/// no password and no passkey.
pub async fn unlink_refusal(user: &User) -> laravel::Result<Option<String>> {
    if user.has_password() || user.passkeys().exists().await? || user.connected_accounts().count().await? > 1 {
        return Ok(None);
    }

    Ok(Some(
        "This is the only way you can sign in. Set a password first, then disconnect it.".into(),
    ))
}

/// Detach a provider. `false` when it wasn't connected.
pub async fn unlink(user: &User, provider: SocialProvider, request: &Request) -> laravel::Result<bool> {
    let deleted = UserConnectedAccount::query()
        .filter(UserConnectedAccount::user_id.eq(user.id))
        .filter(UserConnectedAccount::provider.eq(provider))
        .delete()
        .await?;
    if deleted == 0 {
        return Ok(false);
    }

    ActivityLog::entry(
        ActivityAction::SocialAccountUnlink,
        format!("Disconnected {}.", provider.label()),
    )
    .by(user)
    .from(request)
    .save()
    .await?;
    notifications::security_alert(
        user,
        &format!("{} was disconnected from your account.", provider.label()),
    )
    .await;

    Ok(true)
}

async fn claim_unverified(user: &User) -> laravel::Result<()> {
    update!(User::query().filter(User::id.eq(user.id)) {
        password: None::<laravel::hash::PasswordHash>,
        email_verified_at: Some(laravel::now()),
        remember_token: None::<laravel::auth::RememberToken>,
    })
    .await?;
    db::table("sessions")
        .filter(db::col("user_id").eq(user.id))
        .delete()
        .await?;

    Ok(())
}

pub fn failed() -> String {
    "We couldn't complete that sign-in. Please try again.".into()
}

async fn find(provider: SocialProvider, provider_id: &str) -> laravel::Result<Option<UserConnectedAccount>> {
    UserConnectedAccount::first_where(
        UserConnectedAccount::provider.eq(provider) & UserConnectedAccount::provider_id.eq(provider_id),
    )
    .await
}

fn nickname(identity: &Identity) -> Option<String> {
    identity.nickname.clone().or_else(|| identity.name.clone())
}

fn credentials_set(provider: SocialProvider) -> bool {
    let config = laravel::config();

    config
        .social
        .client(provider.slug())
        .is_some_and(|client| !client.client_id.trim().is_empty() && !client.client_secret.trim().is_empty())
}

/// Facebook isn't one of the framework's drivers. It sends no verified flag, but only ever
/// hands over an address the account has confirmed.
pub struct Facebook;

impl Driver for Facebook {
    fn authorize_url(&self) -> String {
        "https://www.facebook.com/v19.0/dialog/oauth".to_owned()
    }

    fn token_url(&self) -> String {
        "https://graph.facebook.com/v19.0/oauth/access_token".to_owned()
    }

    fn scopes(&self) -> &[&str] {
        &["email", "public_profile"]
    }

    async fn user(&self, tokens: &Tokens<'_>) -> Result<Profile, social::Error> {
        let user: Value = client::get("https://graph.facebook.com/v19.0/me")
            .query([("fields", "id,name,email")])
            .token(tokens.access_token())
            .timeout(10.seconds())
            .ensure_successful()
            .await
            .and_then(|response| response.json())
            .map_err(|error| social::Error::Provider(error.to_string()))?;

        Ok(Profile {
            id: user["id"].as_str().unwrap_or_default().to_owned(),
            name: user["name"].as_str().map(str::to_owned),
            nickname: None,
            email: user["email"].as_str().map(|address| Email {
                address: address.to_owned(),
                verified: true,
            }),
            avatar: None,
            raw: user,
        })
    }
}
