use laravel::inertia::Page;
use laravel::prelude::*;

use crate::http::handlers::library::{Filters, videos};
use crate::models::{User, UserType};

/// One member's video library, reached from their page: their videos stay out of the admin library.
pub async fn index(
    Authenticated(admin): Authenticated<User>,
    user: User,
    Query(filters): Query<Filters>,
) -> laravel::Result<Page> {
    laravel::abort_unless(user.user_type == UserType::User && user.deleted_at.is_none(), 404)?;

    videos::page(&admin, Some(&user), filters).await
}
