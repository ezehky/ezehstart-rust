use app::models::{GateAccess, Role, User};
use laravel::testing::prelude::*;

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let gates = gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect();
    let role = Role::factory().with_gates(gates).create().await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn a_listing_sorts_only_by_its_sortable_columns(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;
    let zed = User::factory().state(|user, _| user.name("Zed")).create().await?;
    let amy = User::factory().state(|user, _| user.name("Amy")).create().await?;

    app.get("/app-splash/members?sort=name&direction=asc")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/members/Index")
        .equals("members.data.0.id", amy.id)
        .equals("table.sort", "name");

    // Email isn't sortable, so the newest account comes first as usual...
    app.get("/app-splash/members?sort=email&direction=asc")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("members.data.0.id", amy.id)
        .equals("members.data.1.id", zed.id)
        .equals("table.sort", json!(null));

    Ok(())
}

#[laravel::test]
async fn the_date_range_includes_its_last_day(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;
    app.travel_to(laravel::now().plus(-20.days()));
    User::factory().create().await?;
    app.travel(20.days());
    let recent = User::factory().create().await?;
    let today = laravel::time::today().to_string();

    app.get(format!("/app-splash/members?from={today}&to={today}"))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("members.total", 1)
        .equals("members.data.0.id", recent.id);

    Ok(())
}

#[laravel::test]
async fn hidden_columns_are_kept_per_account(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;

    app.put("/app-splash/tables/members/columns")
        .acting_as(&admin)
        .form([("hidden[]", "phone_number"), ("hidden[]", "email")])
        .await
        .assert_redirect();

    let admin = admin.fresh().await?.unwrap();
    assert_eq!(admin.hidden_columns("members"), ["phone_number", "email"]);

    app.get("/app-splash/members")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .equals("table.columns.1.key", "email")
        .equals("table.columns.1.visible", false)
        .equals("table.columns.3.visible", true);

    Ok(())
}

#[laravel::test]
async fn an_export_holds_the_chosen_columns_and_selection(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;
    let kept = User::factory()
        .state(|user, _| user.name("Kept Member"))
        .create()
        .await?;
    User::factory()
        .state(|user, _| user.name("Left Member"))
        .create()
        .await?;

    let response = app
        .get(format!(
            "/app-splash/members/export?format=csv&columns=name,email&ids={}",
            kept.id
        ))
        .acting_as(&admin)
        .await;

    response.assert_ok();
    let csv = response.text();
    assert!(csv.starts_with("Member,Email"));
    assert!(csv.contains(&format!("Kept Member,{}", kept.email)));
    assert!(!csv.contains("Left Member"));
    app.assert_database_has("activity_logs", json!({ "user_id": admin.id, "action": "export" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn selecting_all_matching_leaves_out_the_unticked_rows(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;
    User::factory()
        .state(|user, _| user.name("First Member"))
        .create()
        .await?;
    let unticked = User::factory()
        .state(|user, _| user.name("Second Member"))
        .create()
        .await?;

    let response = app
        .get(format!(
            "/app-splash/members/export?columns=name&all=1&excluded={}",
            unticked.id
        ))
        .acting_as(&admin)
        .await;

    let csv = response.text();
    assert!(csv.contains("First Member"));
    assert!(!csv.contains("Second Member"));

    Ok(())
}

#[laravel::test]
async fn a_cell_that_looks_like_a_formula_is_defused(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;
    User::factory()
        .state(|user, _| user.name("=HYPERLINK(\"x\")"))
        .create()
        .await?;

    let csv = app
        .get("/app-splash/members/export?columns=name")
        .acting_as(&admin)
        .await
        .text();

    assert!(csv.contains("'=HYPERLINK"));

    Ok(())
}

#[laravel::test]
async fn exporting_needs_the_listings_gate(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;

    app.get("/app-splash/admins/export")
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.get("/app-splash/activity/export")
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn administrators_without_a_live_role_can_be_found(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.admins", GateAccess::View)]).await?;
    let stranded = User::factory().admin().create().await?;
    let retired = Role::factory().state(|role, _| role.is_active(false)).create().await?;
    stranded.roles().attach(&retired).await?;

    app.get("/app-splash/admins?role=none")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/admins/Index")
        .equals("admins.total", 1)
        .equals("admins.data.0.id", stranded.id)
        .equals("stranded", 1);

    Ok(())
}

#[laravel::test]
async fn a_listing_exports_as_a_printable_pdf(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[("users.members", GateAccess::View)]).await?;
    User::factory()
        .state(|user, _| user.name("Printed Member"))
        .create()
        .await?;

    let response = app
        .get("/app-splash/members/export?format=pdf&columns=name,email")
        .acting_as(&admin)
        .await;

    response.assert_ok();
    let pdf = response.text();
    assert!(pdf.starts_with("%PDF"));
    assert!(pdf.contains("Printed Member"));

    Ok(())
}
