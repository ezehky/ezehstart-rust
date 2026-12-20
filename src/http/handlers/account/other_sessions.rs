use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct SignOutOthers {
    #[validate(required, current_password)]
    password: Password,
}

/// Re-hashing the same password changes the session fingerprint, which every other device fails...
pub async fn destroy(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    // Other devices are told apart by the password's hash, so there must be one to rotate...
    if !user.has_password() {
        invalid!(password => "Set a password first, then sign out your other devices.");
    }
    let form = request.validate::<SignOutOthers>().await?;
    auth.update_password(&form.password).await?;

    Ok(Redirect::back().with("status", "You're signed out on your other devices."))
}
