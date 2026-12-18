use app::models::{GateAccess, Role, User, full_gates};
use laravel::testing::prelude::*;

async fn super_admin() -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory().with_gates(full_gates()).create().await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn an_administrator_views_the_site_as_a_member_and_returns(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;
    let member = User::factory().create().await?;

    let started = app
        .post(format!("/app-splash/members/{}/impersonation", member.id))
        .acting_as(&admin)
        .await;

    started
        .assert_redirect_to("/app")
        .assert_authenticated_as(&member)
        .assert_session_has("impersonator_id", admin.id);
    app.assert_database_has(
        "activity_logs",
        json!({ "user_id": admin.id, "action": "impersonation_start" }),
    )
    .await;

    let inside = app.get("/app").with_cookies_from(&started).await;
    inside.assert_ok();

    // Looking, not changing...
    app.get("/app/security")
        .with_cookies_from(&started)
        .await
        .assert_not_found();

    app.delete("/impersonation")
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/app-splash")
        .assert_authenticated_as(&admin)
        .assert_session_missing("impersonator_id");
    app.assert_database_has(
        "activity_logs",
        json!({ "user_id": admin.id, "action": "impersonation_stop" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_administrator_is_never_impersonated(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;
    let peer = User::factory().admin().create().await?;

    // Members' route only: another administrator isn't a member...
    app.post(format!("/app-splash/members/{}/impersonation", peer.id))
        .acting_as(&admin)
        .await
        .assert_session_has("status", "An administrator cannot be impersonated.")
        .assert_session_missing("impersonator_id");

    Ok(())
}

#[laravel::test]
async fn a_suspended_member_has_nothing_to_see(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;
    let member = User::factory().suspended().create().await?;

    app.post(format!("/app-splash/members/{}/impersonation", member.id))
        .acting_as(&admin)
        .await
        .assert_session_has(
            "status",
            "That account cannot sign in at the moment, so there is nothing to see as them.",
        )
        .assert_session_missing("impersonator_id");

    Ok(())
}

#[laravel::test]
async fn it_takes_full_access_to_members(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("users.members".to_owned(), GateAccess::Modify)].into())
        .create()
        .await?;
    admin.roles().attach(&role).await?;
    let member = User::factory().create().await?;

    app.post(format!("/app-splash/members/{}/impersonation", member.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_sitting_expires_after_an_hour(app: Application) -> laravel::Result<()> {
    let admin = super_admin().await?;
    let member = User::factory().create().await?;

    let started = app
        .post(format!("/app-splash/members/{}/impersonation", member.id))
        .acting_as(&admin)
        .await;

    app.travel(61.minutes());

    app.get("/app")
        .with_cookies_from(&started)
        .await
        .assert_redirect_to("/app-splash")
        .assert_authenticated_as(&admin);

    Ok(())
}
