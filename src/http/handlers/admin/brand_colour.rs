use laravel::inertia::{self, HttpResponse, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::brand_colour::{self, DARK_ANCHOR};
use crate::models::{ActivityAction, ActivityLog, Brand, BrandPalette, SiteConfig, User};

/// What the preview shows while the form is unsaved: the page reloads only `preview` with these.
#[laravel::query]
pub struct PreviewQuery {
    palette: Option<BrandPalette>,
    #[validate(max_length(20))]
    primary: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct BrandForm {
    palette: BrandPalette,
    #[validate(max_length(20))]
    primary: Option<String>,
}

pub async fn edit(Query(query): Query<PreviewQuery>) -> laravel::Result<Page> {
    let brand = SiteConfig::load().await?.brand;
    let shown = Brand {
        palette: query.palette.unwrap_or(brand.palette),
        primary: query.primary.unwrap_or_else(|| brand.primary.clone()),
    };
    let palettes = BrandPalette::ALL
        .map(|palette| json!({ "value": palette, "label": palette.label(), "primary": palette.primary() }));

    Ok(inertia::render(
        "admin/BrandColour",
        props! { brand, palettes, preview => preview(&shown) },
    ))
}

pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<HttpResponse> {
    let form = request.validate::<BrandForm>().await?;

    let primary = match form.palette.primary() {
        Some(hex) => hex.to_owned(),
        None => match form.primary.as_deref().and_then(brand_colour::normalize) {
            Some(hex) => hex,
            None => invalid!(primary => "Enter a hex colour such as #0d9488."),
        },
    };

    let mut config = SiteConfig::load().await?;
    let original = config.brand.clone();
    config.brand = Brand {
        palette: form.palette,
        primary,
    };
    config.save().await?;

    if config.brand != original {
        ActivityLog::entry(ActivityAction::SettingsUpdate, "Updated the brand colour.")
            .by(&admin)
            .changes(serde_json::to_value(&original)?, serde_json::to_value(&config.brand)?)
            .from(&request)
            .save()
            .await?;
    }

    request.session()?.flash("status", "Brand colour saved.");

    // A full page load rather than an Inertia visit: the colour is printed in the root view's
    // <head>, which an Inertia visit keeps.
    inertia::location("/app-splash/brand-colour")
}

fn preview(brand: &Brand) -> Value {
    let primary = brand.primary();
    let scale = brand_colour::scale(&primary);
    let foreground = brand_colour::foreground(&primary);
    let dark = scale.shade(DARK_ANCHOR);

    json!({
        "primary": primary,
        "scale": scale.iter().map(|(shade, hex)| json!({ "shade": shade, "hex": hex })).collect::<Vec<_>>(),
        "foreground": foreground,
        "contrast": (brand_colour::contrast(&primary, &foreground) * 10.0).round() / 10.0,
        "dark": { "background": dark, "foreground": brand_colour::foreground(dark) },
    })
}
