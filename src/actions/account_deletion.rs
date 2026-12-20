//! Account deletion, which is a grace period rather than an event.
//!
//! Asking to be deleted moves the account to `PendingDeletion` and records the date the sweep
//! may act. Nothing is destroyed before then, and `cancel` puts everything back. At the end of
//! the window an account with history is anonymized (when the site says so) and one without
//! is removed outright.

use laravel::db::{self, col};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::{mail, str, url};

use crate::actions::{image_library, newsletter, video_library};
use crate::http::handlers::account::deletion_link;
use crate::mail::{AccountDeletionCancelled, AccountDeletionScheduled};
use crate::models::{
    ActivityAction, ActivityLog, Passkey, SiteConfig, User, UserConnectedAccount, UserDeletionReminder, UserProfile,
    UserStatus,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Deleted,
    Anonymized,
}

/// Put the account into its grace period and mail the date. Returns the date the sweep acts on.
pub async fn schedule(user: &mut User, request: &Request) -> laravel::Result<Timestamp> {
    let config = SiteConfig::load().await?;
    let scheduled_at = laravel::now().plus(config.accounts.deletion_days().days()).timestamp();

    db::transaction(async |_| {
        update!(user {
            status: UserStatus::PendingDeletion,
            deletion_requested_at: laravel::now(),
            deletion_scheduled_at: scheduled_at,
        })
        .await?;

        // A request cancelled earlier leaves its claims behind, and a second request deserves
        // its warnings all over again...
        forget_reminders(user).await?;

        ActivityLog::entry(
            ActivityAction::AccountDeleteSchedule,
            "Asked for their account to be deleted.",
        )
        .by(user)
        .from(request)
        .save()
        .await?;

        Ok(())
    })
    .await?;

    mail::to(&*user)
        .send(AccountDeletionScheduled {
            app_name: config.general.name,
            name: user.name.clone(),
            date: format_date(scheduled_at),
            cancel_url: cancel_url(user)?,
        })
        .await?;

    Ok(scheduled_at)
}

/// A change of mind. The claims go too, so the account is left exactly as it was.
pub async fn cancel(user: &mut User, request: &Request, notify: bool) -> laravel::Result<()> {
    db::transaction(async |_| {
        update!(user {
            status: UserStatus::Active,
            deletion_requested_at: None::<Timestamp>,
            deletion_scheduled_at: None::<Timestamp>,
        })
        .await?;

        forget_reminders(user).await?;

        ActivityLog::entry(
            ActivityAction::AccountDeleteCancel,
            "Cancelled the deletion of their account.",
        )
        .by(user)
        .from(request)
        .save()
        .await?;

        Ok(())
    })
    .await?;

    if notify {
        mail::to(&*user)
            .send(AccountDeletionCancelled {
                app_name: SiteConfig::load().await?.general.name,
                name: user.name.clone(),
            })
            .await?;
    }

    Ok(())
}

pub fn is_pending(user: &User) -> bool {
    user.status == UserStatus::PendingDeletion && user.deletion_scheduled_at.is_some()
}

/// Calendar days left, floored at zero: a window already passed reads as today.
pub fn days_remaining(user: &User) -> i64 {
    match user.deletion_scheduled_at {
        Some(at) if is_pending(user) => at
            .in_tz("UTC")
            .map_or(0, |zoned| laravel::time::today().diff_in_days(&zoned.date()).max(0)),
        _ => 0,
    }
}

/// The link in every deletion email that cancels without signing in. It stops working when
/// the window closes, because by then there is nothing left to cancel.
pub fn cancel_url(user: &User) -> laravel::Result<String> {
    let expires = user.deletion_scheduled_at.unwrap_or_else(|| laravel::now().timestamp());

    Ok(url::temporary_signed_route(deletion_link::show, expires, user)?.to_string())
}

/// Accounts whose window has run out, oldest first.
pub async fn due() -> laravel::Result<Vec<User>> {
    User::query()
        .filter(User::status.eq(UserStatus::PendingDeletion))
        .filter(User::deletion_scheduled_at.le(laravel::now().timestamp()))
        .order_by(User::deletion_scheduled_at)
        .get()
        .await
}

/// What `finalize` would do, without doing it.
pub async fn outcome_for(user: &User) -> laravel::Result<Outcome> {
    let anonymizes = SiteConfig::load().await?.accounts.anonymize_after_deletion;

    Ok(match anonymizes && has_history(user).await? {
        true => Outcome::Anonymized,
        false => Outcome::Deleted,
    })
}

