use laravel::prelude::*;

use crate::actions::notifications;
use crate::models::{Notification, User};

/// Opening an entry reads it, then goes wherever it points.
pub async fn store(Authenticated(user): Authenticated<User>, notification: Notification) -> laravel::Result<Redirect> {
    let Some(notification) = notifications::mark_read(&user, notification).await? else {
        return Err(laravel::abort(404));
    };

    Ok(match notification.url {
        Some(url) => Redirect::to(url),
        None => Redirect::back(),
    })
}
