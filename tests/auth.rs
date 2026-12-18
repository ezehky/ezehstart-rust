use app::actions::OneTimeCode;
use app::mail::{PasswordResetCode, VerificationCode, Welcome};
use app::models::{SiteConfig, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_login_page_renders(app: Application) {
    app.get("/login")
        .await
        .assert_inertia()
        .component("auth/Login")
        .has("canRegister");
}

#[laravel::test]
async fn members_sign_in_to_their_own_workspace(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&user);

    app.get("/dashboard").acting_as(&user).await.assert_redirect_to("/app");
    app.assert_database_has("activity_logs", json!({ "user_id": user.id, "action": "login" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn the_address_is_matched_whatever_its_case(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "jane@example.com" }).await?;

    app.post("/login")
        .form([("email", "  Jane@Example.com "), ("password", "password")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_refused(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .form([("email", user.email.as_str()), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn suspended_accounts_cannot_sign_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().suspended().create().await?;

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid_messages(&[("email", "suspended")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn sign_in_is_throttled_per_address_and_client(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", user.email.as_str()), ("password", "nope")])
            .await;
    }

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid_messages(&[("email", "Too many sign-in attempts")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn registering_signs_in_and_emails_a_verification_code(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    app.post("/register")
        .form([
            ("name", "Jane Doe"),
            ("email", "Jane@Example.com"),
            ("password", "secret123"),
            ("password_confirmation", "secret123"),
            ("agreed_to_terms", "1"),
        ])
        .await
        .assert_redirect_to("/email/verify")
        .assert_authenticated();

    app.assert_database_has("users", json!({ "email": "jane@example.com", "user_type": "user" }))
        .await;
    mail.assert_sent_where::<Welcome>(|sent| sent.has_to("jane@example.com") && sent.mailable().code.is_some());

    Ok(())
}

#[laravel::test]
async fn registration_can_be_closed(app: Application) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.security.registration = false;
    config.save().await?;

    app.get("/register").await.assert_not_found();
    app.post("/register")
        .form([
            ("name", "Jane"),
            ("email", "jane@example.com"),
            ("password", "secret123"),
            ("password_confirmation", "secret123"),
        ])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn an_emailed_code_verifies_the_address(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let code = OneTimeCode::email_verification(&user).issue().await?;

    app.post("/email/verify")
        .acting_as(&user)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to("/dashboard");

    assert!(user.fresh().await?.unwrap().has_verified_email());

    Ok(())
}

#[laravel::test]
async fn five_wrong_guesses_destroy_the_code(app: Application) -> laravel::Result<()> {
    let user = User::factory().unverified().create().await?;
    let code = OneTimeCode::email_verification(&user).issue().await?;
    let wrong = if code == "000000" { "111111" } else { "000000" };

    for _ in 0..5 {
        app.post("/email/verify")
            .acting_as(&user)
            .form([("code", wrong)])
            .await
            .assert_invalid(&["code"]);
    }

    app.post("/email/verify")
        .acting_as(&user)
        .form([("code", code.as_str())])
        .await
        .assert_invalid(&["code"]);

    assert!(!user.fresh().await?.unwrap().has_verified_email());

    Ok(())
}

#[laravel::test]
async fn another_code_cannot_be_asked_for_inside_a_minute(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().unverified().create().await?;

    app.post("/email/verification-code")
        .acting_as(&user)
        .await
        .assert_valid(&["code"]);
    app.post("/email/verification-code")
        .acting_as(&user)
        .await
        .assert_invalid(&["code"]);
    mail.assert_sent_times::<VerificationCode>(1);

    app.travel(61.seconds());

    app.post("/email/verification-code")
        .acting_as(&user)
        .await
        .assert_valid(&["code"]);
    mail.assert_sent_times::<VerificationCode>(2);

    Ok(())
}

#[laravel::test]
async fn a_reset_code_is_only_mailed_to_real_accounts(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.post("/forgot-password")
        .form([("email", "nobody@example.com")])
        .await
        .assert_redirect_contains("/reset-password?email=nobody%40example.com")
        .assert_session_has("status", "If that address has an account, a reset code is on its way.");

    app.post("/forgot-password")
        .form([("email", user.email.as_str())])
        .await
        .assert_session_has("status", "If that address has an account, a reset code is on its way.");

    mail.assert_sent_times::<PasswordResetCode>(1);
    mail.assert_sent_to::<PasswordResetCode>(&user);

    Ok(())
}

#[laravel::test]
async fn a_reset_code_sets_a_new_password(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = OneTimeCode::password_reset(&user.email).issue().await?;

    app.post("/reset-password")
        .form([
            ("email", user.email.as_str()),
            ("code", code.as_str()),
            ("password", "brandnew123"),
            ("password_confirmation", "brandnew123"),
        ])
        .await
        .assert_redirect_to("/login");

    app.post("/login")
        .form([("email", user.email.as_str()), ("password", "brandnew123")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_reset_refuses_the_password_in_use(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = OneTimeCode::password_reset(&user.email).issue().await?;

    app.post("/reset-password")
        .form([
            ("email", user.email.as_str()),
            ("code", code.as_str()),
            ("password", "password1"),
            ("password_confirmation", "password1"),
        ])
        .await
        .assert_valid(&["password"]);

    let code = OneTimeCode::password_reset(&user.email).issue().await?;

    app.post("/reset-password")
        .form([
            ("email", user.email.as_str()),
            ("code", code.as_str()),
            ("password", "password1"),
            ("password_confirmation", "password1"),
        ])
        .await
        .assert_invalid_messages(&[("password", "haven't used before")]);

    Ok(())
}

#[laravel::test]
async fn signing_out_ends_the_session(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}
