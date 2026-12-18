use laravel::console::{Console, command};
use laravel::db;
use laravel::prelude::*;

use crate::actions::account_deletion::{self, Outcome};
use crate::actions::account_lifecycle;
use crate::mail::AccountDeletionReminder;
use crate::models::{DeletionReminder, SiteConfig, User, UserStatus};

/// Warn accounts 5 days and 1 day before their scheduled deletion date.
#[command("account:send-deletion-reminders")]
pub async fn send_deletion_reminders(
    /// Report what would be sent without mailing or recording anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let config = SiteConfig::load().await?;
    let mut sent = 0;

    for reminder in DeletionReminder::ALL {
        for user in due_reminder(reminder).await? {
            if !dry_run && !claim(&user, reminder).await? {
                continue;
            }

            if !dry_run {
                let Some(scheduled_at) = user.deletion_scheduled_at else {
                    continue;
                };

                laravel::mail::to(&user)
                    .send(AccountDeletionReminder {
                        app_name: config.general.name.clone(),
                        name: user.name.clone(),
                        lead: reminder.lead().to_owned(),
                        date: account_deletion::format_date(scheduled_at),
                        cancel_url: account_deletion::cancel_url(&user)?,
                    })
                    .await?;
            }

            sent += 1;
            console.line(format!("  {} · #{} {}", reminder.lead(), user.id, user.email));
        }
    }

    console.info(format!(
        "{} {sent} reminder(s).",
        if dry_run { "Would send" } else { "Sent" }
    ));

    Ok(())
}

/// Delete or anonymize accounts whose deletion grace period has run out.
#[command("account:process-deletions")]
pub async fn process_deletions(
    /// Report what would happen without touching anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let (mut deleted, mut anonymized) = (0, 0);

    for user in account_deletion::due().await? {
        let label = format!("#{} {} <{}>", user.id, user.name, user.email);

        let outcome = match dry_run {
            true => account_deletion::outcome_for(&user).await,
            false => account_deletion::finalize(user).await,
        };

        // One account failing mustn't strand the rest of the run...
        match outcome {
            Ok(Outcome::Deleted) => {
                deleted += 1;
                console.line(format!("  deleted · {label}"));
            }
            Ok(Outcome::Anonymized) => {
                anonymized += 1;
                console.line(format!("  anonymized · {label}"));
            }
            Err(error) => {
                tracing::error!(%error, "Account deletion failed for {label}");
                console.error(format!("  failed · {label} · {error}"));
            }
        }
    }

    console.info(format!(
        "{} {deleted} account(s) permanently and anonymized {anonymized}.",
        if dry_run { "Would delete" } else { "Deleted" }
    ));

    Ok(())
}

/// Warn unverified accounts, then delete the ones still unverified after the grace period.
#[command("account:prune-unverified")]
pub async fn prune_unverified(
    /// Report what would happen without mailing or deleting anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let config = SiteConfig::load().await?;

    if !config.email.prunes_unverified() {
        console.info("Unverified account removal is off, or email verification is. Nothing to do.");

        return Ok(());
    }

    // Removals first, so an account warned on this run is never also removed on it...
    let mut deleted = 0;

    for user in account_lifecycle::due_unverified_deletion(&config.email).await? {
        let label = format!("#{} {}", user.id, user.email);

        if dry_run {
            deleted += 1;
            console.line(format!("  delete · {label}"));
            continue;
        }

        match account_lifecycle::delete_unverified(user).await {
            Ok(()) => {
                deleted += 1;
                console.line(format!("  deleted · {label}"));
            }
            Err(error) => {
                tracing::error!(%error, "Unverified account deletion failed for {label}");
                console.error(format!("  failed · {label} · {error}"));
            }
        }
    }

    let mut warned = 0;

    for user in account_lifecycle::due_unverified_warning(&config.email).await? {
        if dry_run || account_lifecycle::warn_unverified(&user, &config).await? {
            warned += 1;
            console.line(format!("  warned · #{} {}", user.id, user.email));
        }
    }

    console.info(format!(
        "{} {warned} warning(s) and {} {deleted} unverified account(s).",
        if dry_run { "Would send" } else { "Sent" },
        if dry_run { "would delete" } else { "deleted" },
    ));

    Ok(())
}

/// Send one "we missed you" to members who have gone quiet.
#[command("account:send-inactivity-reminders")]
pub async fn send_inactivity_reminders(
    /// Report what would be sent without mailing anything.
    #[arg(long)]
    dry_run: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    let config = SiteConfig::load().await?;

    if !config.accounts.inactivity_reminder {
        console.info("Inactivity reminders are off. Nothing to do.");

        return Ok(());
    }

    let mut sent = 0;

    for user in account_lifecycle::due_inactivity_reminder(&config).await? {
        if dry_run || account_lifecycle::remind_inactive(&user, &config).await? {
            sent += 1;
            console.line(format!("  reminded · #{} {}", user.id, user.email));
        }
    }

    console.info(format!(
        "{} {sent} reminder(s).",
        if dry_run { "Would send" } else { "Sent" }
    ));

    Ok(())
}

/// Accounts whose deletion falls inside this reminder's day-wide window.
async fn due_reminder(reminder: DeletionReminder) -> laravel::Result<Vec<User>> {
    let window_end = laravel::now().plus(reminder.days().days());
    let window_start = window_end.minus(1.day());

    User::query()
        .filter(User::status.eq(UserStatus::PendingDeletion))
        .filter(User::deletion_scheduled_at.gt(window_start.timestamp()))
        .filter(User::deletion_scheduled_at.le(window_end.timestamp()))
        .order_by(User::deletion_scheduled_at)
        .get()
        .await
}

/// The unique (user, reminder) pair is the claim: an overlapping run's insert is ignored.
async fn claim(user: &User, reminder: DeletionReminder) -> laravel::Result<bool> {
    let inserted = db::table("user_deletion_reminders")
        .insert_or_ignore([db::values! {
            user_id: user.id,
            reminder: reminder,
            sent_at: laravel::now().timestamp(),
        }])
        .await?;

    Ok(inserted > 0)
}
