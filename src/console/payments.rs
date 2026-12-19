use laravel::console::{Console, command};

use crate::actions::payments;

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
