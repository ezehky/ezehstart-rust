use app::mail::EnquiryReceived;
use app::models::{
    ActivityAction, ActivityLog, CareerOpening, Enquirer, Enquiry, EnquiryStatus, EnquiryType, GateAccess, Role,
    SiteConfig, User,
};
use laravel::http::client::Attachment;
use laravel::mail;
use laravel::model::update;
use laravel::storage;
use laravel::testing::prelude::*;
use serde_json::json;

const PDF: &[u8] = b"%PDF-1.4\n1 0 obj << /Type /Catalog >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n";

async fn with_contact_address() -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.general.email = "hello@example.com".to_owned();
    config.save().await
}

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("website.enquiries".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

fn question(email: &str) -> serde_json::Value {
    json!({
        "name": "Ada Obi",
        "email": email,
        "company": "Bright Future Ltd",
        "enquiry_type": "general",
        "description": "Do you ship to Lagos? We'd like to order in bulk.",
    })
}

async fn apply(app: &Application, email: &str, cv: Option<&str>) {
    let mut request = app.post("/contact").form([
        ("name", "Ada Obi"),
        ("email", email),
        ("enquiry_type", "job_application"),
        ("description", "I'd love to join the engineering team."),
    ]);
    if let Some(name) = cv {
        request = request.attach("cv_file", Attachment::from_data(PDF.to_vec(), name));
    }
    request.await.assert_redirect();
}

#[laravel::test]
async fn an_enquiry_is_kept_and_mailed_to_the_contact_address(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    with_contact_address().await?;

    app.post("/contact")
        .json(question("Ada@Example.com"))
        .await
        .assert_redirect()
        .assert_session_has("status", "Thank you. Your enquiry has been sent.");

    let enquiry = Enquiry::query().first().await?.expect("an enquiry");
    let enquirer = Enquirer::find(enquiry.enquirer_id).await?.expect("its sender");
    assert_eq!(enquirer.email, "ada@example.com");
    assert_eq!(enquiry.company.as_deref(), Some("Bright Future Ltd"));
    assert_eq!(enquiry.status, EnquiryStatus::New);
    assert!(enquiry.notified_at.is_some());
    mail.assert_sent_to::<EnquiryReceived>("hello@example.com");

    Ok(())
}

#[laravel::test]
async fn an_enquiry_is_kept_when_there_is_nobody_to_mail(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let mut config = SiteConfig::load().await?;
    config.general.email = String::new();
    config.save().await?;

    app.post("/contact")
        .json(question("ada@example.com"))
        .await
        .assert_redirect();

    let enquiry = Enquiry::query().first().await?.expect("an enquiry");
    assert!(enquiry.notified_at.is_none());
    mail.assert_not_sent::<EnquiryReceived>();

    Ok(())
}

#[laravel::test]
async fn one_sender_per_address_carrying_the_latest_name(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    app.post("/contact")
        .json(question("ada@example.com"))
        .await
        .assert_redirect();
    let mut again = question("ADA@example.com");
    again["name"] = json!("Ada O. Obi");
    app.post("/contact").json(again).await.assert_redirect();

    assert_eq!(Enquirer::query().count().await?, 1);
    assert_eq!(Enquiry::query().count().await?, 2);
    assert_eq!(Enquirer::query().first().await?.unwrap().name, "Ada O. Obi");

    Ok(())
}

#[laravel::test]
async fn the_form_checks_what_it_is_sent(app: Application) -> laravel::Result<()> {
    app.post("/contact")
        .json(json!({ "name": "", "email": "nope", "enquiry_type": "gossip", "description": "short" }))
        .await
        .assert_invalid(&["name", "email", "enquiry_type", "description"]);
    app.post("/contact")
        .form([
            ("name", "Ada"),
            ("email", "ada@example.com"),
            ("enquiry_type", "job_application"),
            ("description", "Please consider my application."),
        ])
        .attach("cv_file", Attachment::fake("cv.exe", 10))
        .await
        .assert_invalid(&["cv_file"]);

    assert_eq!(Enquiry::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_connection_may_send_five_enquiries_an_hour(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();

    for _ in 0..5 {
        app.post("/contact")
            .json(question("ada@example.com"))
            .await
            .assert_redirect();
    }
    app.post("/contact")
        .json(question("ada@example.com"))
        .await
        .assert_invalid(&["description"]);

    assert_eq!(Enquiry::query().count().await?, 5);

    Ok(())
}

#[laravel::test]
async fn an_application_keeps_its_role_and_cv_and_reuses_the_cv_next_time(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let disk = storage::fake("local")?;

    apply(&app, "ada@example.com", Some("Ada CV.pdf")).await;
    let first = Enquiry::query().first().await?.expect("an application");
    let path = first.cv_path.clone().expect("a stored CV");
    assert!(path.starts_with("enquiries/cv/"));
    assert_eq!(first.cv_name.as_deref(), Some("Ada CV.pdf"));
    assert_eq!(first.company, None, "an application has no company");
    disk.assert_exists(&path).await;

    // Sent again without a file, it takes the one on file.
    apply(&app, "ada@example.com", None).await;
    let second = Enquiry::query().latest(Enquiry::id).first().await?.unwrap();
    assert_eq!(second.cv_path.as_deref(), Some(path.as_str()));

    // A new file replaces it for later applications; the old one stays while enquiries use it.
    apply(&app, "ada@example.com", Some("Ada CV 2.pdf")).await;
    let third = Enquiry::query().latest(Enquiry::id).first().await?.unwrap();
    assert_ne!(third.cv_path.as_deref(), Some(path.as_str()));
    disk.assert_exists(&path).await;

    Ok(())
}

#[laravel::test]
async fn a_closed_role_is_not_attached(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let open = CareerOpening::factory().create().await?;
    let closed = CareerOpening::factory().create().await?;
    update!(CareerOpening::query().filter(CareerOpening::id.eq(closed.id)) { is_active: false }).await?;

    for role in [open.id, closed.id] {
        app.post("/contact")
            .json(json!({
                "name": "Ada",
                "email": "ada@example.com",
                "enquiry_type": "job_application",
                "career_opening_id": role,
                "description": "Please consider my application.",
            }))
            .await
            .assert_redirect();
    }

    let roles: Vec<_> = Enquiry::query()
        .order_by(Enquiry::id)
        .get()
        .await?
        .into_iter()
        .map(|enquiry| enquiry.career_opening_id)
        .collect();
    assert_eq!(roles, [Some(open.id), None]);

    Ok(())
}

#[laravel::test]
async fn an_apply_link_opens_the_form_as_an_application_for_that_role(app: Application) -> laravel::Result<()> {
    let opening = CareerOpening::factory().create().await?;

    app.get(format!("/contact?role={}", opening.slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("site/Contact")
        .equals("selected.type", "job_application")
        .equals("selected.role", opening.id);
    app.get("/contact?type=partnership&role=nobody")
        .await
        .assert_inertia()
        .equals("selected.type", "partnership")
        .equals("selected.role", json!(null));
    app.get("/contact?type=gossip")
        .await
        .assert_inertia()
        .equals("selected.type", json!(null));

    Ok(())
}

#[laravel::test]
async fn admins_read_enquiries_only_through_the_gate(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    app.post("/contact")
        .json(question("ada@example.com"))
        .await
        .assert_redirect();
    let enquiry = Enquiry::query().first().await?.unwrap();

    let outsider = admin_with(GateAccess::None).await?;
    app.get("/app-splash/enquiries")
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    let reader = admin_with(GateAccess::View).await?;
    app.get("/app-splash/enquiries")
        .acting_as(&reader)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/enquiries/Index")
        .has_count("enquiries.data", 1);
    app.get(format!("/app-splash/enquiries/{}", enquiry.id))
        .acting_as(&reader)
        .await
        .assert_ok();
    app.put(format!("/app-splash/enquiries/{}", enquiry.id))
        .acting_as(&reader)
        .json(json!({ "status": "closed" }))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_status_change_is_logged(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    app.post("/contact")
        .json(question("ada@example.com"))
        .await
        .assert_redirect();
    let enquiry = Enquiry::query().first().await?.unwrap();
    let admin = admin_with(GateAccess::Modify).await?;

    app.put(format!("/app-splash/enquiries/{}", enquiry.id))
        .acting_as(&admin)
        .json(json!({ "status": "in_review" }))
        .await
        .assert_redirect();

    assert_eq!(
        Enquiry::find(enquiry.id).await?.unwrap().status,
        EnquiryStatus::InReview
    );
    let log = ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::EnquiryUpdate))
        .await?
        .expect("a log entry");
    assert_eq!(log.user_id, Some(admin.id));

    Ok(())
}

#[laravel::test]
async fn deleting_the_last_enquiry_forgets_the_sender_and_their_cv(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let disk = storage::fake("local")?;
    apply(&app, "ada@example.com", Some("cv.pdf")).await;
    apply(&app, "ada@example.com", None).await;
    let enquiries = Enquiry::query().order_by(Enquiry::id).get().await?;
    let path = enquiries[0].cv_path.clone().unwrap();
    let admin = admin_with(GateAccess::Full).await?;

    app.delete(format!("/app-splash/enquiries/{}", enquiries[0].id))
        .acting_as(&admin)
        .await
        .assert_redirect_to("/app-splash/enquiries");
    assert_eq!(Enquirer::query().count().await?, 1, "the sender has an enquiry left");
    disk.assert_exists(&path).await;

    app.delete(format!("/app-splash/enquiries/{}", enquiries[1].id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(Enquirer::query().count().await?, 0);
    disk.assert_missing(&path).await;
    assert_eq!(
        ActivityLog::query()
            .filter(ActivityLog::action.eq(ActivityAction::EnquiryDelete))
            .count()
            .await?,
        2
    );

    Ok(())
}

#[laravel::test]
async fn the_cv_downloads_behind_the_gate(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    storage::fake("local")?;
    apply(&app, "ada@example.com", Some("Ada CV.pdf")).await;
    let enquiry = Enquiry::query().first().await?.unwrap();
    let cv = format!("/app-splash/enquiries/{}/cv", enquiry.id);

    app.get(&cv)
        .acting_as(&admin_with(GateAccess::None).await?)
        .await
        .assert_forbidden();
    app.get(&cv)
        .acting_as(&admin_with(GateAccess::View).await?)
        .await
        .assert_ok();

    assert_eq!(enquiry.enquiry_type, EnquiryType::JobApplication);

    Ok(())
}

#[laravel::test]
async fn admins_delete_a_selection_but_never_an_empty_one(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    for email in ["a@example.com", "b@example.com", "c@example.com"] {
        app.post("/contact").json(question(email)).await.assert_redirect();
    }
    let ids: Vec<u64> = Enquiry::query()
        .order_by(Enquiry::id)
        .get()
        .await?
        .iter()
        .map(|enquiry| enquiry.id)
        .collect();
    let admin = admin_with(GateAccess::Full).await?;

    app.delete("/app-splash/enquiries/selection")
        .acting_as(&admin)
        .await
        .assert_status(422);
    app.delete(format!("/app-splash/enquiries/selection?ids={},{}", ids[0], ids[1]))
        .acting_as(&admin_with(GateAccess::Modify).await?)
        .await
        .assert_forbidden();
    app.delete(format!("/app-splash/enquiries/selection?ids={},{}", ids[0], ids[1]))
        .acting_as(&admin)
        .await
        .assert_redirect();

    let left: Vec<u64> = Enquiry::query().get().await?.iter().map(|enquiry| enquiry.id).collect();
    assert_eq!(left, [ids[2]]);
    assert_eq!(
        Enquirer::query().count().await?,
        1,
        "senders go with their last enquiry"
    );

    app.delete("/app-splash/enquiries/selection?all=1")
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert_eq!(Enquiry::query().count().await?, 0);

    Ok(())
}
