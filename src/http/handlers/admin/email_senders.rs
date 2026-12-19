use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::mail_delivery;
use crate::models::{ActivityAction, ActivityLog, Sender, SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SenderForm {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    from: String,
    #[validate(max_length(255))]
    from_name: Option<String>,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    reply_to: Option<String>,
    #[validate(max_length(255))]
    reply_to_name: Option<String>,
    #[validate(max_length(255))]
    custom_domain: Option<String>,
    #[validate(max_length(255))]
    custom_from_name: Option<String>,
    #[transform(lowercase)]
    #[validate(email, max_length(255))]
    custom_reply_to: Option<String>,
    #[validate(max_length(255))]
    custom_reply_to_name: Option<String>,
}

pub async fn edit() -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;

    Ok(inertia::render(
        "admin/email/Senders",
        props! {
            sender => config.mail.sender,
            custom => config.mail.custom,
            siteName => config.general.name,
            fallback => laravel::config().mail.from.email().to_owned(),
        },
    ))
}

pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<SenderForm>().await?;
    let mut config = SiteConfig::load().await?;
    let original = config.mail.clone();
    let text = |value: Option<String>| value.map(|value| value.trim().to_owned()).unwrap_or_default();

    let custom_domain = text(form.custom_domain);
    config.mail.custom.from = custom_domain.clone();
    if !custom_domain.is_empty() && mail_delivery::custom_domain(&config).is_none() {
        invalid!(custom_domain => "Enter a domain, like yourdomain.com.");
    }

    config.mail.sender = Sender {
        from: form.from.trim().to_owned(),
        from_name: text(form.from_name),
        reply_to: text(form.reply_to),
        reply_to_name: text(form.reply_to_name),
    };
    config.mail.custom = Sender {
        from: mail_delivery::custom_domain(&config).unwrap_or_default(),
        from_name: text(form.custom_from_name),
        reply_to: text(form.custom_reply_to),
        reply_to_name: text(form.custom_reply_to_name),
    };

    if config.mail == original {
        return Ok(Redirect::back().with("status", "Nothing changed."));
    }

    config.save().await?;

    ActivityLog::entry(ActivityAction::SettingsUpdate, "Updated the email senders.")
        .by(&admin)
        .changes(
            serde_json::to_value((&original.sender, &original.custom))?,
            serde_json::to_value((&config.mail.sender, &config.mail.custom))?,
        )
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Email senders saved."))
}
