use app::models::{Faq, GateAccess, Role, User};
use laravel::testing::prelude::*;

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("static.faqs".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn a_question_is_sanitised_and_goes_to_the_end(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Create).await?;
    Faq::factory().at(4).create().await?;

    app.post("/app-splash/faqs")
        .acting_as(&admin)
        .form([
            ("question", "Is it free?"),
            ("answer", "<p>Yes<img src=x onerror=alert(1)></p>"),
            ("is_active", "1"),
        ])
        .await
        .assert_redirect();

    let faq = Faq::query()
        .filter(Faq::question.eq("Is it free?"))
        .first()
        .await?
        .unwrap();
    assert_eq!(faq.flow_order, 5);
    assert!(!faq.answer.contains("onerror"));
    app.assert_database_has(
        "activity_logs",
        json!({ "action": "faq_create", "loggable_id": faq.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn questions_are_reordered_and_deleting_needs_full_access(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Create).await?;
    let a = Faq::factory().at(0).create().await?;
    let b = Faq::factory().at(1).create().await?;

    app.put("/app-splash/faqs/order")
        .acting_as(&admin)
        .form([("ids[]", b.id.to_string()), ("ids[]", a.id.to_string())])
        .await
        .assert_redirect();

    assert_eq!(a.fresh().await?.unwrap().flow_order, 1);
    assert_eq!(b.fresh().await?.unwrap().flow_order, 0);

    app.delete(format!("/app-splash/faqs/{}", a.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn contact_locations_refuse_a_foreign_map(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("config.site".to_owned(), GateAccess::Modify)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    app.put("/app-splash/contact-locations")
        .acting_as(&admin)
        .json(json!({ "locations": [{ "label": "Office", "map": "https://evil.example/frame" }] }))
        .await
        .assert_invalid(&["locations.0.map"]);

    app.put("/app-splash/contact-locations")
        .acting_as(&admin)
        .json(json!({ "locations": [{ "label": " Office ", "phones": ["+1 555"], "map": "" }] }))
        .await
        .assert_redirect();

    app.get("/")
        .await
        .assert_inertia()
        .equals("locations.0.label", "Office")
        .equals("locations.0.phones", json!(["+1 555"]));

    Ok(())
}
