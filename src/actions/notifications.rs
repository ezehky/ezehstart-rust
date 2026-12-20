//! The bell menu. Every notice goes through `notify` or `notify_team`, so a type an
//! administrator switched off and a switch an account holder turned off are always asked.
//! A notice is a convenience, never the record: callers report a failure rather than fail.

use laravel::db::Builder;
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::{
    GateAccess, Notification, NotificationKind, NotificationPreference, NotificationTopic, NotificationType, User,
    UserStatus, UserType,
};

/// Entries the bell holds; older ones stay in the table until cleared.
pub const RECENT: u64 = 10;

/// Leave a notice in this account's bell, unless it switched the topic's kind off. An
/// anonymized account has nobody left to read it.
pub async fn notify(
    user: &User,
    topic: NotificationTopic,
    message: impl Into<String>,
    url: Option<&str>,
) -> laravel::Result<Option<Notification>> {
    if user.deleted_at.is_some() {
        return Ok(None);
    }
    if let Some(kind) = topic.kind()
        && !wants(user.id, kind).await?
    {
        return Ok(None);
    }

    let message: String = message.into().chars().take(500).collect();
    let notification = create!(Notification {
        user_id: user.id,
        topic: topic.key(),
        message,
        url: url.map(str::to_owned),
    })
    .await?;

    Ok(Some(notification))
}

/// A change to how this account signs in. Left even when the holder made the change, because
/// the point is the case where they didn't; a failure is reported, never returned.
pub async fn security_alert(user: &User, message: &str) {
    let security = match user.is_admin() {
        true => "/app-splash/security",
        false => "/app/security",
    };
    let message = format!("{message} If this wasn't you, change your password straight away.");

    if let Err(error) = notify(user, NotificationTopic::SecurityAlert, message, Some(security)).await {
        laravel::report(error);
    }
}

/// Tell the administrators who can act on it: active ones whose gates reach the screen the
/// notice points at. Returns how many were told.
pub async fn notify_team(
    gate: &str,
    topic: NotificationTopic,
    message: &str,
    url: Option<&str>,
) -> laravel::Result<usize> {
    let admins = User::query()
        .filter(User::user_type.eq(UserType::Admin) & User::is_live() & User::status.eq(UserStatus::Active))
        .get()
        .await?;
    let mut told = 0;

    for admin in admins {
        if admin.can_access(gate, GateAccess::View).await? && notify(&admin, topic, message, url).await?.is_some() {
            told += 1;
        }
    }

    Ok(told)
}

/// Whether this account takes notices of a kind the code raises. A shipped type is never
/// deleted, so a missing row means it was never seeded and the notice goes.
pub async fn wants(user_id: u64, kind: NotificationKind) -> laravel::Result<bool> {
    match NotificationType::first_where(NotificationType::slug.eq(kind.slug())).await? {
        Some(notification_type) => accepts(user_id, &notification_type).await,
        None => Ok(true),
    }
}

/// The type must still be on; then the account's own switch decides, or failing one the
/// type's default.
pub async fn accepts(user_id: u64, notification_type: &NotificationType) -> laravel::Result<bool> {
    if !notification_type.is_active {
        return Ok(false);
    }

    let choice = NotificationPreference::first_where(
        NotificationPreference::user_id.eq(user_id)
            & NotificationPreference::notification_type_id.eq(notification_type.id),
    )
    .await?;

    Ok(choice.map_or(notification_type.enabled_by_default, |choice| choice.enabled))
}

/// The live, active members a type currently reaches, for a campaign audience.
pub fn subscribers(notification_type: &NotificationType) -> Builder<User> {
    let members = User::query()
        .filter(User::user_type.eq(UserType::User) & User::is_live() & User::status.eq(UserStatus::Active));
    let chose = |enabled: bool| {
        User::notification_preferences.exists_where(
            NotificationPreference::notification_type_id.eq(notification_type.id)
                & NotificationPreference::enabled.eq(enabled),
        )
    };

    match (notification_type.is_active, notification_type.enabled_by_default) {
        (false, _) => members.filter(User::id.eq(0)),
        (true, true) => members.filter(!chose(false)),
        (true, false) => members.filter(chose(true)),
    }
}

/// Record the settings page as sent: every type on offer is on when its id is in `enabled`
/// and off otherwise. An id for anything not on offer is ignored.
pub async fn save_choices(user: &User, enabled: &[u64]) -> laravel::Result<()> {
    for notification_type in NotificationType::offered().await? {
        NotificationPreference::update_or_create(
            NotificationPreference::user_id.eq(user.id)
                & NotificationPreference::notification_type_id.eq(notification_type.id),
            create!(NotificationPreference {
                user_id: user.id,
                notification_type_id: notification_type.id,
                enabled: enabled.contains(&notification_type.id),
            }),
        )
        .await?;
    }

    Ok(())
}

pub async fn unread_count(user: &User) -> laravel::Result<u64> {
    own(user).filter(Notification::is_unread()).count().await
}

pub async fn recent(user: &User) -> laravel::Result<Vec<Notification>> {
    own(user)
        .latest(Notification::created_at)
        .order_by(Notification::id.desc())
        .limit(RECENT)
        .get()
        .await
}

/// `None` for somebody else's entry, which is left alone.
pub async fn mark_read(user: &User, mut notification: Notification) -> laravel::Result<Option<Notification>> {
    if notification.user_id != user.id {
        return Ok(None);
    }
    if notification.read_at.is_none() {
        update!(notification {
            read_at: laravel::now()
        })
        .await?;
    }

    Ok(Some(notification))
}

pub async fn mark_all_read(user: &User) -> laravel::Result<()> {
    update!(own(user).filter(Notification::is_unread()) {
        read_at: laravel::now(),
    })
    .await?;

    Ok(())
}

pub async fn clear(user: &User) -> laravel::Result<()> {
    own(user).delete().await?;

    Ok(())
}

fn own(user: &User) -> Builder<Notification> {
    Notification::query().filter(Notification::user_id.eq(user.id))
}
