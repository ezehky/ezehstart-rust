use laravel::console::{Console, command};

use crate::actions::email_campaigns;

/// Start the campaigns that are due and queue the next batch of every campaign that is sending.
#[command("email:send-campaigns")]
pub async fn send_campaigns(
    /// Count the campaigns that are due without sending or changing anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let counts = email_campaigns::sweep(dry_run).await?;

    if dry_run {
        console.info(format!("Would start {} campaign(s).", counts.started));

        return Ok(());
    }

    console.info(format!(
        "Started {}, queued {} email(s), {} failed, {} campaign(s) finished.",
        counts.started, counts.queued, counts.failed, counts.finished
    ));

    Ok(())
}
