use laravel::inertia::Page;
use laravel::prelude::*;

use crate::http::handlers::library::{Filters, images};
use crate::models::{User, UserType};

/// One member's library. Their uploads stay out of the admin library on purpose, so this, reached
/// from the member's page, is the only way in.
pub async fn index(
    Authenticated(admin): Authenticated<User>,
    user: User,
    Query(filters): Query<Filters>,
) -> laravel::Result<Page> {
    laravel::abort_unless(user.user_type == UserType::User && user.deleted_at.is_none(), 404)?;

    images::page(&admin, Some(&user), filters).await
}
