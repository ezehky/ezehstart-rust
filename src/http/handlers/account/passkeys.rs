use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::passkeys;
use crate::models::{Passkey, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewPasskey {
    #[validate(required, max_length(100))]
    name: String,
    #[validate(required, max_length(16384))]
    credential: String,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(passkeys::is_available().await?, 404)?;

    let form = request.validate::<NewPasskey>().await?;

    let Some(passkey) = passkeys::register(&user, &session, &form.credential, &form.name, &request).await? else {
        invalid!(passkey => "That passkey couldn't be added. Please try again.");
    };

    Ok(Redirect::back().with("status", format!("Passkey \"{}\" added.", passkey.name)))
}

/// Removing a key stays open with the switch off, so nobody is left holding keys they can't
/// clear.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    passkey: Passkey,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(passkeys::delete(&user, passkey, &request).await?, 404)?;

    Ok(Redirect::back().with("status", "Passkey removed."))
}
