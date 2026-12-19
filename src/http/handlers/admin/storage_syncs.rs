use laravel::inertia;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::file_storage;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

/// One batch of the sync. The page posts again while anything remains, carrying the images
/// earlier batches couldn't move and the running count for the closing log entry.
#[laravel::input]
#[validate(authenticated)]
pub struct SyncForm {
    #[serde(default)]
    #[validate(max_items(10000))]
    skip: Vec<u64>,
    #[serde(default)]
    moved: u64,
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<SyncForm>().await?;
    let config = SiteConfig::load().await?;

    laravel::abort_unless(file_storage::is_configured(&config), 422)?;

    let batch = file_storage::sync_batch(&form.skip).await?;
    let moved = form.moved + batch.moved;

    if batch.remaining == 0 {
        let target = file_storage::label(file_storage::active_disk(&config));
        let files = if moved == 1 { "file" } else { "files" };

        ActivityLog::entry(
            ActivityAction::StorageSync,
            format!("Moved {moved} {files} to {target}."),
        )
        .by(&admin)
        .from(&request)
        .save()
        .await?;
    }

    inertia::flash(
        "sync",
        json!({ "moved": batch.moved, "failed": batch.failed, "remaining": batch.remaining }),
    )?;

    Ok(Redirect::back())
}
