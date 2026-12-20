use laravel::prelude::*;
use serde_json::Value;

use crate::actions::passkeys;
use crate::models::User;

/// The options the browser needs to create a key for the signed-in account.
pub async fn store(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Json<Value>> {
    laravel::abort_unless(passkeys::is_available().await?, 404)?;

    Ok(Json(passkeys::registration_options(&user, &session).await?))
}
