use app::models::{ActivityAction, ActivityLog, CareerDepartment, CareerOpening, GateAccess, Role, User};
use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("website.careers".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

fn role(title: &str) -> serde_json::Value {
    json!({
        "title": title,
        "department": "engineering",
        "team": "",
        "location": "Remote",
        "employment_type": "full_time",
        "summary": "Build the platform with us.",
        "is_active": true,
    })
}

#[laravel::test]
async fn roles_get_a_slug_of_their_own_and_go_to_the_end(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Create).await?;

    for _ in 0..2 {
        app.post("/app-splash/careers")
            .acting_as(&admin)
            .json(role("Backend Engineer"))
            .await
            .assert_redirect();
    }

    let openings = CareerOpening::query().order_by(CareerOpening::flow_order).get().await?;
    let slugs: Vec<_> = openings.iter().map(|opening| opening.slug.as_str()).collect();
    assert_eq!(slugs, ["backend-engineer", "backend-engineer-2"]);
    assert_eq!(openings[0].team, None, "a blank team is no team");
    assert_eq!(
        ActivityLog::query()
            .filter(ActivityLog::action.eq(ActivityAction::CareerCreate))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn renaming_a_role_keeps_its_apply_link(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Modify).await?;
    let opening = CareerOpening::factory().create().await?;

    app.put(format!("/app-splash/careers/{}", opening.id))
        .acting_as(&admin)
        .json(role("Staff Engineer"))
        .await
        .assert_redirect();

    let saved = CareerOpening::find(opening.id).await?.unwrap();
    assert_eq!(saved.title, "Staff Engineer");
    assert_eq!(saved.slug, opening.slug);

    Ok(())
}

#[laravel::test]
async fn each_write_needs_its_rung_of_the_gate(app: Application) -> laravel::Result<()> {
    let opening = CareerOpening::factory().create().await?;
    let viewer = admin_with(GateAccess::View).await?;

    app.get("/app-splash/careers").acting_as(&viewer).await.assert_ok();
    app.post("/app-splash/careers")
        .acting_as(&viewer)
        .json(role("Designer"))
        .await
        .assert_forbidden();
    app.delete(format!("/app-splash/careers/{}", opening.id))
        .acting_as(&admin_with(GateAccess::Modify).await?)
        .await
        .assert_forbidden();
    app.delete(format!("/app-splash/careers/{}", opening.id))
        .acting_as(&admin_with(GateAccess::Full).await?)
        .await
        .assert_redirect();

    assert_eq!(CareerOpening::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_careers_page_shows_open_roles_in_order_with_a_department_filter(app: Application) -> laravel::Result<()> {
    let first = CareerOpening::factory().create().await?;
    let second = CareerOpening::factory().create().await?;
    let closed = CareerOpening::factory().create().await?;
    update!(CareerOpening::query().filter(CareerOpening::id.eq(closed.id)) { is_active: false }).await?;
    update!(CareerOpening::query().filter(CareerOpening::id.eq(second.id)) {
        department: CareerDepartment::Design,
    })
    .await?;

    app.put("/app-splash/careers/order")
        .acting_as(&admin_with(GateAccess::Modify).await?)
        .json(json!({ "ids": [second.id, first.id, closed.id] }))
        .await
        .assert_redirect();

    app.get("/careers")
        .await
        .assert_ok()
        .assert_inertia()
        .component("site/Careers")
        .has_count("openings", 2)
        .equals("openings.0.id", second.id)
        .equals("openings.1.id", first.id)
        .has_count("departments", 2);
    app.get("/careers?department=design")
        .await
        .assert_inertia()
        .has_count("openings", 1)
        .equals("department", "design");
    // A department with nothing open is ignored rather than shown empty.
    app.get("/careers?department=finance")
        .await
        .assert_inertia()
        .has_count("openings", 2)
        .equals("department", json!(null));

    Ok(())
}
