use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::mail_delivery;
use crate::models::{ActivityAction, ActivityLog, MailProvider, SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct DeliveryForm {
    provider: MailProvider,
}

pub async fn edit(Authenticated(admin): Authenticated<User>) -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;
    let providers: Vec<_> = MailProvider::ALL
        .into_iter()
        .map(|provider| {
            json!({
                "value": provider,
                "label": provider.label(),
                "description": provider.description(),
                "missing": mail_delivery::missing_env(provider),
                "optional": mail_delivery::optional_env(provider),
                "delivers": provider.delivers(),
            })
        })
        .collect();

    Ok(inertia::render(
        "admin/email/Delivery",
        props! {
            picked => config.mail.provider,
            active => mail_delivery::active(&config),
            providers,
            testTo => admin.email,
        },
    ))
}

/// Full access only: this decides whether the site's mail reaches anybody at all.
pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<DeliveryForm>().await?;
    let provider = form.provider;
    let missing = mail_delivery::missing_env(provider);

    if !missing.is_empty() {
        invalid!(provider => format!("{} is not set up yet: add {} to .env first.", provider.label(), missing.join(", ")));
    }

    let mut config = SiteConfig::load().await?;
    let original = config.mail.provider;

    if original == provider {
        return Ok(Redirect::back().with("status", "Nothing changed."));
    }

    config.mail.provider = provider;
    config.save().await?;

    ActivityLog::entry(
        ActivityAction::SettingsUpdate,
        format!("Switched email delivery to {}.", provider.label()),
    )
    .by(&admin)
    .changes(json!({ "provider": original }), json!({ "provider": provider }))
    .from(&request)
    .save()
    .await?;

    let message = match provider.delivers() {
        true => format!("Email now goes through {}. Send a test to be sure.", provider.label()),
        false => "Email now goes to the log only. Nothing is delivered.".to_owned(),
    };

    Ok(Redirect::back().with("status", message))
}
