mod accounts;
mod activity;
mod blog;
mod email;
mod inspire;
mod payments;
mod subscriptions;

use laravel::schedule::{self, Schedule};

/// The deletion warnings go out before the sweep, in the same morning, so nobody is told
/// their account goes tomorrow by a run that then deletes it.
///
/// Audit retention runs first, so the entries the account sweeps write are never the ones it
/// prunes.
#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule
        .command("activity:prune-logs")
        .daily_at("07:45")
        .without_overlapping();
    schedule
        .command("payments:prune-traces")
        .daily_at("07:50")
        .without_overlapping();
    schedule
        .command("account:send-deletion-reminders")
        .daily_at("08:00")
        .without_overlapping();
    schedule
        .command("account:process-deletions")
        .daily_at("08:15")
        .without_overlapping();
    schedule
        .command("account:prune-unverified")
        .daily_at("08:30")
        .without_overlapping();
    schedule
        .command("account:send-inactivity-reminders")
        .daily_at("10:00")
        .without_overlapping();
    schedule
        .command("blog:publish-scheduled")
        .every_minute()
        .without_overlapping();
    schedule
        .command("email:send-campaigns")
        .every_minute()
        .without_overlapping();
    schedule
        .command("payments:reconcile")
        .every_ten_minutes()
        .without_overlapping();
    schedule.command("subscriptions:sync").hourly().without_overlapping();
}
