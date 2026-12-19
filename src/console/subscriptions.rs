use laravel::console::{Console, command};

use crate::actions::subscriptions;

/// End the trials that ran out and bring every live subscription into step with its vendor.
/// The safety net for a subscription webhook that never came.
#[command("subscriptions:sync")]
pub async fn sync(
    /// Count what would be checked without asking any vendor or changing anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let counts = subscriptions::sync(dry_run).await?;

    if dry_run {
        console.info(format!(
            "Would end {} trial(s) and check {} subscription(s).",
            counts.ended, counts.checked
        ));

        return Ok(());
    }

    console.info(format!(
        "Checked {}: {} ended, {} could not be asked.",
        counts.checked, counts.ended, counts.errors
    ));

    Ok(())
}
