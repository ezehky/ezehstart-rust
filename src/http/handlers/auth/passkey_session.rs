use laravel::auth::Auth;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions::passkeys;
use crate::http::handlers::dashboard;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

#[laravel::input]
#[validate(anyone)]
pub struct PasskeySignIn {
    #[validate(required, max_length(16384))]
    credential: String,
    #[serde(default)]
    remember: bool,
}

/// Sign in with the key that answered. No two-factor prompt afterwards: the challenge demands
/// user verification, so the device already asked for a fingerprint, face or PIN. The key is
/// something the person has and the unlock something they are or know.
pub async fn store(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    laravel::abort_unless(passkeys::is_available().await?, 404)?;

    let form = request.validate::<PasskeySignIn>().await?;
    let security = SiteConfig::load().await?.security;

    // By client alone: there is no address on this path, and a browser replaying signed
    // garbage should run out of tries like any other.
    let key = format!("passkey:{}", request.ip());
    let limit = Limit::per(
        security.login_max_attempts.max(1),
        i64::from(security.login_decay_seconds.max(1)).seconds(),
    );
    if let Err(error) = rate_limit::attempt(&key, limit).await? {
        let seconds = error.retry_after().as_secs().max(1);
        invalid!(passkey => format!("Too many sign-in attempts. Please try again in {seconds} seconds."));
    }

    let Some(user) = passkeys::authenticate(&session, &form.credential).await? else {
        invalid!(passkey => "That passkey wasn't recognised. It may have been removed from your account.");
    };
    if let Some(message) = user.status.blocked_message() {
        invalid!(passkey => message);
    }

    auth.login(&user).remember(form.remember).await?;
    rate_limit::clear(&key).await?;

    ActivityLog::entry(ActivityAction::Login, "Signed in with a passkey.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::intended(dashboard::show, ()))
}
