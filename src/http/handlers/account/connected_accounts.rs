use laravel::prelude::*;

use crate::actions::social_accounts;
use crate::models::{SocialProvider, User};

/// Disconnecting never strands an account: the address it signs in with can always take a
/// password reset.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(provider): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let provider = SocialProvider::from_slug(&provider).or_abort(404)?;

    laravel::abort_unless(social_accounts::unlink(&user, provider, &request).await?, 404)?;

    Ok(Redirect::back().with("status", format!("{} has been disconnected.", provider.label())))
}
