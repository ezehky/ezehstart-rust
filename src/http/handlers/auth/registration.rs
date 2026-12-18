use laravel::auth::Auth;
use laravel::auth::events::Registered;
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;

use crate::actions::OneTimeCode;
use crate::http::handlers::{auth::email_verification, dashboard};
use crate::mail::Welcome;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn create() -> laravel::Result<Page> {
    ensure_open().await?;

    Ok(inertia::render("auth/Register", ()))
}

pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    let config = ensure_open().await?;
    let form = request.validate::<Register>().await?;

    let user = create!(User {
        name: &form.name,
        email: &form.email,
        password: &form.password,
    })
    .await?;

    laravel::event::dispatch(Registered { user: user.clone() }).await?;
    auth.login(&user).await?;

    ActivityLog::entry(ActivityAction::Register, "Created an account.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    let verification = OneTimeCode::email_verification(&user);
    let code = match config.email.verification {
        true => Some(verification.issue().await?),
        false => None,
    };

    mail::to(&user)
        .send(Welcome {
            app_name: config.general.name.clone(),
            name: user.name.clone(),
            code: code.clone(),
            minutes: verification.lifetime_minutes(),
        })
        .await?;

    Ok(match code {
        Some(_) => redirect!(email_verification::show),
        None => redirect!(dashboard::show),
    })
}

/// Closing registration closes the route, not just the link to it...
async fn ensure_open() -> laravel::Result<SiteConfig> {
    let config = SiteConfig::load().await?;

    laravel::abort_unless(config.security.registration, 404)?;

    Ok(config)
}
