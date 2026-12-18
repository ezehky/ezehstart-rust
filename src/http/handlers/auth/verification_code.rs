use laravel::mail;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::OneTimeCode;
use crate::mail::VerificationCode;
use crate::models::User;

/// Send a fresh verification code, no sooner than the resend window allows.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::back());
    }

    let verification = OneTimeCode::email_verification(&user);
    let wait = verification.seconds_until_resend().await?;

    if wait > 0 {
        invalid!(code => format!("Please wait {wait} seconds before asking for another code."));
    }

    let code = verification.issue().await?;

    mail::to(&user)
        .send(VerificationCode {
            name: user.name.clone(),
            code,
            minutes: verification.lifetime_minutes(),
        })
        .await?;

    Ok(Redirect::back().with("status", "A new code is on its way."))
}
