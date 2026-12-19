use app::models::{ActivityAction, ActivityLog, GateAccess, MailProvider, Role, SiteConfig, User};
use laravel::http::client;
use laravel::mail::{self, Message};
use laravel::testing::prelude::*;
use serde_json::json;

fn with_brevo() -> Application {
    app::testing::configure()
        .with_envs([("BREVO_API_KEY", "xkeysib-test"), ("RESEND_API_KEY", "re_test")])
        .create()
}

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("config.email-settings".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn pick(provider: MailProvider) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.mail.provider = provider;
    config.mail.sender.from = "news@ezeh.test".to_owned();
    config.mail.sender.from_name = "Ezeh News".to_owned();
    config.mail.sender.reply_to = "help@ezeh.test".to_owned();
    config.save().await
}

#[laravel::test]
async fn senders_need_modify_access_and_are_logged(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;
    let editor = admin_with(GateAccess::Modify).await?;
    let form = json!({
        "from": "Hello@Ezeh.test",
        "from_name": "Ezeh",
        "reply_to": "",
        "custom_domain": "https://www.ezeh.test/",
    });

    app.get("/app-splash/email-senders")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/email/Senders");

    app.put("/app-splash/email-senders")
        .acting_as(&viewer)
        .json(form.clone())
        .await
        .assert_forbidden();

    app.put("/app-splash/email-senders")
        .acting_as(&editor)
        .json(json!({ "from": "hello@ezeh.test", "custom_domain": "not a domain" }))
        .await
        .assert_invalid(&["custom_domain"]);

    app.put("/app-splash/email-senders")
        .acting_as(&editor)
        .json(form)
        .await
        .assert_redirect();

    let mail = SiteConfig::load().await?.mail;
    assert_eq!(mail.sender.from, "hello@ezeh.test");
    assert_eq!(mail.custom.from, "ezeh.test");
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::SettingsUpdate))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn a_provider_without_its_keys_cannot_be_picked(app: Application) -> laravel::Result<()> {
    let owner = admin_with(GateAccess::Full).await?;

    app.put("/app-splash/email-delivery")
        .acting_as(&owner)
        .json(json!({ "provider": "brevo" }))
        .await
        .assert_invalid(&["provider"]);

    assert_eq!(SiteConfig::load().await?.mail.provider, MailProvider::Log);

    Ok(())
}

#[laravel::test(app = with_brevo)]
async fn switching_delivery_needs_full_access(app: Application) -> laravel::Result<()> {
    let editor = admin_with(GateAccess::Modify).await?;
    let owner = admin_with(GateAccess::Full).await?;

    app.put("/app-splash/email-delivery")
        .acting_as(&editor)
        .json(json!({ "provider": "brevo" }))
        .await
        .assert_forbidden();

    app.put("/app-splash/email-delivery")
        .acting_as(&owner)
        .json(json!({ "provider": "brevo" }))
        .await
        .assert_redirect();

    assert_eq!(SiteConfig::load().await?.mail.provider, MailProvider::Brevo);

    let entry = ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::SettingsUpdate))
        .await?
        .expect("the switch is logged");
    assert_eq!(entry.changes, Some(json!({ "provider": "brevo" })));

    Ok(())
}

#[laravel::test(app = with_brevo)]
async fn every_email_goes_through_the_picked_provider_as_the_site_sender(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("api.brevo.com/*", json!({ "messageId": "<1@brevo>" }));
    pick(MailProvider::Brevo).await?;

    mail::to("ada@example.com")
        .send(Message::new().subject("Your receipt").text("Thanks."))
        .await?;

    http.assert_sent(|request| {
        request.url().contains("api.brevo.com/v3/smtp/email")
            && request.header("api-key") == Some("xkeysib-test")
            && request.data()["sender"] == json!({ "email": "news@ezeh.test", "name": "Ezeh News" })
            && request.data()["to"] == json!([{ "email": "ada@example.com" }])
            && request.data()["replyTo"]["email"] == "help@ezeh.test"
            && request.data()["subject"] == "Your receipt"
    });

    Ok(())
}

#[laravel::test(app = with_brevo)]
async fn a_mailable_that_names_its_sender_keeps_it(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("api.resend.com/*", json!({ "id": "re_1" }));
    pick(MailProvider::Resend).await?;

    mail::to("ada@example.com")
        .send(
            Message::new()
                .from(("campaigns@ezeh.test", "Campaigns"))
                .subject("Spring sale")
                .text("Half off."),
        )
        .await?;

    http.assert_sent(|request| {
        request.url().contains("api.resend.com/emails")
            && request.data()["from"] == "Campaigns <campaigns@ezeh.test>"
            && request.data().get("reply_to").is_none()
    });

    Ok(())
}

#[laravel::test]
async fn a_picked_provider_missing_its_keys_falls_back_to_the_log(_app: Application) -> laravel::Result<()> {
    let http = client::fake();
    pick(MailProvider::Brevo).await?;

    mail::to("ada@example.com")
        .send(Message::new().subject("Hi").text("Hello"))
        .await?;

    assert!(http.sent().is_empty());

    Ok(())
}

#[laravel::test(app = with_brevo)]
async fn a_test_email_reports_the_providers_answer(app: Application) -> laravel::Result<()> {
    let editor = admin_with(GateAccess::Modify).await?;
    let _http = client::fake().with(
        "api.brevo.com/*",
        client::response()
            .status(401)
            .json(json!({ "code": "unauthorized", "message": "Key not found" })),
    );

    app.post("/app-splash/delivery-tests")
        .acting_as(&editor)
        .from("/app-splash/email-delivery")
        .json(json!({ "provider": "brevo", "to": "me@example.com" }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("deliveryTest.ok", false)
        .flash("deliveryTest.message", "Brevo refused the email (401): Key not found");

    app.post("/app-splash/delivery-tests")
        .acting_as(&editor)
        .from("/app-splash/email-delivery")
        .json(json!({ "provider": "smtp", "to": "me@example.com" }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("deliveryTest.ok", false);

    Ok(())
}
