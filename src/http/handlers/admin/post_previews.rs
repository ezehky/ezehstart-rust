use laravel::inertia::Page;
use laravel::prelude::*;

use crate::actions::blog;
use crate::http::handlers::site;
use crate::models::{Post, User};

/// A draft or scheduled post on the reader's page, for whoever may work on it: an author held
/// to their own posts previews only those.
pub async fn show(Authenticated(admin): Authenticated<User>, post: Post) -> laravel::Result<Page> {
    laravel::abort_unless(blog::can_work_on(&post, &admin).await?, 404)?;

    site::blog::page(post, true).await
}
