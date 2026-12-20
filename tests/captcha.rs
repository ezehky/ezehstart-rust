use app::models::{SiteConfig, User};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

async fn switch_on() -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.security.captcha = true;
    config.save().await
}

#[laravel::test]
async fn registration_needs_a_token_cloudflare_accepts(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let _http = client::fake().with("challenges.cloudflare.com/*", json!({ "success": false }));

    app.post("/register")
        .json(json!({
            "name": "Ada",
            "email": "ada@example.test",
            "password": "secret-pass-42",
            "password_confirmation": "secret-pass-42",
            "agreed_to_terms": true,
            "captcha": "forged",
        }))
        .await
        .assert_invalid(&["captcha"]);
    app.assert_database_missing("users", json!({ "email": "ada@example.test" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_genuine_token_lets_the_form_through(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let _http = client::fake().with("challenges.cloudflare.com/*", json!({ "success": true }));

    app.post("/register")
        .json(json!({
            "name": "Ada",
            "email": "ada@example.test",
            "password": "secret-pass-42",
            "password_confirmation": "secret-pass-42",
            "agreed_to_terms": true,
            "captcha": "genuine",
        }))
        .await
        .assert_redirect();
    app.assert_database_has("users", json!({ "email": "ada@example.test" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_unreachable_cloudflare_refuses_rather_than_waves_through(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let _http = client::fake().with("challenges.cloudflare.com/*", client::failed_connection());

    app.post("/forgot-password")
        .json(json!({ "email": "ada@example.test", "captcha": "anything" }))
        .await
        .assert_invalid(&["captcha"]);

    Ok(())
}

#[laravel::test]
async fn sign_in_asks_only_after_two_failures(app: Application) -> laravel::Result<()> {
    switch_on().await?;
    let user = User::factory().create().await?;
    let _http = client::fake().with("challenges.cloudflare.com/*", json!({ "success": false }));

    app.get("/login")
        .await
        .assert_inertia()
        .equals("captchaRequired", false);

    for _ in 0..2 {
        app.post("/login")
            .json(json!({ "email": user.email, "password": "wrong" }))
            .await
            .assert_invalid(&["email"]);
    }

    app.get("/login").await.assert_inertia().equals("captchaRequired", true);

    // The right password is not enough once the address is being challenged...
    app.post("/login")
        .json(json!({ "email": user.email, "password": "password" }))
        .await
        .assert_invalid(&["captcha"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn nothing_is_asked_while_the_switch_is_off(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("challenges.cloudflare.com/*", json!({ "success": false }));

    app.post("/forgot-password")
        .json(json!({ "email": "ada@example.test" }))
        .await
        .assert_redirect();

    Ok(())
}
