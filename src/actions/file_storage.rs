//! Where uploaded files live: this server's public disk, or a Cloudflare R2 bucket.
//!
//! The switch in `SiteConfig.storage` decides where a *new* upload goes. Flipping it moves
//! nothing: each image row records the disk it was written to, so existing files go on
//! working where they are until an administrator runs the batched sync.

use laravel::db::Builder;
use laravel::model::update;
use laravel::storage;

use crate::config::services::R2;
use crate::models::{Image, SiteConfig};

pub const LOCAL_DISK: &str = "public";
pub const CLOUD_DISK: &str = "r2";

/// Small on purpose: every file is a download and an upload inside one request.
pub const SYNC_BATCH: u64 = 10;

/// The `.env` keys R2 still needs, for the screen to name.
pub fn missing_env() -> Vec<&'static str> {
    let config = laravel::config();
    let r2 = config.section::<R2>();

    [
        ("R2_ACCESS_KEY_ID", &r2.key),
        ("R2_SECRET_ACCESS_KEY", &r2.secret),
        ("R2_BUCKET", &r2.bucket),
        ("R2_ENDPOINT", &r2.endpoint),
    ]
    .into_iter()
    .filter(|(_, value)| filled(value).is_none())
    .map(|(name, _)| name)
    .collect()
}

/// The bucket's public address: the one saved on File storage, else R2_PUBLIC_URL.
pub fn public_url(config: &SiteConfig) -> Option<String> {
    let saved = config.storage.public_url.trim();

    if !saved.is_empty() {
        return Some(saved.trim_end_matches('/').to_owned());
    }

    filled(&laravel::config().section::<R2>().public_url).map(|url| url.trim_end_matches('/').to_owned())
}

/// The address counts: a file in a bucket the browser has no address for is a file nobody sees.
pub fn is_configured(config: &SiteConfig) -> bool {
    missing_env().is_empty() && public_url(config).is_some()
}

/// A switch left on over missing keys sends uploads here, rather than into a write that
/// can never succeed.
pub fn active_disk(config: &SiteConfig) -> &'static str {
    if config.storage.cloud && is_configured(config) {
        CLOUD_DISK
    } else {
        LOCAL_DISK
    }
}

pub fn label(disk: &str) -> &'static str {
    if disk == CLOUD_DISK {
        "Cloudflare R2"
    } else {
        "this server"
    }
}

/// R2 addresses are built here rather than by the disk, so a public address saved on the
/// screen applies at once, without a restart...
pub async fn url(disk: &str, path: &str) -> laravel::Result<String> {
    if disk == CLOUD_DISK
        && let Some(base) = public_url(&SiteConfig::load().await?)
    {
        return Ok(format!("{base}/{path}"));
    }

    storage::disk(disk)?.url(path).await
}

/// Write a new file to the active disk. Returns the disk it landed on: still this server if
/// R2 refused the write, so an outage costs an upload its destination, not the upload.
pub async fn put(path: &str, contents: &[u8]) -> laravel::Result<&'static str> {
    let disk = active_disk(&SiteConfig::load().await?);

    if disk == CLOUD_DISK {
        match storage::disk(CLOUD_DISK)?.put(path, contents.to_vec()).await {
            Ok(()) => return Ok(CLOUD_DISK),
            Err(error) => tracing::warn!(%error, path, "R2 refused an upload; keeping it on this server"),
        }
    }

    storage::disk(LOCAL_DISK)?.put(path, contents.to_vec()).await?;

    Ok(LOCAL_DISK)
}

/// How many library images are not on the active disk, leaving out ones a batch already
/// failed to move.
pub async fn pending_count(config: &SiteConfig, skip: &[u64]) -> laravel::Result<u64> {
    pending(config, skip).count().await
}

#[derive(Debug, Default, PartialEq)]
pub struct SyncBatch {
    pub moved: u64,
    pub failed: Vec<u64>,
    pub remaining: u64,
}

/// Move the next batch onto the active disk. `skip` holds images earlier batches could not
/// move, carried by the caller: a file missing from both disks would otherwise head every
/// batch and the sync would never finish.
pub async fn sync_batch(skip: &[u64]) -> laravel::Result<SyncBatch> {
    let config = SiteConfig::load().await?;
    let target = active_disk(&config);
    let images = pending(&config, skip)
        .order_by(Image::id)
        .limit(SYNC_BATCH)
        .get()
        .await?;

    let mut batch = SyncBatch::default();

    for mut image in images {
        if !move_file(&image.file_path, &image.disk, target).await {
            batch.failed.push(image.id);
            continue;
        }

        // The edit time is kept: a sync isn't an edit, and the tiles key their cache on it...
        let updated_at = image.updated_at;
        update!(image {
            disk: target,
            updated_at
        })
        .await?;
        batch.moved += 1;
    }

    let skipped: Vec<u64> = skip.iter().chain(&batch.failed).copied().collect();
    batch.remaining = pending_count(&config, &skipped).await?;

    Ok(batch)
}

fn pending(config: &SiteConfig, skip: &[u64]) -> Builder<Image> {
    let query = Image::query().filter(Image::disk.ne(active_disk(config)));

    if skip.is_empty() {
        query
    } else {
        query.filter(!Image::id.is_in(skip.to_vec()))
    }
}

/// Copy, confirm the copy is whole, then remove the original. Keeping both would look safer,
/// but a later delete only reaches the disk the row names, and the stale copy would outlive
/// the image. A file already on the target (a sync that died after the copy) counts as moved.
async fn move_file(path: &str, from: &str, to: &str) -> bool {
    let result: laravel::Result<bool> = async {
        let (source, target) = (storage::disk(from)?, storage::disk(to)?);

        if !source.exists(path).await? {
            return target.exists(path).await;
        }

        source.copy_to_disk(&target, path).await?;

        if target.size(path).await? != source.size(path).await? {
            target.delete(path).await?;
            return Ok(false);
        }

        source.delete(path).await?;

        Ok(true)
    }
    .await;

    result.unwrap_or_else(|error| {
        tracing::warn!(%error, path, from, to, "could not move a file between disks");
        false
    })
}

fn filled(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|value| !value.is_empty())
}
