use laravel::prelude::*;

use crate::actions::reauthentication::{self, Purpose};
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct RequestCode {
    purpose: Purpose,
}

/// A code in place of the password, for an account that has none. One with a password types it.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    laravel::abort_if(user.has_password(), 404)?;
    let form = request.validate::<RequestCode>().await?;

    reauthentication::send_code(&user, form.purpose).await?;

    Ok(Redirect::back().with("status", "We've emailed you a confirmation code."))
}
