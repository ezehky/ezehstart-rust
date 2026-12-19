use laravel::console::{Console, command};

use crate::actions::blog;

/// Publish scheduled posts whose moment has come. Runs every minute: a post scheduled for
/// 09:00 that appears at 09:15 has missed what it was scheduled for.
#[command("blog:publish-scheduled")]
pub async fn publish_scheduled(
    /// Publish these scheduled post ids now, whatever their date.
    #[arg(long)]
    post: Vec<u64>,
    /// Report what would be published without changing anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let published = blog::publish_due(&post, dry_run).await?;

    for post in &published {
        console.line(format!("  published · #{} {}", post.id, post.title));
    }

    console.info(format!(
        "{} {} post(s).",
        if dry_run { "Would publish" } else { "Published" },
        published.len()
    ));

    Ok(())
}
