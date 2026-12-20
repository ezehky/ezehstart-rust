use laravel::inertia::{self, HttpResponse, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::brand_colour;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RawConfig {
    #[validate(required, max_length(200000))]
    config: String,
}

/// Every site setting as one JSON document, for the keys no screen edits yet and for moving a
/// configuration between installs. Secrets are never in it: keys stay in `.env`.
pub async fn edit() -> laravel::Result<Page> {
    let config = serde_json::to_string_pretty(&SiteConfig::load().await?)?;

    Ok(inertia::render("admin/RawConfig", props! { config }))
}

/// Read back into the typed `SiteConfig`, so a wrong type or broken JSON is refused rather than
/// stored; a key left out takes its default. The checks the screens make on free text run
/// here too.
pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<HttpResponse> {
    let form = request.validate::<RawConfig>().await?;
    let mut config: SiteConfig = match serde_json::from_str(&form.config) {
        Ok(config) => config,
        Err(error) => invalid!(config => format!("That isn't a valid configuration: {error}.")),
    };

    match brand_colour::normalize(&config.brand.primary) {
        Some(hex) => config.brand.primary = hex,
        None => invalid!(config => "brand.primary must be a hex colour such as #0d9488."),
    }
    if !config.site.measurement_id.is_empty() && config.site.measurement_id().is_none() {
        invalid!(config => "site.measurement_id must look like G-XXXXXXXXXX, or be empty.");
    }

    let original = SiteConfig::load().await?;
    if original != config {
        config.save().await?;
        ActivityLog::entry(ActivityAction::SettingsUpdate, "Edited the raw site configuration.")
            .by(&admin)
            .changes(serde_json::to_value(&original)?, serde_json::to_value(&config)?)
            .from(&request)
            .save()
            .await?;
    }

    request.session()?.flash("status", "Configuration saved.");

    // A full load: the brand colour and the analytics tag sit in the root view's <head>.
    inertia::location("/app-splash/settings/raw")
}
