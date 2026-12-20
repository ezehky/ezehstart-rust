use laravel::auth::Auth;
use laravel::auth::events::Registered;
use laravel::prelude::*;

use crate::actions::social_accounts::{self, Resolution};
use crate::actions::{impersonation, two_factor};
use crate::http::handlers::auth::{email_verification, registration, social_redirects, two_factor_challenge};
use crate::http::handlers::dashboard;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

const SECURITY_PAGE: &str = "/app/security";

/// The provider sending the browser back. Signed in, the identity is connected to the account;
/// signed out, it signs in, or creates a member while registration is open.
pub async fn show(
    Params(provider): Params<String>,
    auth: Auth<User>,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    let provider = social_redirects::enabled(&provider).await?;
    let signed_in = auth.user().await?;
    let identity = social_accounts::identity(provider).await;

    if let Some(user) = signed_in {
        laravel::abort_if(impersonation::is_impersonating(&session), 404)?;

        // No screen offers an administrator a Connect button, which stops nobody typing the URL...
        if user.is_admin() {
            return Ok(Redirect::to(user.user_type.dashboard_path()).with("status", social_accounts::ADMIN_REFUSAL));
        }
        let Some(identity) = identity else {
            return Ok(Redirect::to(SECURITY_PAGE).with("status", social_accounts::failed()));
        };

        let message = match social_accounts::link(&user, provider, &identity, &request).await? {
            Ok(()) => format!("{} is now connected to your account.", provider.label()),
            Err(refusal) => refusal,
        };

        return Ok(Redirect::to(SECURITY_PAGE).with("status", message));
    }

    let Some(identity) = identity else {
        return Ok(refused(social_accounts::failed()));
    };

    let user = match social_accounts::resolve(provider, &identity, &request).await? {
        Resolution::Refused(message) => return Ok(refused(message)),
        Resolution::SignIn(user) => *user,
        Resolution::Register => {
            let config = SiteConfig::load().await?;
            if !config.security.registration {
                return Ok(refused(format!(
                    "There's no account here for that {} account, and new accounts aren't being accepted.",
                    provider.label()
                )));
            }

            let user = social_accounts::register(provider, &identity, &request).await?;
            laravel::event::dispatch(Registered { user: user.clone() }).await?;
            let code = registration::send_welcome(&user, &config).await?;
            auth.login(&user).remember(true).await?;

            return Ok(match code {
                Some(_) => redirect!(email_verification::show),
                None => redirect!(dashboard::show),
            });
        }
    };

    if let Some(message) = user.status.blocked_message() {
        return Ok(refused(message.into()));
    }

    // A provider is a first factor like a password, so an account with a second factor still owes it...
    if let Some(second_factor) = two_factor::enabled_for(&user).await?
        && !two_factor::remembers_device(&second_factor, &request).await
    {
        two_factor_challenge::begin(&session, &user, true);

        return Ok(redirect!(two_factor_challenge::create));
    }

    auth.login(&user).remember(true).await?;

    ActivityLog::entry(ActivityAction::Login, format!("Signed in with {}.", provider.label()))
        .by(&user)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

fn refused(message: String) -> Redirect {
    Redirect::to("/login").with("status", message)
}