/// Carry out the deletion the account asked for. An account nothing points at is always
/// removed outright: an anonymized shell would be worse for somebody who asked to be forgotten.
pub async fn finalize(user: User) -> laravel::Result<Outcome> {
    let outcome = outcome_for(&user).await?;

    match outcome {
        Outcome::Anonymized => anonymize(user).await?,
        Outcome::Deleted => {
            let description = format!("Deleted account #{} at the end of its deletion window.", user.id);

            hard_delete(user, None, ActivityAction::AccountDelete, description, None).await?;
        }
    }

    Ok(outcome)
}

/// History worth keeping the row for. Add each relation that counts the moment the project
/// grows one: orders, enrolments...
pub async fn has_history(user: &User) -> laravel::Result<bool> {
    Ok(user.activity_logs().exists().await? || user.transactions().exists().await?)
}

/// Strip everything personal but keep the row, so records pointing at it still resolve.
pub async fn anonymize(mut user: User) -> laravel::Result<()> {
    let id = user.id;

    db::transaction(async |_| {
        newsletter::forget(&user).await?;

        update!(user {
            name: "Anonymous User",
            email: format!("deleted-user-{id}@anonymized.local"),
            phone_number: None::<String>,
            avatar: None::<String>,
            password: str::random(40),
            status: UserStatus::Deleted,
            gates: None::<laravel::db::Json<crate::models::GateMap>>,
            deletion_requested_at: None::<Timestamp>,
            deletion_scheduled_at: None::<Timestamp>,
            deleted_at: laravel::now(),
        })
        .await?;

        update!(UserProfile::query().filter(UserProfile::user_id.eq(id)) {
            gender: None::<String>,
            city: None::<String>,
            bio: None::<String>,
            work: None::<String>,
        })
        .await?;

        // A key on somebody's device, or a provider identity, is a way back in, and its name is theirs.
        Passkey::query().filter(Passkey::user_id.eq(id)).delete().await?;
        UserConnectedAccount::query()
            .filter(UserConnectedAccount::user_id.eq(id))
            .delete()
            .await?;
        forget_reminders(&user).await?;
        end_sessions(id).await?;

        ActivityLog::entry(
            ActivityAction::AccountAnonymize,
            format!("Anonymized account #{id} at the end of its deletion window."),
        )
        .on("user", id)
        .save()
        .await?;

        Ok(())
    })
    .await
}

/// Remove the account and everything it owns. Its own activity goes with it; the entry
/// recording the removal survives because it belongs to whoever did it, or to nobody.
pub async fn hard_delete(
    user: User,
    actor: Option<&User>,
    action: ActivityAction,
    description: String,
    request: Option<&Request>,
) -> laravel::Result<()> {
    let id = user.id;

    let files = db::transaction(async |_| {
        ActivityLog::query()
            .filter(ActivityLog::user_id.eq(id))
            .delete()
            .await?;
        end_sessions(id).await?;
        newsletter::forget(&user).await?;
        let files = image_library::purge(id).await?;
        video_library::purge(id).await?;
        user.delete().await?;

        let mut entry = ActivityLog::entry(action, description).by_maybe(actor).on("user", id);

        if let Some(request) = request {
            entry = entry.from(request);
        }

        entry.save().await?;

        Ok(files)
    })
    .await?;

    image_library::delete_files(files).await
}

/// Put an anonymized row back in the listings. This restores the record, not the person:
/// the name, address and password were overwritten before it was set aside.
pub async fn restore(admin: &User, mut user: User, request: &Request) -> laravel::Result<()> {
    update!(user {
        deleted_at: None::<Timestamp>
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::AccountRestore,
        format!("Restored account record #{}.", user.id),
    )
    .by(admin)
    .on("user", user.id)
    .from(request)
    .save()
    .await
    .map(drop)
}

/// Finish the erasure anonymizing only went halfway through. Deliberately an administrator's
/// decision at full access, never something the sweep does on its own.
pub async fn purge(admin: &User, user: User, request: &Request) -> laravel::Result<()> {
    let description = format!("Purged account record #{} ({}).", user.id, user.email);

    hard_delete(
        user,
        Some(admin),
        ActivityAction::AccountPurge,
        description,
        Some(request),
    )
    .await
}

pub fn format_date(at: Timestamp) -> String {
    at.format("%B %-d, %Y").to_string()
}

async fn forget_reminders(user: &User) -> laravel::Result<()> {
    UserDeletionReminder::query()
        .filter(UserDeletionReminder::user_id.eq(user.id))
        .delete()
        .await?;

    Ok(())
}

/// The sessions table names a user without a foreign key, so nothing cascades there...
async fn end_sessions(user_id: u64) -> laravel::Result<()> {
    db::table("sessions")
        .filter(col("user_id").eq(user_id))
        .delete()
        .await?;

    Ok(())
}
