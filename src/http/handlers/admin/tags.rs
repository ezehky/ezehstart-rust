use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::media_folders;
use crate::models::{ActivityAction, ActivityLog, Tag, User};

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct TagForm {
    #[validate(required, max_length(50))]
    name: String,
    #[serde(default)]
    is_active: bool,
}

pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let mut query = Tag::query().with_count(Tag::posts).order_by(Tag::name);

    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(Tag::name.contains(search));
    }

    let page = query.paginate(50).await?.with_query_string();
    let tags = page.map(|tag| {
        json!({
            "id": tag.id,
            "name": tag.name,
            "slug": tag.slug,
            "is_active": tag.is_active,
            "posts_count": tag.posts.count(),
        })
    });

    Ok(inertia::render("admin/Tags", props! { tags, filters }))
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<TagForm>().await?;
    let slug = checked_slug(&form.name, None).await?;

    let tag = create!(Tag {
        name: form.name.trim(),
        slug,
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(ActivityAction::TagCreate, format!("Added the tag “{}”.", tag.name))
        .by(&admin)
        .on("tag", tag.id)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "The tag has been saved."))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut tag: Tag,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<TagForm>().await?;
    let slug = checked_slug(&form.name, Some(tag.id)).await?;
    let original = json!({ "name": tag.name, "is_active": tag.is_active });

    update!(tag {
        name: form.name.trim(),
        slug,
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(ActivityAction::TagUpdate, format!("Updated the tag “{}”.", tag.name))
        .by(&admin)
        .on("tag", tag.id)
        .changes(original, json!({ "name": tag.name, "is_active": tag.is_active }))
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "The tag has been saved."))
}

/// A tag is a label, not filing: deleting one takes it off its posts and nothing else.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    tag: Tag,
    request: Request,
) -> laravel::Result<Redirect> {
    let (name, id) = (tag.name.clone(), tag.id);
    tag.delete().await?;

    ActivityLog::entry(ActivityAction::TagDelete, format!("Deleted the tag “{name}”."))
        .by(&admin)
        .on("tag", id)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "The tag has been deleted."))
}

async fn checked_slug(name: &str, ignore: Option<u64>) -> laravel::Result<String> {
    let slug = media_folders::slug(name);

    if slug.is_empty() {
        invalid!(name => "Give the tag a name with letters or numbers in it.");
    }

    let mut taken = Tag::query().filter(Tag::slug.eq(&slug));
    if let Some(id) = ignore {
        taken = taken.filter(Tag::id.ne(id));
    }

    if taken.exists().await? {
        invalid!(name => "There is already a tag with this name.");
    }

    Ok(slug)
}
