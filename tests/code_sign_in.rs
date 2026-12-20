use app::actions::OneTimeCode;
use app::mail::{ConfirmationCode, SignInCode};
use app::models::{SiteConfig, SocialProvider, User, UserConnectedAccount};
use laravel::hash::PasswordHash;
use laravel::mail;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

async fn passwordless() -> laravel::Result<User> {
    let mut user = User::factory().create().await?;
    update!(user {
        password: None::<PasswordHash>
    })
    .await?;

    Ok(user)
}

fn mailed_code(mail: &mail::MailFake) -> String {
    mail.sent::<SignInCode>()
        .last()
        .expect("a code was mailed")
        .mailable()
        .code
        .clone()
}

#[laravel::test]
async fn a_known_address_signs_in_with_the_code_it_was_sent(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;

    let started = app.post("/login/code").form([("email", member.email.as_str())]).await;
    started.assert_redirect_to("/login/code");
    let code = mailed_code(&mail);

    app.post("/login/code/verify")
        .with_cookies_from(&started)
        .form([("code", code.as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated_as(&member);

    Ok(())
}

#[laravel::test]
async fn a_wrong_code_signs_nobody_in(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let member = User::factory().create().await?;

    let started = app.post("/login/code").form([("email", member.email.as_str())]).await;

    app.post("/login/code/verify")
        .with_cookies_from(&started)
        .form([("code", "000000")])
        .await
        .assert_invalid(&["code"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn an_unknown_address_gives_its_details_and_gets_an_account_without_a_password(
    app: Application,
) -> laravel::Result<()> {
    let mail = mail::fake();

    let started = app.post("/login/code").form([("email", "new@example.test")]).await;
    mail.assert_not_sent::<SignInCode>();

    let details = app
        .put("/login/code")
        .with_cookies_from(&started)
        .form([("name", "Grace Hopper"), ("agreed_to_terms", "1")])
        .await;
    details.assert_redirect_to("/login/code");
    mail.assert_sent_where::<SignInCode>(|sent| sent.has_to("new@example.test") && sent.mailable().new_account);

    app.post("/login/code/verify")
        .with_cookies_from(&details)
        .form([("code", mailed_code(&mail).as_str())])
        .await
        .assert_redirect_to("/dashboard")
        .assert_authenticated();

    let user = User::first_where(User::email.eq("new@example.test"))
        .await?
        .expect("account created");
    assert_eq!(user.name, "Grace Hopper");
    assert!(!user.has_password());
    assert!(user.has_verified_email());

    Ok(())
}

#[laravel::test]
async fn the_switch_closes_the_routes(app: Application) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.security.email_code_sign_in = false;
    config.save().await?;

    app.get("/login/code").await.assert_not_found();
    app.post("/login/code")
        .form([("email", "a@example.test")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_password_attempt_on_an_account_without_one_says_how_to_get_in(app: Application) -> laravel::Result<()> {
    let member = passwordless().await?;

    app.post("/login")
        .form([("email", member.email.as_str()), ("password", "anything-at-all")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn an_account_without_a_password_sets_one_with_an_emailed_code(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = passwordless().await?;

    app.put("/app/security/password")
        .acting_as(&member)
        .form([
            ("email_code", "123456"),
            ("password", "secret-pass-42"),
            ("password_confirmation", "secret-pass-42"),
        ])
        .await
        .assert_invalid(&["email_code"]);

    app.post("/app/security/confirmation-codes")
        .acting_as(&member)
        .form([("purpose", "set-password")])
        .await
        .assert_redirect();
    let code = mail
        .sent::<ConfirmationCode>()
        .last()
        .expect("mailed")
        .mailable()
        .code
        .clone();

    app.put("/app/security/password")
        .acting_as(&member)
        .form([
            ("email_code", code.as_str()),
            ("password", "secret-pass-42"),
            ("password_confirmation", "secret-pass-42"),
        ])
        .await
        .assert_redirect();

    assert!(User::find(member.id).await?.expect("kept").has_password());

    Ok(())
}

#[laravel::test]
async fn a_code_asked_for_one_change_cannot_be_spent_on_another(app: Application) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.accounts.deletion = true;
    config.save().await?;
    let member = passwordless().await?;
    let code = OneTimeCode::confirmation(&member, "set-password").issue().await?;

    app.post("/app/delete-account")
        .acting_as(&member)
        .form([("confirmation", "DELETE"), ("email_code", code.as_str())])
        .await
        .assert_invalid(&["email_code"]);

    let code = OneTimeCode::confirmation(&member, "delete-account").issue().await?;
    app.post("/app/delete-account")
        .acting_as(&member)
        .form([("confirmation", "DELETE"), ("email_code", code.as_str())])
        .await
        .assert_redirect();
    assert!(
        User::find(member.id)
            .await?
            .expect("kept")
            .deletion_scheduled_at
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn an_account_with_a_password_types_it_instead(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/app/security/confirmation-codes")
        .acting_as(&member)
        .form([("purpose", "set-password")])
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_only_way_in_cannot_be_disconnected(app: Application) -> laravel::Result<()> {
    let member = passwordless().await?;
    create!(UserConnectedAccount {
        user_id: member.id,
        provider: SocialProvider::Google,
        provider_id: "google-1",
    })
    .await?;

    app.delete("/app/security/connected-accounts/google")
        .acting_as(&member)
        .await
        .assert_redirect();

    app.assert_database_has("user_connected_accounts", json!({ "user_id": member.id }))
        .await;

    Ok(())
}
