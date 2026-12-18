use laravel::inertia::{self, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::OneTimeCode;
use crate::http::handlers::dashboard;
use crate::models::{ActivityAction, ActivityLog, User};

#[laravel::input]
#[validate(authenticated)]
pub struct VerifyEmail {
    #[validate(required, digits(6))]
    code: String,
}

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Response> {
    if user.has_verified_email() {
        return Ok(redirect!(dashboard::show).into_response());
    }

    let resend_in = OneTimeCode::email_verification(&user).seconds_until_resend().await?;

    Ok(inertia::render(
        "auth/VerifyEmail",
        props! { email => &user.email, resendIn => resend_in },
    )
    .into_response())
}

pub async fn store(Authenticated(mut user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<VerifyEmail>().await?;

    if user.has_verified_email() {
        return Ok(redirect!(dashboard::show));
    }

    if !OneTimeCode::email_verification(&user).verify(&form.code).await? {
        invalid!(code => "That code is incorrect or has expired.");
    }

    update!(user {
        email_verified_at: laravel::now()
    })
    .await?;

    ActivityLog::entry(ActivityAction::EmailVerified, "Verified their email address.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    Ok(redirect!(dashboard::show).with("status", "Your email address is verified."))
}
