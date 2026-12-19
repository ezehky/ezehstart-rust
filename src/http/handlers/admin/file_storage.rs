use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::file_storage;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, Storage, User};

#[laravel::input]
#[validate(authenticated)]
pub struct StorageForm {
    #[serde(default)]
    cloud: bool,
    #[validate(max_length(255))]
    public_url: Option<String>,
}

pub async fn edit() -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;
    let active = file_storage::active_disk(&config);
    let other = if active == file_storage::CLOUD_DISK {
        file_storage::LOCAL_DISK
    } else {
        file_storage::CLOUD_DISK
    };

    let status = json!({
        "active": file_storage::label(active),
        "source": file_storage::label(other),
        "configured": file_storage::is_configured(&config),
        "missing": file_storage::missing_env(),
        "public_url": file_storage::public_url(&config),
        "pending": file_storage::pending_count(&config, &[]).await?,
    });

    Ok(inertia::render(
        "admin/FileStorage",
        props! { storage => config.storage, status },
    ))
}

pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<StorageForm>().await?;
    let mut config = SiteConfig::load().await?;
    let original = config.storage.clone();

    let public_url = form
        .public_url
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/')
        .to_owned();

    if !public_url.is_empty() && url::Url::parse(&public_url).map_or(true, |url| url.scheme() != "https") {
        invalid!(public_url => "Enter the bucket's https address, like https://media.example.com.");
    }

    config.storage = Storage {
        cloud: form.cloud,
        public_url,
    };
    config.save().await?;

    ActivityLog::entry(ActivityAction::SettingsUpdate, "Updated the file storage.")
        .by(&admin)
        .changes(serde_json::to_value(&original)?, serde_json::to_value(&config.storage)?)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "File storage saved."))
}
