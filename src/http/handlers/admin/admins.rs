use laravel::inertia::{self, Page, props};

use crate::models::{Role, User, UserType};

pub async fn index() -> laravel::Result<Page> {
    let admins = User::query()
        .filter(User::user_type.eq(UserType::Admin))
        .with(User::roles)
        .order_by(User::name)
        .paginate(20)
        .await?;

    let roles = Role::query().order_by(Role::name).get().await?;

    Ok(inertia::render("admin/admins/Index", props! { admins, roles }))
}
