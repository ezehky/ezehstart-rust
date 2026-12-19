//! The two things the app does to an account nobody asked it to: removing one that never
//! verified its address, and nudging one that has gone quiet.
//!
//! Both only ever touch active member accounts. An administrator is never swept or nudged,
//! and an account in its deletion window has a sweep of its own.

use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::actions::{account_deletion, email_templates};
use crate::http::handlers::{auth, dashboard};
use crate::mail::{InactivityReminder, UnverifiedAccountWarning};
use crate::models::{ActivityAction, EmailSettings, SiteConfig, SystemEmail, User, UserStatus, UserType};

/// Unverified accounts old enough for the warning that haven't had it.
pub async fn due_unverified_warning(email: &EmailSettings) -> laravel::Result<Vec<User>> {
    let cutoff = laravel::now().minus(email.unverified_notice_days().days()).timestamp();

    User::query()
        .filter(unverified())
        .filter(User::unverified_notice_sent_at.is_null())
        .filter(User::created_at.le(cutoff))
        .order_by(User::id)
        .get()
        .await
}

/// Unverified accounts warned at least the grace period ago. Counted from the warning rather
/// than from sign-up, so an account that was already old when the sweep first saw it still
/// gets the whole window it was promised.
pub async fn due_unverified_deletion(email: &EmailSettings) -> laravel::Result<Vec<User>> {
    let cutoff = laravel::now().minus(email.unverified_grace_days().days()).timestamp();

    User::query()
        .filter(unverified())
        .filter(User::unverified_notice_sent_at.le(cutoff))
        .order_by(User::id)
        .get()
        .await
}

/// Claim the warning, then send it. The claim is a conditional update, so two overlapping
/// runs can't both mail the same account. False when the other run got there first.
pub async fn warn_unverified(user: &User, config: &SiteConfig) -> laravel::Result<bool> {
    let claimed = update!(User::query()
        .filter(User::id.eq(user.id))
        .filter(User::unverified_notice_sent_at.is_null()) {
        unverified_notice_sent_at: laravel::now(),
    })
    .await?
        > 0;

    if claimed {
        let days = config.email.unverified_grace_days();
        let url = route!(auth::email_verification::show)?.to_string();
        let redesigned = email_templates::system_mail(
            SystemEmail::UnverifiedWarning,
            user,
            &[
                ("unverified.days_left", days.to_string()),
                ("unverified.verify_url", url.clone()),
            ],
        )
        .await?;
        match redesigned {
            Some(redesigned) => mail::to(user).send(redesigned).await?,
            None => {
                mail::to(user)
                    .send(UnverifiedAccountWarning {
                        app_name: config.general.name.clone(),
                        name: user.name.clone(),
                        days,
                        url,
                    })
                    .await?
            }
        };
    }

    Ok(claimed)
}

/// The audit trail has no actor for a scheduled run, so the application log gets a line as
/// well: a deletion nobody asked for should leave a trace somewhere...
pub async fn delete_unverified(user: User) -> laravel::Result<()> {
    tracing::info!(
        user_id = user.id,
        email = %user.email,
        created_at = %user.created_at,
        warned_at = ?user.unverified_notice_sent_at,
        "Unverified account removed",
    );

    let description = format!("Removed unverified account #{}.", user.id);

    account_deletion::hard_delete(user, None, ActivityAction::AccountDelete, description, None).await
}

/// Members not seen for the configured days who haven't been reminded since they were last
/// seen. An account never seen is left alone: "we missed you" to somebody who never came is spam.
pub async fn due_inactivity_reminder(config: &SiteConfig) -> laravel::Result<Vec<User>> {
    let cutoff = laravel::now()
        .minus(config.accounts.inactivity_reminder_days().days())
        .timestamp();

    let mut query = User::query()
        .filter(active_members())
        .filter(User::last_seen_at.le(cutoff))
        .filter(not_reminded_since_seen());

    // Only a proven address while verification is on; an unverified one belongs to the sweep above...
    if config.email.verification {
        query = query.filter(User::email_verified_at.is_not_null());
    }

    query.order_by(User::id).get().await
}

/// Claim the reminder for this absence, then send it. False when an overlapping run won.
pub async fn remind_inactive(user: &User, config: &SiteConfig) -> laravel::Result<bool> {
    let claimed = update!(User::query()
        .filter(User::id.eq(user.id))
        .filter(not_reminded_since_seen()) {
        inactivity_reminder_sent_at: laravel::now(),
    })
    .await?
        > 0;

    if claimed {
        let days_away = user
            .last_seen_at
            .map_or(0, |seen: Timestamp| seen.diff_in_days(&laravel::now().timestamp()));

        let url = route!(dashboard::show)?.to_string();
        let redesigned = email_templates::system_mail(
            SystemEmail::InactivityReminder,
            user,
            &[
                ("inactivity.days", days_away.to_string()),
                ("inactivity.login_url", url.clone()),
            ],
        )
        .await?;
        match redesigned {
            Some(redesigned) => mail::to(user).send(redesigned).await?,
            None => {
                mail::to(user)
                    .send(InactivityReminder {
                        app_name: config.general.name.clone(),
                        name: user.name.clone(),
                        days_away,
                        url,
                    })
                    .await?
            }
        };
    }

    Ok(claimed)
}

fn active_members() -> laravel::db::Condition {
    User::user_type.eq(UserType::User) & User::status.eq(UserStatus::Active) & User::is_live()
}

/// Active members with no verified address. Money history isn't something a schedule gets
/// to erase, so once the ledger lands, accounts with rows there must be excluded here.
/// An account with ledger rows behind it is never pruned, verified or not: the money is a record...
fn unverified() -> laravel::db::Condition {
    active_members() & User::email_verified_at.is_null() & !User::transactions.exists()
}

fn not_reminded_since_seen() -> laravel::db::Condition {
    User::last_seen_at.is_not_null()
        & (User::inactivity_reminder_sent_at.is_null() | User::inactivity_reminder_sent_at.lt(User::last_seen_at))
}
