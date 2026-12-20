use laravel::console::{Console, command};
use laravel::prelude::*;

use crate::models::{ActivityLog, SiteConfig};

/// Delete activity log entries older than the retention window set under Security.
#[command("activity:prune-logs")]
pub async fn prune_logs(
    /// Use this window instead of the configured one, once, without changing the setting.
    #[arg(long)]
    days: Option<u32>,
    /// How many rows each pass deletes.
    #[arg(long, default_value_t = 1000)]
    chunk: u64,
    /// Report what would be deleted without deleting anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let days = match days {
        Some(days) => Some(days).filter(|days| *days > 0),
        None => SiteConfig::load().await?.security.activity_log_retention(),
    };
    let Some(days) = days else {
        console.info("Activity log retention is off: nothing was pruned.");
        return Ok(());
    };

    let cutoff = laravel::now() - (days as i64).days();
    let expired = || ActivityLog::query().filter(ActivityLog::created_at.lt(cutoff.clone()));

    if dry_run {
        console.line(format!(
            "  would delete · {} entr(ies) older than {days} days",
            expired().count().await?
        ));
        return Ok(());
    }

    // In bounded passes: a table never pruned can hold years, and one unbounded delete holds
    // a lock long enough to stall the site.
    let chunk = chunk.max(100);
    let mut deleted = 0;
    loop {
        let pass = expired().oldest(ActivityLog::created_at).limit(chunk).delete().await?;
        deleted += pass;
        if pass < chunk {
            break;
        }
    }

    console.info(format!(
        "Pruned {deleted} activity log entr(ies) older than {days} days."
    ));

    Ok(())
}
