use laravel::model::create;
use laravel::prelude::*;

use crate::actions::media_folders;
use crate::models::{ActivityAction, ActivityLog, Category, CategoryGroup, User};

/// Several categories at once, one per line or comma. A name already in the group is left alone.
#[laravel::input]
#[validate(authenticated)]
pub struct BatchForm {
    #[validate(required, max_length(2000))]
    names: String,
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<BatchForm>().await?;
    let mut order = Category::query()
        .filter(Category::category_group.eq(CategoryGroup::Blog))
        .max(Category::flow_order)
        .await?
        .map_or(0, |last: u32| last + 1);

    let mut added = Vec::new();

    for name in form
        .names
        .split([',', '\n'])
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        let slug = media_folders::slug(name);
        let exists = Category::query()
            .filter(Category::category_group.eq(CategoryGroup::Blog) & Category::slug.eq(&slug))
            .exists()
            .await?;

        if slug.is_empty() || exists {
            continue;
        }

        create!(Category {
            category_group: CategoryGroup::Blog,
            name,
            slug,
            flow_order: order,
            is_active: true,
        })
        .await?;

        order += 1;
        added.push(name.to_owned());
    }

    if added.is_empty() {
        return Ok(Redirect::back().with("status", "Every one of those is already a category."));
    }

    ActivityLog::entry(
        ActivityAction::CategoryCreate,
        format!("Added the categories {}.", added.join(", ")),
    )
    .by(&admin)
    .from(&request)
    .save()
    .await?;

    let noun = if added.len() == 1 { "category" } else { "categories" };

    Ok(Redirect::back().with("status", format!("{} {noun} added.", added.len())))
}
