use app::actions::{account_deletion, newsletter};
use app::models::{ActivityAction, ActivityLog, GateAccess, NewsletterSubscriber, Role, SiteConfig, User};
use laravel::testing::prelude::*;
use serde_json::json;

fn path_of(url: &str) -> &str {
    &url[url.find("/newsletter/").expect("an unsubscribe path")..]
}

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("users.newsletter".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn row(email: &str) -> laravel::Result<NewsletterSubscriber> {
    Ok(NewsletterSubscriber::first_where(NewsletterSubscriber::email.eq(email))
        .await?
        .expect("a subscriber row"))
}

#[laravel::test]
async fn signing_up_records_the_address_once_and_links_a_member(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/newsletter")
        .json(json!({ "email": " Fan@Example.com " }))
        .await
        .assert_redirect()
        .assert_session_has("status", "You are on the list. Thank you!");
    app.post("/newsletter")
        .json(json!({ "email": "fan@example.com" }))
        .await
        .assert_redirect();
    app.post("/newsletter")
        .json(json!({ "email": member.email.to_uppercase() }))
        .await
        .assert_redirect();

    assert_eq!(NewsletterSubscriber::query().count().await?, 2);
    assert_eq!(row("fan@example.com").await?.user_id, None);
    assert_eq!(row(&member.email).await?.user_id, Some(member.id));
    assert_eq!(User::query().count().await?, 1, "signing up never creates an account");

    Ok(())
}

#[laravel::test]
async fn sign_ups_stop_when_the_newsletter_is_off(app: Application) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.newsletter.enabled = false;
    config.save().await?;

    app.post("/newsletter")
        .json(json!({ "email": "fan@example.com" }))
        .await
        .assert_invalid(&["email"]);

    assert_eq!(NewsletterSubscriber::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn the_signed_link_unsubscribes_and_a_new_sign_up_brings_the_row_back(app: Application) -> laravel::Result<()> {
    let subscriber = newsletter::subscribe("fan@example.com", None).await?;
    let url = newsletter::unsubscribe_url(&subscriber.email)?;

    app.get("/newsletter/unsubscribe/fan@example.com")
        .await
        .assert_forbidden();

    app.get(path_of(&url))
        .await
        .assert_ok()
        .assert_inertia()
        .component("site/Unsubscribed")
        .equals("email", "fan@example.com");

    assert!(!row("fan@example.com").await?.subscribed());

    newsletter::subscribe("fan@example.com", None).await?;
    let back = row("fan@example.com").await?;
    assert!(back.subscribed());
    assert_eq!(back.id, subscriber.id);

    // One-click from the mail client: a POST with no CSRF token.
    app.post(path_of(&url)).await.assert_ok();
    assert!(!row("fan@example.com").await?.subscribed());

    Ok(())
}

#[laravel::test]
async fn the_link_records_an_opt_out_for_an_address_never_on_the_list(app: Application) -> laravel::Result<()> {
    let url = newsletter::unsubscribe_url("Stranger@Example.com")?;

    app.get(path_of(&url)).await.assert_ok();

    assert!(!row("stranger@example.com").await?.subscribed());
    assert!(newsletter::opted_out().await?.contains("stranger@example.com"));

    Ok(())
}

#[laravel::test]
async fn admins_list_and_toggle_subscribers_with_a_log(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;
    let editor = admin_with(GateAccess::Modify).await?;
    let subscriber = newsletter::subscribe("fan@example.com", None).await?;
    newsletter::subscribe("other@example.com", None).await?;

    app.get("/app-splash/newsletter")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Newsletter")
        .has_count("subscribers.data", 2)
        .equals("metrics.subscribed", 2);

    app.delete(format!("/app-splash/newsletter/{}/membership", subscriber.id))
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    app.delete(format!("/app-splash/newsletter/{}/membership", subscriber.id))
        .acting_as(&editor)
        .await
        .assert_redirect();

    assert!(!row("fan@example.com").await?.subscribed());
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::NewsletterUnsubscribe))
            .await?
            .is_some()
    );

    app.get("/app-splash/newsletter?membership=unsubscribed")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("subscribers.data", 1)
        .equals("subscribers.data.0.email", "fan@example.com");

    app.post(format!("/app-splash/newsletter/{}/membership", subscriber.id))
        .acting_as(&editor)
        .await
        .assert_redirect();

    assert!(row("fan@example.com").await?.subscribed());

    Ok(())
}

#[laravel::test]
async fn an_erased_account_takes_its_address_off_the_list(_app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    newsletter::subscribe(&member.email, None).await?;

    account_deletion::anonymize(member).await?;

    assert_eq!(NewsletterSubscriber::query().count().await?, 0);

    Ok(())
}
