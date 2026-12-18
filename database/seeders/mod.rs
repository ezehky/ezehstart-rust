use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Role, User, UserType, full_gates};

/// The roles and the first administrator. Matches on natural keys, so running it again
/// refreshes rather than doubles.
#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    let super_admin = Role::update_or_create(
        Role::slug.eq(Role::SUPER_ADMIN),
        create!(Role {
            name: "Super Admin",
            description: "Every gate at full access. Protected, so there is always somewhere for the last administrator to stand.",
            gates: full_gates(),
            is_protected: true,
            ..
        }),
    )
    .await?;

    // Change these credentials before this becomes a real project...
    let admin = User::first_or_create(
        User::email.eq("admin@example.test"),
        create!(User {
            name: "Administrator",
            password: "password",
            user_type: UserType::Admin,
            email_verified_at: laravel::now(),
            ..
        }),
    )
    .await?;

    admin.roles().attach_missing([&super_admin]).await?;

    Ok(())
}
