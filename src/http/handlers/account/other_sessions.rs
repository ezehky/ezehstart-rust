use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::prelude::*;

use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct SignOutOthers {
    #[validate(required, current_password)]
    password: Password,
}

/// Re-hashing the same password changes the session fingerprint, which every other device fails...
pub async fn destroy(auth: Auth<User>, Valid(form): Valid<SignOutOthers>) -> laravel::Result<Redirect> {
    auth.update_password(&form.password).await?;

    Ok(Redirect::back().with("status", "You're signed out on your other devices."))
}
