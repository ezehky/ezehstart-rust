use laravel::console::{Console, command};

use crate::actions::{payment_traces, payments};

/// Ask the vendor about checkouts still processing, and give up on ones long expired. The
/// safety net for a webhook that never came.
#[command("payments:reconcile")]
pub async fn reconcile(
    /// Count what would be checked without asking any vendor.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let counts = payments::reconcile(dry_run).await?;

    if dry_run {
        console.info(format!("Would check {} payment(s).", counts.checked));

        return Ok(());
    }

    console.info(format!(
        "Checked {}: {} confirmed, {} closed, {} abandoned, {} could not be asked.",
        counts.checked, counts.confirmed, counts.closed, counts.abandoned, counts.errors
    ));

    Ok(())
}

/// Delete payment traces older than PAYMENTS_TRACING_RETENTION days. Runs whether or not
/// tracing is on now, so traces from when it was on still age out.
#[command("payments:prune-traces")]
pub async fn prune_traces(
    /// Use this window instead of the configured one, once.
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
    let days = days
        .filter(|days| *days > 0)
        .unwrap_or_else(payment_traces::retention_days);
    let count = payment_traces::prune(days, chunk.max(100), dry_run).await?;

    if dry_run {
        console.line(format!("  would delete · {count} trace(s) older than {days} days"));
    } else {
        console.info(format!("Pruned {count} payment trace(s) older than {days} days."));
    }

    Ok(())
}
