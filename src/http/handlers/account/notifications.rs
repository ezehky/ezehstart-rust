use laravel::prelude::*;

use crate::actions::notifications;
use crate::models::User;

/// Mark every entry in the bell read.
pub async fn update(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    notifications::mark_all_read(&user).await?;

    Ok(Redirect::back())
}

/// Empty the bell.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    notifications::clear(&user).await?;

    Ok(Redirect::back())
}
