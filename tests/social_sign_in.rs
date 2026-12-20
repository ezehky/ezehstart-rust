use app::models::{SiteConfig, SocialProvider, User};
use laravel::auth::social::{self, Provider};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

use app::models::UserConnectedAccount;

async fn switch_on() -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.security.social_sign_in = true;
    config.save().await
}

fn google(id: &str, email: &str, verified: bool) -> social::SocialFake {
    let user = social::User::fake(id).name("Ada Lovelace");
    let user = match verified {
        true => user.verified_email(email),
        false => user.unverified_email(email),
    };

    social::fake().with(Provider::GOOGLE, user)
}

const CALLBACK: &str = "/auth/google/callback";

#[laravel::test]
async fn the_redirect_sends_the_browser_to_the_provider(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let social = google("google-1", "ada@example.test", true);

    app.get("/auth/google/redirect").await.assert_redirect();
    social.assert_redirected(Provider::GOOGLE);

    Ok(())
}

#[laravel::test]
async fn a_provider_switched_off_or_without_keys_is_not_there(app: Application) -> laravel::Result<()> {
    app.get("/auth/google/redirect").await.assert_not_found();

    switch_on().await?;
    // Facebook has no keys under test...
    app.get("/auth/facebook/redirect").await.assert_not_found();

    let mut config = SiteConfig::load().await?;
    config.security.social_providers_off = vec![SocialProvider::Google];
    config.save().await?;
    app.get("/auth/google/redirect").await.assert_not_found();
    app.get("/auth/github/redirect").await.assert_redirect();

    Ok(())
}

#[laravel::test]
async fn a_new_identity_creates_a_verified_member(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let _social = google("google-1", "ada@example.test", true);

    app.get(CALLBACK)
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated();

    let user = User::first_where(User::email.eq("ada@example.test")).await?.expect("account created");
    assert!(user.has_verified_email());
    app.assert_database_has(
        "user_connected_accounts",
        json!({ "user_id": user.id, "provider": "google", "provider_id": "google-1" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_cancelled_consent_screen_goes_back_to_sign_in(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let _social = social::fake().denied(Provider::GOOGLE);

    app.get(CALLBACK).await.assert_redirect_to("/login").assert_guest();
    app.assert_database_count("users", 0).await;

    Ok(())
}

#[laravel::test]
async fn a_known_identity_signs_in_to_its_account(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let member = User::factory().create().await?;
    create!(UserConnectedAccount {
        user_id: member.id,
        provider: SocialProvider::Google,
        provider_id: "google-1",
    })
    .await?;
    // The address on the provider's side changed since; the id is what matches...
    let _social = google("google-1", "someone-else@example.test", true);

    app.get(CALLBACK)
        .await
        .assert_authenticated_as(&member);

    Ok(())
}

#[laravel::test]
async fn an_address_the_provider_does_not_vouch_for_links_nothing(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let member = User::factory().create().await?;
    let _social = google("google-9", &member.email, false);

    app.get(CALLBACK)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_database_missing("user_connected_accounts", json!({ "user_id": member.id })).await;

    Ok(())
}

#[laravel::test]
async fn a_verified_address_links_the_existing_member(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let member = User::factory().create().await?;
    let _social = google("google-9", &member.email, true);

    app.get(CALLBACK)
        .await
        .assert_authenticated_as(&member);

    app.assert_database_has(
        "user_connected_accounts",
        json!({ "user_id": member.id, "provider_id": "google-9" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn administrators_are_refused(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let admin = User::factory().admin().create().await?;
    let _social = google("google-9", &admin.email, true);

    app.get(CALLBACK)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_database_missing("user_connected_accounts", json!({ "user_id": admin.id })).await;

    Ok(())
}

#[laravel::test]
async fn closed_registration_creates_nobody(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let mut config = SiteConfig::load().await?;
    config.security.registration = false;
    config.save().await?;
    let _social = google("google-1", "ada@example.test", true);

    app.get(CALLBACK)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    app.assert_database_missing("users", json!({ "email": "ada@example.test" })).await;

    Ok(())
}

#[laravel::test]
async fn a_member_connects_and_disconnects_a_provider(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let member = User::factory().create().await?;
    let _social = google("google-1", "personal@example.test", true);

    app.get(CALLBACK)
        .acting_as(&member)
        .await
        .assert_redirect_to("/app/security");
    app.assert_database_has(
        "user_connected_accounts",
        json!({ "user_id": member.id, "provider": "google", "email": "personal@example.test" }),
    )
    .await;

    app.delete("/app/security/connected-accounts/google")
        .acting_as(&member)
        .await
        .assert_redirect();
    app.assert_database_missing("user_connected_accounts", json!({ "user_id": member.id })).await;

    Ok(())
}

#[laravel::test]
async fn an_identity_on_another_account_is_not_moved(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let owner = User::factory().create().await?;
    let member = User::factory().create().await?;
    create!(UserConnectedAccount {
        user_id: owner.id,
        provider: SocialProvider::Google,
        provider_id: "google-1",
    })
    .await?;
    let _social = google("google-1", "ada@example.test", true);

    app.get(CALLBACK)
        .acting_as(&member)
        .await
        .assert_redirect_to("/app/security");

    app.assert_database_missing("user_connected_accounts", json!({ "user_id": member.id })).await;
    app.assert_database_has("user_connected_accounts", json!({ "user_id": owner.id })).await;

    Ok(())
}

#[laravel::test]
async fn a_never_verified_account_loses_the_password_its_registrant_chose(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let squatter = User::factory().unverified().create().await?;
    let _social = google("google-9", &squatter.email, true);

    app.get(CALLBACK).await.assert_authenticated_as(&squatter);

    app.post("/login")
        .json(json!({ "email": squatter.email, "password": "password" }))
        .await
        .assert_invalid(&["email"]);
    let owner = User::find(squatter.id).await?.expect("account kept");
    assert!(owner.has_verified_email());

    Ok(())
}
