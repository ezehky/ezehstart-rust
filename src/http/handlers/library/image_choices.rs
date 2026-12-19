use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::library::Filters;
use crate::models::{Image, User};

#[derive(Serialize)]
pub struct ImageChoice {
    id: u64,
    title: String,
    alt_text: Option<String>,
    url: String,
    width: Option<u32>,
    height: Option<u32>,
}

/// The library as a picker sees it: what this account may browse, newest first.
pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<Filters>,
) -> laravel::Result<Json<Paginator<ImageChoice>>> {
    let mut query = Image::query().filter(Image::visible_to(&user, None));

    if let Some(search) = filters.search() {
        query = query.filter(Image::title.contains(search));
    }

    let page = query
        .order_by(Image::created_at.desc())
        .order_by(Image::id.desc())
        .paginate(24)
        .await?
        .with_query_string();

    let mut urls = Vec::with_capacity(page.items().len());
    for image in page.items() {
        urls.push(image.url().await?);
    }

    let mut urls = urls.into_iter();

    Ok(Json(page.map(|image| ImageChoice {
        url: urls.next().unwrap_or_default(),
        id: image.id,
        title: image.title,
        alt_text: image.alt_text,
        width: image.width,
        height: image.height,
    })))
}
