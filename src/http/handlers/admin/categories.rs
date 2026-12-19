use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::media_folders;
use crate::models::{ActivityAction, ActivityLog, Category, CategoryGroup, Post, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CategoryForm {
    #[validate(required, max_length(255))]
    name: String,
    parent_id: Option<u64>,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[validate(required, between(0, 100000))]
    flow_order: u32,
    #[serde(default)]
    is_active: bool,
}

pub async fn index() -> laravel::Result<Page> {
    let categories = Category::query()
        .filter(Category::category_group.eq(CategoryGroup::Blog))
        .with_count(Category::posts)
        .order_by(Category::flow_order)
        .order_by(Category::name)
        .get()
        .await?;

    let rows: Vec<_> = categories
        .iter()
        .map(|category| {
            json!({
                "id": category.id,
                "name": category.name,
                "slug": category.slug,
                "parent_id": category.parent_id,
                "description": category.description,
                "flow_order": category.flow_order,
                "is_active": category.is_active,
                "posts_count": category.posts.count(),
            })
        })
        .collect();

    let next_order = categories
        .iter()
        .map(|category| category.flow_order + 1)
        .max()
        .unwrap_or(0);

    Ok(inertia::render(
        "admin/Categories",
        props! { categories => rows, nextOrder => next_order },
    ))
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<CategoryForm>().await?;
    let slug = checked_slug(&form.name, None).await?;
    let parent_id = checked_parent(form.parent_id, None).await?;

    let category = create!(Category {
        category_group: CategoryGroup::Blog,
        name: form.name.trim(),
        slug,
        parent_id,
        description: form.description.filter(|text| !text.trim().is_empty()),
        flow_order: form.flow_order,
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::CategoryCreate,
        format!("Added the category “{}”.", category.name),
    )
    .by(&admin)
    .on("category", category.id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The category has been saved."))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut category: Category,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(category.category_group == CategoryGroup::Blog, 404)?;

    let form = request.validate::<CategoryForm>().await?;
    let slug = checked_slug(&form.name, Some(category.id)).await?;
    let parent_id = checked_parent(form.parent_id, Some(category.id)).await?;
    let original = snapshot(&category);

    update!(category {
        name: form.name.trim(),
        slug,
        parent_id,
        description: form.description.filter(|text| !text.trim().is_empty()),
        flow_order: form.flow_order,
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::CategoryUpdate,
        format!("Updated the category “{}”.", category.name),
    )
    .by(&admin)
    .on("category", category.id)
    .changes(original, snapshot(&category))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The category has been saved."))
}

/// Refused while posts hang off the category or one of its children: deleting it would quietly
/// strip their filing. The children themselves move up a level through the nulling key.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    category: Category,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(category.category_group == CategoryGroup::Blog, 404)?;

    let in_use = Post::query()
        .filter(Post::categories.exists_where(Category::id.eq(category.id) | Category::parent_id.eq(category.id)))
        .exists()
        .await?;

    if in_use {
        return Ok(Redirect::back().with(
            "status",
            format!(
                "“{}” or one of its sub-categories still has posts. Move them first.",
                category.name
            ),
        ));
    }

    let (name, id) = (category.name.clone(), category.id);
    category.delete().await?;

    ActivityLog::entry(
        ActivityAction::CategoryDelete,
        format!("Deleted the category “{name}”."),
    )
    .by(&admin)
    .on("category", id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The category has been deleted."))
}

/// Names are unique within the group, which is what keeps two categories from sharing a slug.
pub async fn checked_slug(name: &str, ignore: Option<u64>) -> laravel::Result<String> {
    let slug = media_folders::slug(name);

    if slug.is_empty() {
        invalid!(name => "Give the category a name with letters or numbers in it.");
    }

    let mut taken =
        Category::query().filter(Category::category_group.eq(CategoryGroup::Blog) & Category::slug.eq(&slug));
    if let Some(id) = ignore {
        taken = taken.filter(Category::id.ne(id));
    }

    if taken.exists().await? {
        invalid!(name => "There is already a category with this name.");
    }

    Ok(slug)
}

/// One level of nesting, inside the same group, and never a category under itself.
async fn checked_parent(parent_id: Option<u64>, own_id: Option<u64>) -> laravel::Result<Option<u64>> {
    let Some(parent_id) = parent_id else {
        return Ok(None);
    };

    let parent = Category::find(parent_id).await?;
    let valid = parent.is_some_and(|parent| {
        parent.category_group == CategoryGroup::Blog && parent.parent_id.is_none() && Some(parent.id) != own_id
    });

    if !valid {
        invalid!(parent_id => "Pick a top-level category as the parent.");
    }

    Ok(Some(parent_id))
}

fn snapshot(category: &Category) -> serde_json::Value {
    json!({
        "name": category.name,
        "parent_id": category.parent_id,
        "description": category.description,
        "flow_order": category.flow_order,
        "is_active": category.is_active,
    })
}
