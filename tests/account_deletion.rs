use app::actions::account_deletion;
use app::mail::{AccountDeletionCancelled, AccountDeletionReminder, AccountDeletionScheduled};
use app::models::{ActivityAction, ActivityLog, SiteConfig, User, UserStatus};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn allow_deletion() -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.accounts.deletion = true;
    config.save().await
}

fn path_of(url: &str) -> &str {
    &url[url.find("/account/").expect("a restore path")..]
}

#[laravel::test]
async fn the_screen_is_closed_until_the_site_allows_deletion(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.get("/app/delete-account")
        .acting_as(&member)
        .await
        .assert_not_found();

    allow_deletion().await?;

    app.get("/app/delete-account")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("account/DeleteAccount")
        .equals("pending", false);

    Ok(())
}

#[laravel::test]
async fn asking_to_be_deleted_schedules_the_account_and_mails_the_date(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().create().await?;
    allow_deletion().await?;

    app.post("/app/delete-account")
        .acting_as(&member)
        .form([("password", "wrong"), ("confirmation", "DELETE")])
        .await
        .assert_invalid(&["password"]);

    app.post("/app/delete-account")
        .acting_as(&member)
        .form([("password", "password"), ("confirmation", "delete")])
        .await
        .assert_invalid(&["confirmation"]);

    app.post("/app/delete-account")
        .acting_as(&member)
        .form([("password", "password"), ("confirmation", "DELETE")])
        .await
        .assert_redirect();

    let member = member.fresh().await?.unwrap();

    assert_eq!(member.status, UserStatus::PendingDeletion);
    assert_eq!(account_deletion::days_remaining(&member), 30);
    mail.assert_sent::<AccountDeletionScheduled>();

    // Still theirs: the window exists so they can keep using it and change their mind...
    app.get("/app").acting_as(&member).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn cancelling_puts_the_account_back(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let member = User::factory().pending_deletion().create().await?;
    allow_deletion().await?;

    app.delete("/app/delete-account")
        .acting_as(&member)
        .await
        .assert_session_has("status", "Your account is no longer scheduled for deletion.");

    let member = member.fresh().await?.unwrap();

    assert_eq!(member.status, UserStatus::Active);
    assert!(member.deletion_scheduled_at.is_none());
    mail.assert_sent::<AccountDeletionCancelled>();

    Ok(())
}

#[laravel::test]
async fn the_emailed_link_cancels_without_signing_in(app: Application) -> laravel::Result<()> {
    let member = User::factory().pending_deletion().create().await?;
    let url = account_deletion::cancel_url(&member)?;

    app.get(format!("/account/restore/{}", member.id))
        .await
        .assert_forbidden();

    app.get(path_of(&url))
        .await
        .assert_redirect_to("/login")
        .assert_session_has(
            "status",
            "Welcome back. Your account is no longer scheduled for deletion.",
        );

    assert_eq!(member.fresh().await?.unwrap().status, UserStatus::Active);

    // Used twice, there is nothing left to undo...
    app.get(path_of(&url)).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn reminders_go_out_once_at_five_days_and_at_one_day(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let start = laravel::now();
    User::factory().pending_deletion().create().await?;

    app.command("account:send-deletion-reminders").await.assert_successful();
    mail.assert_nothing_sent();

    app.travel_to(start.plus(25.days().hours(1)));
    app.command("account:send-deletion-reminders").await.assert_successful();
    app.command("account:send-deletion-reminders").await.assert_successful();
    mail.assert_sent_times::<AccountDeletionReminder>(1);

    app.travel_to(start.plus(29.days().hours(1)));
    app.command("account:send-deletion-reminders").await.assert_successful();
    mail.assert_sent_times::<AccountDeletionReminder>(2);

    app.assert_database_count("user_deletion_reminders", 2).await;

    Ok(())
}

#[laravel::test]
async fn the_sweep_waits_for_the_window_to_close(app: Application) -> laravel::Result<()> {
    let member = User::factory().pending_deletion().create().await?;

    app.command("account:process-deletions").await.assert_successful();
    assert!(member.fresh().await?.is_some());

    app.travel(31.days());
    app.command("account:process-deletions").await.assert_successful();

    let anonymized = member.fresh().await?;

    // No history and the default switch: removed outright...
    assert!(anonymized.is_none());

    Ok(())
}

#[laravel::test]
async fn an_account_with_history_is_anonymized_and_set_aside(app: Application) -> laravel::Result<()> {
    let member = User::factory().pending_deletion().create().await?;
    create!(ActivityLog {
        user_id: member.id,
        action: ActivityAction::Login,
        description: "Signed in.",
    })
    .await?;

    app.travel(31.days());
    app.command("account:process-deletions").await.assert_successful();

    let anonymized = member.fresh().await?.unwrap();

    assert_eq!(anonymized.status, UserStatus::Deleted);
    assert_eq!(anonymized.name, "Anonymous User");
    assert_eq!(anonymized.email, format!("deleted-user-{}@anonymized.local", member.id));
    assert!(anonymized.deleted_at.is_some());

    Ok(())
}

#[laravel::test]
async fn turning_anonymizing_off_removes_even_an_account_with_history(app: Application) -> laravel::Result<()> {
    let member = User::factory().pending_deletion().create().await?;
    create!(ActivityLog {
        user_id: member.id,
        action: ActivityAction::Login,
        description: "Signed in.",
    })
    .await?;

    let mut config = SiteConfig::load().await?;
    config.accounts.anonymize_after_deletion = false;
    config.save().await?;

    app.travel(31.days());
    app.command("account:process-deletions").await.assert_successful();

    assert!(member.fresh().await?.is_none());

    Ok(())
}

#[laravel::test]
async fn a_dry_run_touches_nothing(app: Application) -> laravel::Result<()> {
    let member = User::factory().pending_deletion().create().await?;

    app.travel(31.days());
    app.command("account:process-deletions --dry-run")
        .await
        .assert_successful()
        .assert_output_contains("deleted");

    assert!(member.fresh().await?.is_some());

    Ok(())
}
