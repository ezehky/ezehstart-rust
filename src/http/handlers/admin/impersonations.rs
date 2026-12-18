use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::impersonation;
use crate::models::User;

pub async fn store(
    auth: Auth<User>,
    session: Session,
    Authenticated(admin): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    if let Some(reason) = impersonation::blocked_reason(&session, &admin, &user) {
        return Ok(Redirect::back().with("status", reason));
    }

    impersonation::start(&auth, &session, &admin, &user, &request).await?;

    Ok(Redirect::to(user.user_type.dashboard_path()))
}
