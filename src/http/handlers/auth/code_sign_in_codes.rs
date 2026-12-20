use laravel::prelude::*;

use crate::actions::code_sign_in;
use crate::http::handlers::auth::code_sign_in::{self as page, ensure_available};

/// Another code for the address already in progress, once the resend window has passed.
pub async fn store(session: Session) -> laravel::Result<Redirect> {
    ensure_available().await?;
    let Some(pending) = code_sign_in::pending(&session).filter(|pending| pending.code_sent) else {
        return Ok(redirect!(page::create));
    };

    code_sign_in::send(&pending, "code").await?;

    Ok(redirect!(page::create).with("status", "A new code is on its way."))
}
