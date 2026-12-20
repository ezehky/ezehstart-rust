use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{OneTimeCode, captcha, passwords};
use crate::http::handlers::auth::session;
use crate::mail::PasswordResetCode;
use crate::models::{ActivityAction, ActivityLog, User, UserStatus};

#[laravel::input]
#[validate(anyone)]
pub struct RequestCode {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[serde(default)]
    captcha: Option<String>,
}

#[laravel::query]
pub struct ResetQuery {
    email: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct ResetPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, digits(6))]
    code: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/ForgotPassword", ())
}

/// Every well-formed address gets the same reply, and only a real account gets a code, so the
/// form never says whether an address is registered.
pub async fn store(request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<RequestCode>().await?;
    captcha::check(form.captcha.as_deref(), &request).await?;

    let reset = OneTimeCode::password_reset(&form.email);
    let wait = reset.seconds_until_resend().await?;

    if wait > 0 {
        invalid!(email => format!("Please wait {wait} seconds before asking for another code."));
    }

    let code = reset.issue().await?;

    let user = User::query()
        .filter(User::email.eq(&form.email))
        .filter(User::status.eq(UserStatus::Active))
        .first()
        .await?;

    if let Some(user) = user {
        mail::to(&user)
            .send(PasswordResetCode {
                name: user.name.clone(),
                code,
                minutes: reset.lifetime_minutes(),
            })
            .await?;
    }

    Ok(redirect!(edit, email = &form.email)
        .with("status", "If that address has an account, a reset code is on its way."))
}

pub async fn edit(Query(query): Query<ResetQuery>) -> Page {
    inertia::render(
        "auth/ResetPassword",
        props! { email => query.email.unwrap_or_default() },
    )
}

pub async fn update(request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<ResetPassword>().await?;

    let verified = OneTimeCode::password_reset(&form.email).verify(&form.code).await?;
    let user = User::first_where(User::email.eq(&form.email)).await?;

    let Some(mut user) = user.filter(|_| verified) else {
        invalid!(code => "That code is incorrect or has expired.");
    };

    passwords::reset(&mut user, &form.password).await?;

    ActivityLog::entry(
        ActivityAction::PasswordReset,
        "Reset their password with an emailed code.",
    )
    .by(&user)
    .from(&request)
    .save()
    .await?;

    Ok(redirect!(session::create).with("status", "Your password has been reset. You can sign in now."))
}
