use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::data_export;
use crate::models::{SiteConfig, User};

/// What the file will hold, counted from the same tables the export reads.
pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    laravel::abort_unless(SiteConfig::load().await?.accounts.data_export, 404)?;

    let contents: Vec<_> = data_export::contents(&user)
        .await?
        .into_iter()
        .map(|(label, count)| json!({ "label": label, "count": count }))
        .collect();

    Ok(inertia::render("account/DataExport", props! { contents }))
}
