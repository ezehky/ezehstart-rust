use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::image_library;
use crate::models::{ActivityAction, ActivityLog, Branding, Image, SiteConfig, SocialHandle, SocialPlatform, User};

#[laravel::input]
pub struct HandleInput {
    platform: SocialPlatform,
    #[validate(max_length(255))]
    handle: String,
}

#[laravel::input]
#[validate(authenticated)]
pub struct BrandingForm {
    #[validate(exists(Image::id))]
    logo: Option<u64>,
    #[validate(exists(Image::id))]
    logo_dark: Option<u64>,
    #[validate(exists(Image::id))]
    favicon: Option<u64>,
    #[serde(default)]
    #[validate(max_items(20))]
    socials: Vec<HandleInput>,
}

pub async fn edit() -> laravel::Result<Page> {
    let branding = SiteConfig::load().await?.branding;

    let mut images = serde_json::Map::new();
    let ids = branding.image_ids();
    if !ids.is_empty() {
        for image in Image::query().filter(Image::id.is_in(ids)).get().await? {
            images.insert(
                image.id.to_string(),
                json!({ "title": image.title, "url": image.url().await? }),
            );
        }
    }
    let platforms: Vec<Value> = SocialPlatform::ALL
        .iter()
        .map(|platform| json!({ "value": platform, "label": platform.label() }))
        .collect();

    Ok(inertia::render(
        "admin/Branding",
        props! { branding, images, platforms },
    ))
}

pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<BrandingForm>().await?;
    let mut config = SiteConfig::load().await?;
    let original = config.branding.clone();

    let mut socials = Vec::new();
    for input in form.socials {
        let handle = input.handle.trim().to_owned();
        if handle.is_empty() {
            continue;
        }
        if handle.len() > 255 || handle.contains(['"', '<', '>', ' ']) {
            invalid!(socials => format!("The {} handle should be a name like @someone, or a full https:// address.", input.platform.label()));
        }
        socials.push(SocialHandle {
            platform: input.platform,
            handle,
        });
    }

    config.branding = Branding {
        logo: form.logo,
        logo_dark: form.logo_dark,
        favicon: form.favicon,
        socials,
    };
    config.save().await?;

    image_library::sync_usages(Branding::USAGE_TYPE, 0, "branding", &config.branding.image_ids()).await?;

    if config.branding != original {
        ActivityLog::entry(ActivityAction::SettingsUpdate, "Updated the logo and social links.")
            .by(&admin)
            .changes(
                serde_json::to_value(&original)?,
                serde_json::to_value(&config.branding)?,
            )
            .from(&request)
            .save()
            .await?;
    }

    Ok(Redirect::back().with("status", "Branding saved."))
}
