use app::actions::policies;
use app::mail::PolicyUpdated;
use app::models::{GateAccess, Policy, PolicyStatus, PolicyType, Role, User};
use laravel::mail;
use laravel::testing::prelude::*;

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("static.policies".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn a_legal_page_shows_the_version_in_force_and_keeps_earlier_ones_readable(
    app: Application,
) -> laravel::Result<()> {
    let old = Policy::factory()
        .of(PolicyType::Terms)
        .version("1.0")
        .published()
        .create()
        .await?;
    let mut current = Policy::factory().of(PolicyType::Terms).version("2.0").create().await?;
    policies::publish(&mut current).await?;
    Policy::factory().of(PolicyType::Terms).version("3.0").create().await?;

    app.get("/terms")
        .await
        .assert_inertia()
        .component("site/Legal")
        .equals("version", "2.0")
        .equals("superseded", false)
        .equals("sections.0.id", "using-the-service");

    app.get("/terms")
        .await
        .assert_head()
        .title(&format!("Terms of Service · {}", laravel::config().app.name));

    assert_eq!(old.fresh().await?.unwrap().status, PolicyStatus::Archived);
    app.get("/terms?version=1.0")
        .await
        .assert_inertia()
        .equals("version", "1.0")
        .equals("superseded", true);

    // A draft has been agreed to by nobody, so it's never served...
    app.get("/terms?version=3.0")
        .await
        .assert_inertia()
        .equals("version", "2.0");

    Ok(())
}

#[laravel::test]
async fn registering_records_consent_to_each_policy_that_asks_for_it(app: Application) -> laravel::Result<()> {
    let terms = Policy::factory().of(PolicyType::Terms).published().create().await?;
    let cookies = Policy::factory().of(PolicyType::Cookies).published().create().await?;
    let form = [
        ("name", "Jane Doe"),
        ("email", "jane@example.com"),
        ("password", "secret123"),
        ("password_confirmation", "secret123"),
    ];

    app.post("/register")
        .form(form)
        .await
        .assert_invalid(&["agreed_to_terms"]);

    app.post("/register")
        .form(form.into_iter().chain([("agreed_to_terms", "1")]).collect::<Vec<_>>())
        .await
        .assert_redirect();

    let user = User::query()
        .filter(User::email.eq("jane@example.com"))
        .first()
        .await?
        .unwrap();
    app.assert_database_has("user_consents", json!({ "user_id": user.id, "policy_id": terms.id }))
        .await;
    app.assert_database_missing("user_consents", json!({ "policy_id": cookies.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_new_version_is_owed_until_the_member_accepts_it(app: Application) -> laravel::Result<()> {
    let first = Policy::factory().of(PolicyType::Terms).published().create().await?;
    let member = User::factory().create().await?;
    let outstanding = policies::outstanding_for(&member).await?;
    assert_eq!(outstanding.len(), 1);

    app.post("/app/consents").acting_as(&member).await.assert_redirect();
    assert!(policies::outstanding_for(&member).await?.is_empty());

    let mut second = Policy::factory().of(PolicyType::Terms).version("2.0").create().await?;
    policies::publish(&mut second).await?;

    app.get("/app")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("outstandingPolicies.0.version", "2.0");

    app.post("/app/consents").acting_as(&member).await.assert_redirect();
    app.assert_database_count("user_consents", 2).await;
    assert_ne!(first.id, second.id);

    Ok(())
}

#[laravel::test]
async fn drafts_are_sanitised_and_published_text_is_never_edited(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Create).await?;

    app.post("/app-splash/policies")
        .acting_as(&admin)
        .form([
            ("policy_type", "privacy"),
            ("version", "1.0"),
            ("title", "Privacy Policy"),
            (
                "content",
                "<h2>Data</h2><p onclick=\"steal()\">We keep little.</p><script>alert(1)</script>",
            ),
            ("requires_consent", "1"),
        ])
        .await
        .assert_redirect_to("/app-splash/policies");

    let mut policy = Policy::query().first().await?.unwrap();
    assert_eq!(policy.content, "<h2>Data</h2><p>We keep little.</p>");

    app.post("/app-splash/policies")
        .acting_as(&admin)
        .form([
            ("policy_type", "privacy"),
            ("version", "1.0"),
            ("title", "Again"),
            ("content", "<p>x</p>"),
        ])
        .await
        .assert_invalid(&["version"]);

    policies::publish(&mut policy).await?;

    app.get(format!("/app-splash/policies/{}/edit", policy.id))
        .acting_as(&admin)
        .await
        .assert_forbidden();
    app.put(format!("/app-splash/policies/{}", policy.id))
        .acting_as(&admin)
        .form([
            ("policy_type", "privacy"),
            ("version", "1.0"),
            ("title", "Changed"),
            ("content", "<p>x</p>"),
        ])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn publishing_can_email_every_active_member(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let admin = admin_with(GateAccess::Modify).await?;
    let member = User::factory().create().await?;
    User::factory().suspended().create().await?;
    let draft = Policy::factory().of(PolicyType::Terms).create().await?;

    app.post(format!("/app-splash/policies/{}/publication", draft.id))
        .acting_as(&admin)
        .form([("notify_members", "1")])
        .await
        .assert_redirect()
        .assert_session_has(
            "status",
            "Terms of Service v1.0 is now live. Emailing 1 member about it.",
        );

    mail.assert_queued_times::<PolicyUpdated>(1);
    mail.assert_queued_to::<PolicyUpdated>(&member);
    app.assert_database_has(
        "activity_logs",
        json!({ "action": "policy_publish", "loggable_id": draft.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_policies_screen_needs_its_gate(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;
    let outsider = User::factory().admin().create().await?;

    app.get("/app-splash/policies")
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.get("/app-splash/policies")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .component("admin/policies/Index");
    app.get("/app-splash/policies/create")
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_draft_is_previewed_on_the_public_page(app: Application) -> laravel::Result<()> {
    let draft = Policy::factory()
        .of(PolicyType::Privacy)
        .version("2.0")
        .create()
        .await?;
    assert_eq!(draft.status, PolicyStatus::Draft);

    app.get(format!("/app-splash/policies/{}/preview", draft.id))
        .acting_as(&admin_with(GateAccess::View).await?)
        .await
        .assert_ok()
        .assert_inertia()
        .component("site/Legal")
        .equals("preview", true)
        .equals("version", "2.0")
        .equals("superseded", false);
    app.get(format!("/app-splash/policies/{}/preview", draft.id))
        .acting_as(&admin_with(GateAccess::None).await?)
        .await
        .assert_forbidden();

    Ok(())
}
