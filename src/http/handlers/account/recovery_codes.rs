use laravel::prelude::*;

use crate::actions::two_factor;
use crate::http::handlers::account::two_factor::ensure_available;
use crate::models::User;

/// A new set of recovery codes, flashed once. The old set stops working.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    ensure_available().await?;

    let codes = two_factor::regenerate_recovery_codes(&user, &request).await?;
    let Some(codes) = codes else {
        return Err(laravel::abort(404));
    };

    Ok(Redirect::back()
        .with(
            "status",
            "A new set of recovery codes has been generated. The old ones no longer work.",
        )
        .with("recoveryCodes", codes))
}
