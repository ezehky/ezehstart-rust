use app::models::{SiteConfig, User, UserTwoFactor};
use laravel::testing::prelude::*;
use totp_rs::{Builder, Secret};

async fn offer_two_factor() -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.security.two_factor = true;
    config.save().await
}

/// The code an authenticator holding this account's secret would show right now.
async fn current_code(user: &User) -> laravel::Result<String> {
    let two_factor = user.two_factor().first().await?.expect("an enrolment");
    let secret = Secret::try_from_base32(two_factor.secret.as_deref().unwrap()).unwrap();
    let totp = Builder::new().with_secret(secret).build().unwrap();

    Ok(totp.generate(laravel::now().timestamp().as_second() as u64).to_string())
}

/// Enrol and confirm through the routes, as somebody on their Security page would.
async fn enrol(app: &Application, user: &User) -> laravel::Result<()> {
    app.post("/app/security/two-factor")
        .acting_as(user)
        .await
        .assert_redirect();

    let code = current_code(user).await?;

    app.put("/app/security/two-factor")
        .acting_as(user)
        .form([("code", code.as_str())])
        .await
        .assert_session_present("recoveryCodes");

    Ok(())
}

#[laravel::test]
async fn enrolment_is_closed_until_the_site_offers_it(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/app/security/two-factor")
        .acting_as(&member)
        .await
        .assert_not_found();

    offer_two_factor().await?;

    app.post("/app/security/two-factor")
        .acting_as(&member)
        .await
        .assert_redirect();
    app.get("/app/security")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("account/Security")
        .has("twoFactor.pending.qr")
        .equals("twoFactor.enabled", false);

    Ok(())
}

#[laravel::test]
async fn a_wrong_code_does_not_switch_it_on(app: Application) -> laravel::Result<()> {
    offer_two_factor().await?;
    let member = User::factory().create().await?;

    app.post("/app/security/two-factor").acting_as(&member).await;
    app.put("/app/security/two-factor")
        .acting_as(&member)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    let two_factor: UserTwoFactor = member.two_factor().first().await?.unwrap();
    assert!(!two_factor.is_confirmed());

    Ok(())
}

#[laravel::test]
async fn confirming_hands_out_eight_recovery_codes(app: Application) -> laravel::Result<()> {
    offer_two_factor().await?;
    let member = User::factory().create().await?;

    enrol(&app, &member).await?;

    let two_factor = member.two_factor().first().await?.unwrap();
    assert!(two_factor.is_confirmed());
    assert_eq!(two_factor.recovery_codes_left(), 8);
    app.assert_database_has(
        "activity_logs",
        json!({ "user_id": member.id, "action": "two_factor_enable" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn sign_in_stops_at_the_second_factor(app: Application) -> laravel::Result<()> {
    app.travel_to(laravel::now());
    offer_two_factor().await?;
    let member = User::factory().create().await?;
    enrol(&app, &member).await?;

    let first = app
        .post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await;

    first.assert_redirect_to("/two-factor-challenge").assert_guest();

    // The step used while enrolling is spent, so wait for the next one...
    app.travel(31.seconds());
    let code = current_code(&member).await?;

    app.post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"]);

    app.post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&member);

    Ok(())
}

#[laravel::test]
async fn a_code_works_only_once(app: Application) -> laravel::Result<()> {
    app.travel_to(laravel::now());
    offer_two_factor().await?;
    let member = User::factory().create().await?;
    enrol(&app, &member).await?;

    let first = app
        .post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await;

    // Same window as the confirming code, so it has already been accepted once...
    let code = current_code(&member).await?;

    app.post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_recovery_code_signs_in_once(app: Application) -> laravel::Result<()> {
    offer_two_factor().await?;
    let member = User::factory().create().await?;
    enrol(&app, &member).await?;

    let codes: Vec<String> = member
        .two_factor()
        .first()
        .await?
        .unwrap()
        .recovery_codes
        .as_deref()
        .cloned()
        .unwrap();
    let code = codes[0].to_lowercase();

    let first = app
        .post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("recovery_code", code.as_str())])
        .await
        .assert_authenticated_as(&member);

    assert_eq!(member.two_factor().first().await?.unwrap().recovery_codes_left(), 7);

    let again = app
        .post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await;

    app.post("/two-factor-challenge")
        .with_cookies_from(&again)
        .form([("recovery_code", code.as_str())])
        .await
        .assert_invalid(&["recovery_code"]);

    Ok(())
}

#[laravel::test]
async fn the_challenge_needs_a_password_first(app: Application) {
    app.get("/two-factor-challenge").await.assert_redirect_to("/login");
    app.post("/two-factor-challenge")
        .form([("code", "123456")])
        .await
        .assert_redirect_to("/login");
}

#[laravel::test]
async fn switching_it_off_for_the_site_stops_asking(app: Application) -> laravel::Result<()> {
    offer_two_factor().await?;
    let member = User::factory().create().await?;
    enrol(&app, &member).await?;

    let mut config = SiteConfig::load().await?;
    config.security.two_factor = false;
    config.save().await?;

    app.post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&member);

    Ok(())
}

#[laravel::test]
async fn turning_it_off_asks_for_the_password(app: Application) -> laravel::Result<()> {
    offer_two_factor().await?;
    let member = User::factory().create().await?;
    enrol(&app, &member).await?;

    app.delete("/app/security/two-factor")
        .acting_as(&member)
        .form([("password", "wrong")])
        .await
        .assert_invalid(&["password"]);

    app.delete("/app/security/two-factor")
        .acting_as(&member)
        .form([("password", "password")])
        .await
        .assert_redirect();

    assert!(member.two_factor().first().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_remembered_device_skips_the_prompt(app: Application) -> laravel::Result<()> {
    app.travel_to(laravel::now());
    offer_two_factor().await?;
    let member = User::factory().create().await?;
    enrol(&app, &member).await?;
    app.travel(31.seconds());

    let first = app
        .post("/login")
        .form([
            ("email", member.email.as_str()),
            ("password", "password"),
            ("remember", "1"),
        ])
        .await;
    let code = current_code(&member).await?;

    let passed = app
        .post("/two-factor-challenge")
        .with_cookies_from(&first)
        .form([("code", code.as_str())])
        .await;

    passed
        .assert_authenticated_as(&member)
        .assert_cookie_present("two_factor_remember");

    app.post("/login")
        .with_cookies_from(&passed)
        .form([("email", member.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");

    // Another browser still gets the prompt...
    app.post("/login")
        .form([("email", member.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/two-factor-challenge");

    Ok(())
}
