use laravel::model::create;
use laravel::prelude::*;

use crate::actions::imports::{self, ImportFile, Report, Row};
use crate::actions::media_folders;
use crate::models::{Category, CategoryGroup, User};

/// Blog categories, one `name` per row with an optional `description`, `order` and `parent`. A
/// parent is matched by name among the top-level categories, and one that matches nothing
/// leaves the row at the top level rather than failing it.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<ImportFile>().await?;
    let mut report = Report::default();

    for row in imports::read(&form.file, &["name"]).await? {
        report.record(row.line, import(&row).await?);
    }

    report.finish(&admin, &request, "categories").await
}

async fn import(row: &Row) -> laravel::Result<Result<bool, String>> {
    let name = row.get("name");
    let slug = media_folders::slug(name);
    if slug.is_empty() {
        return Ok(Err("the name is blank.".to_owned()));
    }
    if name.chars().count() > 100 {
        return Ok(Err("the name is longer than 100 characters.".to_owned()));
    }
    let in_group = || Category::query().filter(Category::category_group.eq(CategoryGroup::Blog));
    if in_group().filter(Category::slug.eq(&slug)).exists().await? {
        return Ok(Ok(false));
    }

    let parent_id = match row.get("parent") {
        "" => None,
        parent => in_group()
            .filter(Category::name.eq(parent) & Category::parent_id.is_null())
            .first()
            .await?
            .map(|category| category.id),
    };
    let description = Some(row.get("description")).filter(|text| !text.is_empty());

    create!(Category {
        category_group: CategoryGroup::Blog,
        name: name,
        slug,
        parent_id,
        description: description.map(str::to_owned),
        flow_order: row.first_of(&["order", "flow_order"]).parse::<u32>().unwrap_or(0),
        is_active: true,
    })
    .await?;

    Ok(Ok(true))
}
