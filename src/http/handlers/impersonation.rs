use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::impersonation;
use crate::models::User;

/// Hand the session back. Outside the admin group: while impersonating, the signed-in account
/// *is* the member, so an admin guard would refuse the one route that ends it.
pub async fn destroy(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    laravel::abort_unless(impersonation::is_impersonating(&session), 404)?;

    Ok(match impersonation::stop(&auth, &session, &request).await? {
        Some(admin) => {
            Redirect::to(admin.user_type.dashboard_path()).with("status", "You are back on your own account.")
        }
        None => Redirect::to("/login").with("status", "That session has ended. Please sign in again."),
    })
}
