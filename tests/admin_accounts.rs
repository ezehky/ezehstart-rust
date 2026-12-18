use app::actions::account_deletion;
use app::models::{GateAccess, Role, User, UserStatus, full_gates};
use laravel::testing::prelude::*;

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let gates = gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect();
    let role = Role::factory().with_gates(gates).create().await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn an_account_page_follows_its_listing(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;
    let member = User::factory().create().await?;
    let peer = User::factory().admin().create().await?;

    app.get(format!("/app-splash/members/{}", member.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/accounts/Show")
        .equals("account.id", member.id);

    // An administrator isn't on the members listing, and that listing's gate isn't held...
    app.get(format!("/app-splash/members/{}", peer.id))
        .acting_as(&admin)
        .await
        .assert_not_found();
    app.get(format!("/app-splash/admins/{}", peer.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn suspending_a_member_is_logged_with_what_changed(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::Modify)]).await?;
    let member = User::factory().create().await?;

    app.put(format!("/app-splash/members/{}", member.id))
        .acting_as(&admin)
        .form([("name", "Renamed"), ("email", member.email.as_str())])
        .await
        .assert_redirect();

    let member = member.fresh().await?.unwrap();

    assert_eq!(member.name, "Renamed");
    assert_eq!(member.status, UserStatus::Suspended);
    app.assert_database_has(
        "activity_logs",
        json!({ "user_id": admin.id, "action": "user_update", "loggable_id": member.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_status_switch_leaves_a_pending_deletion_alone(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::Modify)]).await?;
    let member = User::factory().pending_deletion().create().await?;

    app.put(format!("/app-splash/members/{}", member.id))
        .acting_as(&admin)
        .form([
            ("name", member.name.as_str()),
            ("email", member.email.as_str()),
            ("active", "1"),
        ])
        .await
        .assert_redirect();

    assert_eq!(member.fresh().await?.unwrap().status, UserStatus::PendingDeletion);

    Ok(())
}

#[laravel::test]
async fn nobody_suspends_themselves(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.admins", GateAccess::Modify)]).await?;

    app.put(format!("/app-splash/admins/{}", admin.id))
        .acting_as(&admin)
        .form([("name", admin.name.as_str()), ("email", admin.email.as_str())])
        .await
        .assert_invalid(&["active"]);

    Ok(())
}

#[laravel::test]
async fn deleted_accounts_are_restored_or_purged(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory().with_gates(full_gates()).create().await?;
    admin.roles().attach(&role).await?;

    let first = User::factory().create().await?;
    let second = User::factory().create().await?;
    account_deletion::anonymize(first.clone()).await?;
    account_deletion::anonymize(second.clone()).await?;

    // Set aside: off every listing but this one...
    app.get("/app-splash/members")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("members.total", 0);
    app.get("/app-splash/deleted-accounts")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("accounts.total", 2);

    app.put(format!("/app-splash/deleted-accounts/{}", first.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(first.fresh().await?.unwrap().deleted_at.is_none());

    app.delete(format!("/app-splash/deleted-accounts/{}", second.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(second.fresh().await?.is_none());

    // A live account has its own deletion flow...
    app.delete(format!("/app-splash/deleted-accounts/{}", first.id))
        .acting_as(&admin)
        .await
        .assert_not_found();

    Ok(())
}
