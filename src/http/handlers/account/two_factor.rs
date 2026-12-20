use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::reauthentication::{self, Purpose};
use crate::actions::two_factor;
use crate::models::{SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ConfirmTwoFactor {
    #[validate(required, max_length(10))]
    code: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct DisableTwoFactor {
    password: Option<Password>,
    #[validate(digits(6))]
    email_code: Option<String>,
}

/// Start enrolment: a fresh secret the Security page shows as a QR code until it's confirmed.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    ensure_available().await?;

    let current = user.two_factor().first().await?;
    laravel::abort_if(current.is_some_and(|two_factor| two_factor.is_confirmed()), 409)?;

    two_factor::begin(&user).await?;

    Ok(Redirect::back())
}

/// The first good code switches it on. The recovery codes are flashed once and never served again.
pub async fn update(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    ensure_available().await?;

    let form = request.validate::<ConfirmTwoFactor>().await?;

    let Some(codes) = two_factor::confirm(&user, &form.code, &request).await? else {
        invalid!(code => "That code is not valid. Check your authenticator app and try again.");
    };

    Ok(Redirect::back()
        .with("status", "Two-factor authentication is on. Save your recovery codes.")
        .with("recoveryCodes", codes))
}

/// Turning it off asks for the password; backing out of an unconfirmed enrolment doesn't,
/// since nothing was protected by it yet.
pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let Some(current) = user.two_factor().first().await? else {
        return Ok(Redirect::back());
    };

    if !current.is_confirmed() {
        current.delete().await?;

        return Ok(Redirect::back());
    }

    let form = request.validate::<DisableTwoFactor>().await?;
    reauthentication::confirm(
        &user,
        form.password.as_ref(),
        form.email_code.as_deref(),
        Purpose::DisableTwoFactor,
        "password",
    )
    .await?;
    two_factor::disable(&user, &request).await?;

    Ok(Redirect::back().with("status", "Two-factor authentication has been turned off."))
}

/// Switching two-factor off for the site closes enrolment, not just the button...
pub async fn ensure_available() -> laravel::Result<()> {
    laravel::abort_unless(SiteConfig::load().await?.security.two_factor, 404)
}
