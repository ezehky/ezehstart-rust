use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::http::handlers::admin::accounts;
use crate::models::{Role, User, UserType};

pub async fn index() -> laravel::Result<Page> {
    let admins = User::query()
        .filter(User::user_type.eq(UserType::Admin) & User::is_live())
        .with(User::roles)
        .order_by(User::name)
        .paginate(20)
        .await?;

    let roles = Role::query().order_by(Role::name).get().await?;

    Ok(inertia::render("admin/admins/Index", props! { admins, roles }))
}

pub async fn show(user: User) -> laravel::Result<Page> {
    accounts::page(user, UserType::Admin).await
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    accounts::save(admin, user, UserType::Admin, request).await
}
