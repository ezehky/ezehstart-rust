//! Accounts anonymized at the end of their deletion window. Every other listing leaves them
//! out, so this is the only place to see one or finish removing it.

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::account_deletion;
use crate::models::User;

pub async fn index() -> laravel::Result<Page> {
    let accounts = User::query()
        .filter(User::deleted_at.is_not_null())
        .latest(User::deleted_at)
        .order_by(User::id.desc())
        .paginate(20)
        .await?;

    Ok(inertia::render("admin/deleted-accounts/Index", props! { accounts }))
}

/// Restore the record so the history pointing at it resolves again.
pub async fn update(
    Authenticated(admin): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    ensure_deleted(&user)?;

    account_deletion::restore(&admin, user, &request).await?;

    Ok(Redirect::back().with("status", "Account record restored."))
}

/// Purge for good, history and all.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    ensure_deleted(&user)?;

    account_deletion::purge(&admin, user, &request).await?;

    Ok(Redirect::back().with("status", "Account purged."))
}

/// A live account has its own deletion flow, with a window its holder controls; going around
/// that from here would be the one delete nobody consented to...
fn ensure_deleted(user: &User) -> laravel::Result<()> {
    laravel::abort_unless(user.deleted_at.is_some(), 404)
}
