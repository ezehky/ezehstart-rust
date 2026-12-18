use laravel::auth::Auth;
use laravel::http::{Next, middleware};
use laravel::model::update;
use laravel::prelude::*;

use crate::actions::impersonation;
use crate::models::{GateAccess, SiteConfig, User, UserType};

/// The guard in front of a workspace: a signed-in account of this type, in a status that may
/// use it, with a verified address where the site demands one.
#[middleware]
pub async fn workspace(
    auth: Auth<User>,
    session: Session,
    request: Request,
    next: Next,
    workspace: UserType,
) -> laravel::Result<Response> {
    if impersonation::has_expired(&session) {
        let redirect = match impersonation::stop(&auth, &session, &request).await? {
            Some(admin) => Redirect::to(admin.user_type.dashboard_path()),
            None => Redirect::to("/login"),
        };

        return Ok(redirect
            .with("status", "Your hour viewing the site as somebody else is up.")
            .into_response());
    }

    let Some(mut user) = auth.user().await? else {
        return Ok(Redirect::to("/login").into_response());
    };

    if let Some(message) = user.status.blocked_message() {
        auth.logout().await?;

        return Ok(Redirect::to("/login").with("status", message).into_response());
    }

    laravel::abort_unless(user.user_type == workspace, 404)?;

    if workspace == UserType::User && !user.has_verified_email() {
        let email = SiteConfig::load().await?.email;

        if email.verification && email.verification_strict {
            return Ok(Redirect::to("/email/verify")
                .with("status", "Please verify your email address to continue.")
                .into_response());
        }
    }

    // Only once a minute, so a busy session isn't a write on every request, and never while
    // an administrator is looking, which isn't the member coming back...
    let stale = user
        .last_seen_at
        .is_none_or(|seen| seen.as_second() < laravel::now().timestamp().as_second() - 60);
    let stale = stale && !impersonation::is_impersonating(&session);

    if stale {
        update!(user {
            last_seen_at: laravel::now()
        })
        .quietly()
        .await?;
    }

    // A header rather than a Disallow line: robots.txt is public, and would name the workspace...
    Ok(next.run(request).await.with_header("x-robots-tag", "noindex, nofollow"))
}

/// Refuse an admin screen to an account whose gates don't reach the level it needs.
#[middleware]
pub async fn gate(
    auth: Auth<User>,
    request: Request,
    next: Next,
    key: &'static str,
    access: GateAccess,
) -> laravel::Result<Response> {
    let allowed = match auth.user().await? {
        Some(user) => user.can_access(key, access).await?,
        None => false,
    };

    laravel::abort_unless(allowed, 403)?;

    Ok(next.run(request).await)
}

/// Close a screen that alters the account while an administrator is viewing it as the member.
/// Impersonation is for looking...
#[middleware]
pub async fn not_impersonating(session: Session, request: Request, next: Next) -> laravel::Result<Response> {
    laravel::abort_if(impersonation::is_impersonating(&session), 404)?;

    Ok(next.run(request).await)
}
