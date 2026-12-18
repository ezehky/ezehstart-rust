use laravel::prelude::*;

use crate::actions::policies;
use crate::models::User;

/// Accept every policy in force that this member hasn't, after a new version is published.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let outstanding = policies::outstanding_for(&user).await?;

    policies::accept(&user, &outstanding, &request).await?;

    Ok(Redirect::back().with("status", "Thanks, you're all set."))
}
