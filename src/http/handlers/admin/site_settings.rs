use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{ActivityAction, ActivityLog, EmailSettings, General, Security, SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SiteSettingsForm {
    #[validate(required, max_length(100))]
    name: String,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    email: Option<String>,
    #[validate(max_length(30))]
    phone: Option<String>,
    #[validate(max_length(500))]
    address: Option<String>,
    #[validate(required, max_length(64))]
    timezone: String,
    #[serde(default)]
    registration: bool,
    #[validate(required, between(1, 50))]
    login_max_attempts: u32,
    #[validate(required, between(10, 3600))]
    login_decay_seconds: u32,
    #[validate(required, between(0, 24))]
    password_history: u32,
    #[serde(default)]
    verification: bool,
    #[serde(default)]
    verification_strict: bool,
}

pub async fn edit() -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;

    Ok(inertia::render("admin/SiteSettings", props! { config }))
}

pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<SiteSettingsForm>().await?;
    let original = SiteConfig::load().await?;

    let config = SiteConfig {
        general: General {
            name: form.name,
            email: form.email.unwrap_or_default(),
            phone: form.phone.unwrap_or_default(),
            address: form.address.unwrap_or_default(),
            timezone: form.timezone,
        },
        security: Security {
            registration: form.registration,
            login_max_attempts: form.login_max_attempts,
            login_decay_seconds: form.login_decay_seconds,
            password_history: form.password_history,
        },
        email: EmailSettings {
            verification: form.verification,
            // Strict means nothing without verification, so it can't be left on by itself...
            verification_strict: form.verification && form.verification_strict,
        },
    };

    config.save().await?;

    ActivityLog::entry(ActivityAction::SettingsUpdate, "Updated the site configuration.")
        .by(&admin)
        .changes(serde_json::to_value(&original)?, serde_json::to_value(&config)?)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Settings saved."))
}
