use laravel::config::filesystems::{Filesystems, S3Disk};
use laravel::config::{self, Env};

/// The "r2" disk is always registered so a sync or a delete can name it, but disks open
/// lazily: an install without the keys never touches it, as `file_storage` won't send it
/// a write until every key is filled...
#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);
    let read = |key: &str| env.get::<String>(key).filter(|value| !value.trim().is_empty());

    let mut r2 = S3Disk::new(read("R2_BUCKET").unwrap_or_default(), "auto").path_style();

    if let (Some(key), Some(secret)) = (read("R2_ACCESS_KEY_ID"), read("R2_SECRET_ACCESS_KEY")) {
        r2 = r2.credentials(key, secret);
    }

    if let Some(endpoint) = read("R2_ENDPOINT") {
        r2 = r2.endpoint(endpoint);
    }

    filesystems.add_disk("r2", r2);

    filesystems
}
