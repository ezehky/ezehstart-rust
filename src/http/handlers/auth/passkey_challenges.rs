use laravel::prelude::*;
use serde_json::Value;

use crate::actions::passkeys;

/// The challenge the browser asks the device to sign. 404 with the switch off, so the button
/// isn't the only thing that goes away.
pub async fn store(session: Session) -> laravel::Result<Json<Value>> {
    laravel::abort_unless(passkeys::is_available().await?, 404)?;

    Ok(Json(passkeys::authentication_options(&session).await?))
}
