use laravel::http::Download;
use laravel::prelude::*;

use crate::actions::data_export;
use crate::models::{SiteConfig, User};

/// Asked again here: the page may have been opened before the switch went off.
pub async fn show(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Download> {
    let config = SiteConfig::load().await?;
    laravel::abort_unless(config.accounts.data_export, 404)?;

    let document = data_export::download(&user, &request).await?;
    let filename = data_export::filename(&user, &config.general.name);

    // Personal data: no browser or proxy keeps a copy...
    Ok(Download::new(filename, document).with_header("cache-control", "no-store, private"))
}
