use app::actions::account_deletion;
use app::models::{ActivityAction, ActivityLog, Passkey, SiteConfig, User, UserStatus};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ciborium::Value as Cbor;
use laravel::model::update;
use laravel::testing::prelude::*;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const ORIGIN: &str = "https://example.test";
const RP_ID: &str = "example.test";

fn app() -> Application {
    app::testing::configure().with_envs([("APP_URL", ORIGIN)]).create()
}

/// A platform authenticator in software: one P-256 key, user verification always performed.
/// Enough of WebAuthn to run the real ceremonies against the server.
struct SoftKey {
    signing: SigningKey,
    credential_id: Vec<u8>,
    user_handle: Vec<u8>,
    counter: u32,
}

impl SoftKey {
    fn new() -> Self {
        let mut seed = [7u8; 32];
        seed[0] = rand_byte();
        Self {
            signing: SigningKey::from_slice(&Sha256::digest(seed)).unwrap(),
            credential_id: Sha256::digest([seed[0], 1]).to_vec(),
            user_handle: Vec::new(),
            counter: 0,
        }
    }

    fn client_data(kind: &str, options: &Value) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "type": kind,
            "challenge": options["challenge"],
            "origin": ORIGIN,
            "crossOrigin": false,
        }))
        .unwrap()
    }

    /// Answer a registration challenge the way a browser hands it to the page.
    fn register(&mut self, options: &Value) -> String {
        self.user_handle = URL_SAFE_NO_PAD.decode(options["user"]["id"].as_str().unwrap()).unwrap();

        let point = self.signing.verifying_key().to_encoded_point(false);
        let cose = Cbor::Map(vec![
            (Cbor::Integer(1.into()), Cbor::Integer(2.into())),
            (Cbor::Integer(3.into()), Cbor::Integer((-7).into())),
            (Cbor::Integer((-1).into()), Cbor::Integer(1.into())),
            (Cbor::Integer((-2).into()), Cbor::Bytes(point.x().unwrap().to_vec())),
            (Cbor::Integer((-3).into()), Cbor::Bytes(point.y().unwrap().to_vec())),
        ]);
        let mut cose_bytes = Vec::new();
        ciborium::into_writer(&cose, &mut cose_bytes).unwrap();

        let mut auth_data = self.auth_data_head(0x45);
        auth_data.extend([0u8; 16]);
        auth_data.extend((self.credential_id.len() as u16).to_be_bytes());
        auth_data.extend(&self.credential_id);
        auth_data.extend(cose_bytes);

        let attestation = Cbor::Map(vec![
            (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
            (Cbor::Text("attStmt".into()), Cbor::Map(vec![])),
            (Cbor::Text("authData".into()), Cbor::Bytes(auth_data)),
        ]);
        let mut attestation_bytes = Vec::new();
        ciborium::into_writer(&attestation, &mut attestation_bytes).unwrap();

        let id = URL_SAFE_NO_PAD.encode(&self.credential_id);
        json!({
            "id": id,
            "rawId": id,
            "type": "public-key",
            "response": {
                "attestationObject": URL_SAFE_NO_PAD.encode(attestation_bytes),
                "clientDataJSON": URL_SAFE_NO_PAD.encode(Self::client_data("webauthn.create", options)),
            },
            "extensions": {},
        })
        .to_string()
    }

    /// Sign a sign-in challenge.
    fn sign(&mut self, options: &Value) -> String {
        self.counter += 1;
        let auth_data = self.auth_data_head(0x05);
        let client_data = Self::client_data("webauthn.get", options);

        let mut signed = auth_data.clone();
        signed.extend(Sha256::digest(&client_data));
        let signature: Signature = self.signing.sign(&signed);

        let id = URL_SAFE_NO_PAD.encode(&self.credential_id);
        json!({
            "id": id,
            "rawId": id,
            "type": "public-key",
            "response": {
                "authenticatorData": URL_SAFE_NO_PAD.encode(auth_data),
                "clientDataJSON": URL_SAFE_NO_PAD.encode(client_data),
                "signature": URL_SAFE_NO_PAD.encode(signature.to_der()),
                "userHandle": URL_SAFE_NO_PAD.encode(&self.user_handle),
            },
            "extensions": {},
        })
        .to_string()
    }

    /// rpIdHash, flags (UP, UV, and AT when a key is attached) and the sign counter.
    fn auth_data_head(&self, flags: u8) -> Vec<u8> {
        let mut data = Sha256::digest(RP_ID.as_bytes()).to_vec();
        data.push(flags);
        data.extend(self.counter.to_be_bytes());
        data
    }
}

