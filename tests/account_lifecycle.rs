use app::mail::{InactivityReminder, UnverifiedAccountWarning};
use app::models::{SiteConfig, User};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_unverified_account_is_warned_then_removed(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let start = laravel::now();
    let unverified = User::factory().unverified().create().await?;
    let verified = User::factory().create().await?;

    app.travel_to(start.plus(1.day()));
    app.command("account:prune-unverified").await.assert_successful();
    mail.assert_nothing_sent();

    app.travel_to(start.plus(2.days().hours(1)));
    app.command("account:prune-unverified").await.assert_successful();
    mail.assert_sent_times::<UnverifiedAccountWarning>(1);
    assert!(unverified.fresh().await?.is_some());

    // The grace period counts from the warning, not from sign-up...
    app.travel_to(start.plus(3.days().hours(2)));
    app.command("account:prune-unverified").await.assert_successful();

    assert!(unverified.fresh().await?.is_none());
    assert!(verified.fresh().await?.is_some());
    mail.assert_sent_times::<UnverifiedAccountWarning>(1);

    Ok(())
}

#[laravel::test]
async fn nothing_is_pruned_while_verification_is_off(app: Application) -> laravel::Result<()> {
    let unverified = User::factory().unverified().create().await?;

    let mut config = SiteConfig::load().await?;
    config.email.verification = false;
    config.save().await?;

    app.travel(10.days());
    app.command("account:prune-unverified")
        .await
        .assert_successful()
        .assert_error_output_contains("Nothing to do");

    assert!(unverified.fresh().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn administrators_are_never_swept(app: Application) -> laravel::Result<()> {
    let admin = User::factory().admin().unverified().create().await?;

    app.travel(10.days());
    app.command("account:prune-unverified").await.assert_successful();
    app.travel(10.days());
    app.command("account:prune-unverified").await.assert_successful();

    assert!(admin.fresh().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_quiet_member_is_missed_once_per_absence(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let start = laravel::now();
    create!(User::factory() { last_seen_at: start.clone() }).await?;
    User::factory().create().await?;

    app.travel_to(start.plus(31.days()));
    app.command("account:send-inactivity-reminders")
        .await
        .assert_successful();
    app.command("account:send-inactivity-reminders")
        .await
        .assert_successful();

    // The never-seen account has nothing to be missed from...
    mail.assert_sent_times::<InactivityReminder>(1);

    Ok(())
}
