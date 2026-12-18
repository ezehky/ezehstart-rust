use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{User, UserType};

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    search: Option<String>,
}

pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let mut query = User::query().filter(User::user_type.eq(UserType::User));

    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(User::name.contains(search) | User::email.contains(search));
    }

    let members = query
        .order_by(User::created_at.desc())
        .order_by(User::id.desc())
        .paginate(20)
        .await?;

    Ok(inertia::render("admin/members/Index", props! { members, filters }))
}