fn rand_byte() -> u8 {
    use std::sync::atomic::{AtomicU8, Ordering};
    static NEXT: AtomicU8 = AtomicU8::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Enrol a key on the account through the security screen, as the page does.
async fn enrol(app: &Application, user: &User, key: &mut SoftKey, name: &str) {
    let challenge = app.post("/app/security/passkey-challenges").acting_as(user).await;
    challenge.assert_ok();
    let credential = key.register(&challenge.json());

    app.post("/app/security/passkeys")
        .acting_as(user)
        .with_cookies_from(&challenge)
        .from("/app/security")
        .json(json!({ "name": name, "credential": credential }))
        .await
        .assert_redirect_back_without_errors();
}

/// The sign-in page's ceremony: fetch a challenge, sign it, post the answer.
async fn sign_in(app: &Application, key: &mut SoftKey) -> laravel::testing::TestResponse {
    let challenge = app.post("/passkey-challenges").await;
    challenge.assert_ok();
    let credential = key.sign(&challenge.json());

    app.post("/passkey-session")
        .with_cookies_from(&challenge)
        .from("/login")
        .json(json!({ "credential": credential }))
        .await
}

#[laravel::test(app = app)]
async fn an_enrolled_passkey_signs_in_and_both_ends_are_logged(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mut key = SoftKey::new();

    enrol(&app, &member, &mut key, "Work laptop").await;

    let passkey = Passkey::query().first_or_fail().await?;
    assert_eq!(passkey.user_id, member.id);
    assert_eq!(passkey.name, "Work laptop");
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::PasskeyCreate))
            .await?
            .is_some()
    );

    sign_in(&app, &mut key)
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&member);

    let login = ActivityLog::query()
        .filter(ActivityLog::action.eq(ActivityAction::Login))
        .first_or_fail()
        .await?;
    assert_eq!(login.description, "Signed in with a passkey.");
    assert!(passkey.fresh().await?.unwrap().last_used_at.is_some());

    Ok(())
}

