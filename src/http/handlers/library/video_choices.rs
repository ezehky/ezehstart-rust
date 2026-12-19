use laravel::pagination::Paginator;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::library::Filters;
use crate::models::{User, Video};

#[derive(Serialize)]
pub struct VideoChoice {
    id: u64,
    title: String,
    embed_url: String,
    thumbnail_url: Option<String>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<Filters>,
) -> laravel::Result<Json<Paginator<VideoChoice>>> {
    let mut query = Video::query().filter(Video::visible_to(&user, None));

    if let Some(search) = filters.search() {
        query = query.filter(Video::title.contains(search));
    }

    let page = query
        .order_by(Video::created_at.desc())
        .order_by(Video::id.desc())
        .paginate(24)
        .await?
        .with_query_string();

    Ok(Json(page.map(|video| VideoChoice {
        embed_url: video.embed_url(),
        thumbnail_url: video.thumbnail_url(),
        id: video.id,
        title: video.title,
    })))
}
