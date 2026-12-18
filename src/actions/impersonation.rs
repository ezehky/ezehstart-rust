//! Signing in as somebody else, so support can see what they see.
//!
//! The most dangerous thing an administrator can do, so it is built on the assumption that it
//! will one day be abused or forgotten about:
//!
//! - Never administrator to administrator. Becoming a peer is privilege escalation with a
//!   support story attached, and the trail would credit the wrong person.
//! - The real identity lives in the session, never in a link that gets copied and replayed.
//! - Both ends are logged as the administrator.
//! - It expires, so a forgotten tab closes itself.
//! - Account-altering screens are closed while it runs (`not_impersonating`). It is for looking.

use laravel::auth::Auth;
use laravel::prelude::*;

use crate::models::{ActivityAction, ActivityLog, User};

const IMPERSONATOR_KEY: &str = "impersonator_id";
const STARTED_KEY: &str = "impersonation_started_at";

pub const MAX_MINUTES: i64 = 60;

pub fn is_impersonating(session: &Session) -> bool {
    session.has(IMPERSONATOR_KEY)
}

pub async fn impersonator(session: &Session) -> laravel::Result<Option<User>> {
    match session.get::<u64>(IMPERSONATOR_KEY) {
        Some(id) => User::find(id).await,
        None => Ok(None),
    }
}

/// Minutes left in this sitting, zero when it's over or not running.
pub fn minutes_remaining(session: &Session) -> i64 {
    let Some(started_at) = session.get::<i64>(STARTED_KEY) else {
        return 0;
    };

    let elapsed = (laravel::now().timestamp().as_second() - started_at) / 60;

    (MAX_MINUTES - elapsed).max(0)
}

pub fn has_expired(session: &Session) -> bool {
    is_impersonating(session) && minutes_remaining(session) == 0
}

/// Why this account can't be impersonated, or `None` when it can.
pub fn blocked_reason(session: &Session, admin: &User, target: &User) -> Option<&'static str> {
    if is_impersonating(session) {
        return Some("You are already viewing the site as somebody else. Return to your own account first.");
    }

    if !admin.is_admin() {
        return Some("Only an administrator can view the site as another account.");
    }

    if admin.id == target.id {
        return Some("You are already signed in as yourself.");
    }

    // The one refusal that isn't about convenience: a peer's gates would be yours...
    if target.is_admin() {
        return Some("An administrator cannot be impersonated.");
    }

    // The workspace guard would turn this account away, and the swap would look broken...
    if target.status.blocked_message().is_some() || target.deleted_at.is_some() {
        return Some("That account cannot sign in at the moment, so there is nothing to see as them.");
    }

    None
}

/// Become the target. Logged before the swap, so the entry belongs to the administrator.
pub async fn start(
    auth: &Auth<User>,
    session: &Session,
    admin: &User,
    target: &User,
    request: &Request,
) -> laravel::Result<()> {
    ActivityLog::entry(
        ActivityAction::ImpersonationStart,
        format!("Started viewing the site as {} ({}).", target.name, target.email),
    )
    .by(admin)
    .on("user", target.id)
    .from(request)
    .save()
    .await?;

    auth.login(target).await?;

    // Written after the login, which migrates the session...
    session.put(IMPERSONATOR_KEY, admin.id);
    session.put(STARTED_KEY, laravel::now().timestamp().as_second());

    Ok(())
}

/// Hand the session back to the administrator who started it. Returns them, or `None` when
/// there is nobody to hand back to, in which case the session is ended rather than left
/// signed in as an account its holder never signed in to.
pub async fn stop(auth: &Auth<User>, session: &Session, request: &Request) -> laravel::Result<Option<User>> {
    let admin = impersonator(session).await?;
    let target = auth.user().await?;

    forget(session);

    // The current device only: a full logout would rotate the member's remember token and
    // sign them out everywhere for something they never did...
    let Some(admin) = admin.filter(User::is_admin) else {
        auth.logout_current_device().await?;

        return Ok(None);
    };

    auth.login(&admin).await?;

    let mut entry = ActivityLog::entry(
        ActivityAction::ImpersonationStop,
        match &target {
            Some(target) => format!("Stopped viewing the site as {} ({}).", target.name, target.email),
            None => "Stopped viewing the site as another account.".to_owned(),
        },
    )
    .by(&admin)
    .from(request);

    if let Some(target) = &target {
        entry = entry.on("user", target.id);
    }

    entry.save().await?;

    Ok(Some(admin))
}

pub fn forget(session: &Session) {
    session.forget(IMPERSONATOR_KEY);
    session.forget(STARTED_KEY);
}
