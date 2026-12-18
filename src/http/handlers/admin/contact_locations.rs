use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::{ActivityAction, ActivityLog, ContactLocation, SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct LocationsForm {
    #[serde(default)]
    #[validate(max_items(20))]
    locations: Vec<LocationInput>,
}

#[laravel::input]
pub struct LocationInput {
    #[validate(required, max_length(100))]
    label: String,
    #[validate(max_length(500))]
    address: Option<String>,
    #[serde(default)]
    #[validate(max_items(10), each(max_length(30)))]
    phones: Vec<String>,
    #[serde(default)]
    #[validate(max_items(10), each(email, max_length(255)))]
    emails: Vec<String>,
    #[validate(max_length(2000))]
    map: Option<String>,
}

pub async fn edit() -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;
    let locations = config
        .site
        .contact_locations
        .unwrap_or_else(ContactLocation::placeholders);

    Ok(inertia::render("admin/ContactLocations", props! { locations }))
}

/// Saving an empty list means no section, not the placeholders back.
pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<LocationsForm>().await?;
    let mut config = SiteConfig::load().await?;
    let original = serde_json::to_value(&config.site.contact_locations)?;

    let mut locations = Vec::new();

    for (index, input) in form.locations.into_iter().enumerate() {
        let map = input.map.unwrap_or_default();

        if !map.trim().is_empty() && crate::models::map_embed_url(&map).is_none() {
            invalid!(format!("locations.{index}.map") => "Paste a Google Maps or OpenStreetMap embed link, or the iframe they give you.");
        }

        locations.push(
            ContactLocation {
                label: input.label,
                address: input.address.unwrap_or_default(),
                phones: input.phones,
                emails: input.emails,
                map,
            }
            .cleaned(),
        );
    }

    config.site.contact_locations = Some(locations);
    config.save().await?;

    ActivityLog::entry(ActivityAction::SettingsUpdate, "Updated the contact locations.")
        .by(&admin)
        .changes(original, serde_json::to_value(&config.site.contact_locations)?)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Contact locations saved."))
}
