use laravel::db::seeder;
use laravel::model::create;

use crate::actions::blog;
use crate::models::{GateAccess, GateMap, Role, User, UserType, full_gates};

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

    // Ordinary, so it can be renamed or re-gated; only the slug is fixed, because the blog reads
    // it to hold an author to their own posts. Created once, so access taken away stays away...
    if Role::first_where(Role::slug.eq(blog::AUTHOR_ROLE)).await?.is_none() {
        create!(Role {
            name: "Author",
            slug: blog::AUTHOR_ROLE,
            description: "Writes and edits their own blog posts.",
            gates: GateMap::from([
                ("content.blogs".to_owned(), GateAccess::Create),
                ("content.image-library".to_owned(), GateAccess::Create),
            ]),
            ..
        })
        .await?;
    }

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
