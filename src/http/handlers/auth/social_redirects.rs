use laravel::auth::Auth;
use laravel::prelude::*;

use crate::actions::{impersonation, social_accounts};
use crate::models::{SiteConfig, SocialProvider, User};

/// Send the browser to the provider. Signed in, this is a member connecting it from the
/// security page; signed out, it is a sign-in or a sign-up.
pub async fn show(
    Params(provider): Params<String>,
    auth: Auth<User>,
    session: Session,
) -> laravel::Result<Redirect> {
    let provider = enabled(&provider).await?;

    if let Some(user) = auth.user().await? {
        laravel::abort_if(impersonation::is_impersonating(&session), 404)?;

        if user.is_admin() {
            return Ok(Redirect::to(user.user_type.dashboard_path()).with("status", social_accounts::ADMIN_REFUSAL));
        }
    }

    social_accounts::redirect(provider)
}

/// A 404 rather than a message: an unknown or switched-off provider is a typed URL, not a
/// state anybody reaches from a button.
pub async fn enabled(slug: &str) -> laravel::Result<SocialProvider> {
    let provider = SocialProvider::from_slug(slug).or_abort(404)?;

    laravel::abort_unless(social_accounts::is_enabled(&SiteConfig::load().await?, provider), 404)?;

    Ok(provider)
}
