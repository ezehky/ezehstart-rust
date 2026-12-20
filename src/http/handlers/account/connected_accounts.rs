use laravel::prelude::*;

use crate::actions::social_accounts;
use crate::models::{SocialProvider, User};

/// Refused while it is an account's only way in, so nobody locks themselves out.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    Params(provider): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let provider = SocialProvider::from_slug(&provider).or_abort(404)?;
    if let Some(refusal) = social_accounts::unlink_refusal(&user).await? {
        return Ok(Redirect::back().with("status", refusal));
    }

    laravel::abort_unless(social_accounts::unlink(&user, provider, &request).await?, 404)?;

    Ok(Redirect::back().with("status", format!("{} has been disconnected.", provider.label())))
}
