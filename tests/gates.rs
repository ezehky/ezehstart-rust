use app::models::{GateAccess, GateMap, Role, User};
use laravel::db::Json;
use laravel::model::update;
use laravel::testing::prelude::*;

fn gates(entries: &[(&str, GateAccess)]) -> GateMap {
    entries
        .iter()
        .map(|(key, access)| ((*key).to_owned(), *access))
        .collect()
}

#[laravel::test]
async fn access_is_a_ladder(_app: Application) {
    assert!(GateAccess::Full.covers(GateAccess::View));
    assert!(GateAccess::Modify.covers(GateAccess::Modify));
    assert!(!GateAccess::View.covers(GateAccess::Modify));
    assert!(!GateAccess::None.covers(GateAccess::None));
    assert!(!GateAccess::Full.covers(GateAccess::None));
}

#[laravel::test]
async fn roles_merge_with_the_highest_access_winning(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let viewer = Role::factory()
        .with_gates(gates(&[
            ("users.roles", GateAccess::View),
            ("dashboard", GateAccess::Full),
        ]))
        .create()
        .await?;
    let editor = Role::factory()
        .with_gates(gates(&[("users.roles", GateAccess::Create)]))
        .create()
        .await?;

    admin.roles().attach([&viewer, &editor]).await?;

    let merged = admin.gate_map().await?;

    assert_eq!(merged.get("users.roles"), Some(&GateAccess::Create));
    assert_eq!(merged.get("dashboard"), Some(&GateAccess::Full));

    Ok(())
}

#[laravel::test]
async fn a_personal_override_can_narrow_a_role(_app: Application) -> laravel::Result<()> {
    let mut admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(gates(&[("users.roles", GateAccess::Full)]))
        .create()
        .await?;

    admin.roles().attach(&role).await?;
    update!(admin {
        gates: Some(Json(gates(&[("users.roles", GateAccess::View)])))
    })
    .await?;

    assert!(admin.can_access("users.roles", GateAccess::View).await?);
    assert!(!admin.can_access("users.roles", GateAccess::Modify).await?);

    Ok(())
}

#[laravel::test]
async fn inactive_roles_and_members_grant_nothing(_app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let member = User::factory().create().await?;
    let mut role = Role::factory()
        .with_gates(gates(&[("dashboard", GateAccess::Full)]))
        .create()
        .await?;

    admin.roles().attach(&role).await?;
    member.roles().attach(&role).await?;
    update!(role { is_active: false }).await?;

    assert!(admin.gate_map().await?.is_empty());
    assert!(member.gate_map().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_seeder_creates_a_full_access_administrator(app: Application) -> laravel::Result<()> {
    app.seed(app::seeders::database).await;

    let admin = User::first_where(User::email.eq("admin@example.test"))
        .await?
        .expect("admin seeded");

    assert!(admin.can_access("users.roles", GateAccess::Full).await?);
    // Super Admin, and the Author role the blog holds to its own posts...
    app.assert_database_count("roles", 2).await;
    assert!(
        Role::first_where(Role::slug.eq(app::actions::blog::AUTHOR_ROLE))
            .await?
            .is_some()
    );

    Ok(())
}