#[laravel::test(app = app)]
async fn the_challenges_demand_user_verification_and_a_discoverable_key(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    let enrolment = app
        .post("/app/security/passkey-challenges")
        .acting_as(&member)
        .await
        .json();
    assert_eq!(enrolment["authenticatorSelection"]["userVerification"], "required");
    assert_eq!(enrolment["authenticatorSelection"]["residentKey"], "required");
    assert_eq!(enrolment["rp"]["id"], RP_ID);

    let sign_in = app.post("/passkey-challenges").await.json();
    assert_eq!(sign_in["userVerification"], "required");
    assert!(
        sign_in
            .get("allowCredentials")
            .is_none_or(|list| list.as_array().is_some_and(Vec::is_empty))
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn an_answer_is_good_once(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mut key = SoftKey::new();
    enrol(&app, &member, &mut key, "Phone").await;

    let challenge = app.post("/passkey-challenges").await;
    let credential = key.sign(&challenge.json());
    let first = app
        .post("/passkey-session")
        .with_cookies_from(&challenge)
        .json(json!({ "credential": credential }))
        .await;
    first.assert_redirect_to("/dashboard");

    // The challenge was pulled, so the same answer has nothing left to be checked against.
    app.post("/passkey-session")
        .with_cookies_from(&challenge)
        .json(json!({ "credential": credential }))
        .await
        .assert_invalid(&["passkey"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = app)]
async fn an_unknown_key_is_refused(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mut enrolled = SoftKey::new();
    enrol(&app, &member, &mut enrolled, "Phone").await;

    // Same handle and credential id as the real key, but a different private key.
    let mut forger = SoftKey::new();
    forger.credential_id = enrolled.credential_id.clone();
    forger.user_handle = enrolled.user_handle.clone();

    sign_in(&app, &mut forger)
        .await
        .assert_invalid(&["passkey"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = app)]
async fn a_suspended_account_cannot_use_its_passkey(app: Application) -> laravel::Result<()> {
    let mut member = User::factory().create().await?;
    let mut key = SoftKey::new();
    enrol(&app, &member, &mut key, "Phone").await;
    update!(member {
        status: UserStatus::Suspended
    })
    .await?;

    sign_in(&app, &mut key)
        .await
        .assert_invalid(&["passkey"])
        .assert_guest();

    Ok(())
}

#[laravel::test(app = app)]
async fn the_switch_closes_sign_in_and_enrolment(app: Application) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.security.passkeys = false;
    config.save().await?;
    let member = User::factory().create().await?;

    app.get("/login").await.assert_inertia().equals("passkeys", false);
    app.post("/passkey-challenges").await.assert_not_found();
    app.post("/passkey-session")
        .json(json!({ "credential": "{}" }))
        .await
        .assert_not_found();
    app.post("/app/security/passkey-challenges")
        .acting_as(&member)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = app)]
async fn a_member_removes_only_their_own_keys(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    let mut mine = SoftKey::new();
    let mut theirs = SoftKey::new();
    enrol(&app, &member, &mut mine, "Mine").await;
    enrol(&app, &other, &mut theirs, "Theirs").await;
    let mine = Passkey::first_where(Passkey::name.eq("Mine")).await?.unwrap();
    let theirs = Passkey::first_where(Passkey::name.eq("Theirs")).await?.unwrap();

    app.get("/app/security")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("passkeys.keys", 1)
        .equals("passkeys.keys.0.name", "Mine");

    app.delete(format!("/app/security/passkeys/{}", theirs.id))
        .acting_as(&member)
        .await
        .assert_not_found();

    app.delete(format!("/app/security/passkeys/{}", mine.id))
        .acting_as(&member)
        .from("/app/security")
        .await
        .assert_redirect_back();

    assert!(mine.fresh().await?.is_none());
    assert!(theirs.fresh().await?.is_some());
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::PasskeyDelete))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test(app = app)]
async fn an_anonymized_account_loses_its_keys(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mut key = SoftKey::new();
    enrol(&app, &member, &mut key, "Phone").await;

    account_deletion::anonymize(member).await?;

    assert_eq!(Passkey::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = app)]
async fn a_passkey_alone_opens_an_account_that_then_signs_in_with_it(app: Application) -> laravel::Result<()> {
    let mut key = SoftKey::new();
    let details = json!({ "name": "Ada", "email": "ada@example.test", "agreed_to_terms": true });

    let challenge = app.post("/register/passkey-challenges").json(details.clone()).await;
    challenge.assert_ok();
    let credential = key.register(&challenge.json());

    let mut answer = details.clone();
    answer["credential"] = credential.into();
    app.post("/register/passkey")
        .with_cookies_from(&challenge)
        .from("/register")
        .json(answer)
        .await
        .assert_redirect_to("/email/verify")
        .assert_authenticated();

    let user = User::first_where(User::email.eq("ada@example.test"))
        .await?
        .expect("account created");
    assert!(!user.has_password());
    assert_eq!(Passkey::query().first_or_fail().await?.user_id, user.id);

    app.post("/logout").acting_as(&user).await;
    sign_in(&app, &mut key).await.assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test(app = app)]
async fn an_answer_for_another_address_creates_nothing(app: Application) -> laravel::Result<()> {
    let mut key = SoftKey::new();

    let challenge = app
        .post("/register/passkey-challenges")
        .json(json!({ "name": "Ada", "email": "ada@example.test", "agreed_to_terms": true }))
        .await;
    let credential = key.register(&challenge.json());

    app.post("/register/passkey")
        .with_cookies_from(&challenge)
        .from("/register")
        .json(json!({ "name": "Ada", "email": "eve@example.test", "agreed_to_terms": true, "credential": credential }))
        .await
        .assert_invalid(&["passkey"]);

    app.assert_database_count("users", 0).await;

    Ok(())
}

#[laravel::test(app = app)]
async fn passkey_sign_up_needs_its_details_first(app: Application) -> laravel::Result<()> {
    app.post("/register/passkey-challenges")
        .json(json!({ "name": "Ada", "email": "not-an-address" }))
        .await
        .assert_invalid(&["email", "agreed_to_terms"]);

    Ok(())
}
