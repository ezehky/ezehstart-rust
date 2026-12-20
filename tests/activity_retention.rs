use app::models::{ActivityAction, ActivityLog, SiteConfig};
use laravel::testing::prelude::*;

async fn entry(label: &str) -> laravel::Result<()> {
    ActivityLog::entry(ActivityAction::Login, label).save().await?;
    Ok(())
}

async fn retention(days: u32) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.security.activity_log_retention_days = days;
    config.save().await
}

#[laravel::test]
async fn the_trail_is_kept_until_a_window_is_set(app: Application) -> laravel::Result<()> {
    entry("old").await?;
    app.travel(400.days());

    app.command("activity:prune-logs").await.assert_successful();
    assert_eq!(ActivityLog::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn entries_older_than_the_window_go(app: Application) -> laravel::Result<()> {
    retention(90).await?;
    entry("old").await?;
    app.travel(60.days());
    entry("recent").await?;
    app.travel(40.days());

    app.command("activity:prune-logs --dry-run").await.assert_successful();
    assert_eq!(ActivityLog::query().count().await?, 2, "a dry run deletes nothing");

    app.command("activity:prune-logs --chunk=100").await.assert_successful();
    let left: Vec<_> = ActivityLog::query()
        .get()
        .await?
        .into_iter()
        .map(|log| log.description)
        .collect();
    assert_eq!(left, ["recent"]);

    Ok(())
}

#[laravel::test]
async fn a_window_is_never_shorter_than_thirty_days(app: Application) -> laravel::Result<()> {
    retention(1).await?;
    entry("last week").await?;
    app.travel(7.days());

    app.command("activity:prune-logs").await.assert_successful();
    assert_eq!(ActivityLog::query().count().await?, 1);

    // ...unless the command is told otherwise for one run.
    app.command("activity:prune-logs --days=5").await.assert_successful();
    assert_eq!(ActivityLog::query().count().await?, 0);

    Ok(())
}
