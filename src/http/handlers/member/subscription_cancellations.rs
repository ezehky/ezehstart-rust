use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::subscriptions;
use crate::models::{Subscription, User};

/// Stop renewals. Always the member's own current subscription, never one named in the URL.
pub async fn store(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let mut subscription = current(&user).await?;

    match subscriptions::cancel(&mut subscription).await? {
        Ok(()) => Ok(Redirect::back().with(
            "status",
            "Your subscription will not renew. You keep access until the end of the period you paid for.",
        )),
        Err(reason) => invalid!(subscription => reason),
    }
}

/// Undo a cancellation while the paid time still runs.
pub async fn destroy(Authenticated(user): Authenticated<User>) -> laravel::Result<Redirect> {
    let mut subscription = current(&user).await?;

    match subscriptions::resume(&mut subscription).await? {
        Ok(()) => Ok(Redirect::back().with("status", "Your subscription will renew again.")),
        Err(reason) => invalid!(subscription => reason),
    }
}

async fn current(user: &User) -> laravel::Result<Subscription> {
    subscriptions::access_for(user.id).await?.or_abort(404)
}
