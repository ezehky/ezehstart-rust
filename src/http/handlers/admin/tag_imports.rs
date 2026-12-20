use laravel::model::create;
use laravel::prelude::*;

use crate::actions::imports::{self, ImportFile, Report};
use crate::actions::media_folders;
use crate::models::{Tag, User};

/// One `name` per row. A name already on the list counts as unchanged rather than failed, so the
/// same file can be sent twice.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<ImportFile>().await?;
    let mut report = Report::default();

    for row in imports::read(&form.file, &["name"]).await? {
        report.record(row.line, import(row.get("name")).await?);
    }

    report.finish(&admin, &request, "tags").await
}

async fn import(name: &str) -> laravel::Result<Result<bool, String>> {
    let slug = media_folders::slug(name);
    if slug.is_empty() {
        return Ok(Err("the name is blank.".to_owned()));
    }
    if name.chars().count() > 50 {
        return Ok(Err("the name is longer than 50 characters.".to_owned()));
    }
    if Tag::query().filter(Tag::slug.eq(&slug)).exists().await? {
        return Ok(Ok(false));
    }

    create!(Tag {
        name: name,
        slug,
        is_active: true
    })
    .await?;

    Ok(Ok(true))
}
