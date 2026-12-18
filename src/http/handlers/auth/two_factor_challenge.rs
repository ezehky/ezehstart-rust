use laravel::auth::Auth;
use laravel::inertia;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions::two_factor;
use crate::http::handlers::dashboard;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

const USER_KEY: &str = "two_factor.user_id";
const REMEMBER_KEY: &str = "two_factor.remember";

#[laravel::input]
#[validate(anyone)]
pub struct Challenge {
    #[validate(max_length(20))]
    code: Option<String>,
    #[validate(max_length(40))]
    recovery_code: Option<String>,
}

/// Park an account that passed its password but still owes its second factor.
pub fn begin(session: &Session, user: &User, remember: bool) {
    session.put(USER_KEY, user.id);
    session.put(REMEMBER_KEY, remember);
}

/// Without a parked account this page is a stale tab or somebody trying it on...
pub async fn create(session: Session) -> laravel::Result<Response> {
    if !session.has(USER_KEY) {
        return Ok(Redirect::to("/login").into_response());
    }

    Ok(inertia::render("auth/TwoFactorChallenge", ()).into_response())
}

pub async fn store(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<Challenge>().await?;

    // The account went away, or was suspended, between the two steps...
    let user = match session.get::<u64>(USER_KEY) {
        Some(id) => User::find(id).await?,
        None => None,
    };
    let second_factor = match &user {
        Some(user) if user.status.blocked_message().is_none() => two_factor::enabled_for(user).await?,
        _ => None,
    };
    let (Some(user), Some(mut second_factor)) = (user, second_factor) else {
        forget(&session);

        return Ok(Redirect::to("/login"));
    };

    // Throttled on the account: six digits with unlimited guesses isn't a second factor...
    let security = SiteConfig::load().await?.security;
    let key = format!("two-factor:{}", user.id);
    let limit = Limit::per(
        security.login_max_attempts.max(1),
        i64::from(security.login_decay_seconds.max(1)).seconds(),
    );

    let recovery = form
        .recovery_code
        .as_deref()
        .map(str::trim)
        .filter(|code| !code.is_empty());

    if let Err(error) = rate_limit::attempt(&key, limit).await? {
        let message = format!(
            "Too many attempts. Please try again in {} seconds.",
            error.retry_after().as_secs().max(1)
        );

        match recovery {
            Some(_) => invalid!(recovery_code => message),
            None => invalid!(code => message),
        }
    }

    let passed = match recovery {
        Some(code) => two_factor::use_recovery_code(&user, &mut second_factor, code, &request).await?,
        None => two_factor::verify(&mut second_factor, form.code.as_deref().unwrap_or_default()).await?,
    };

    if !passed {
        match recovery {
            Some(_) => invalid!(recovery_code => "That recovery code is not valid, or has already been used."),
            None => invalid!(code => "That code is not valid. Check your authenticator app and try again."),
        }
    }

    rate_limit::clear(&key).await?;

    let remember = session.get::<bool>(REMEMBER_KEY).unwrap_or(false);
    forget(&session);

    auth.login(&user).remember(remember).await?;

    ActivityLog::entry(ActivityAction::Login, "Signed in with two-factor authentication.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    let redirect = Redirect::intended(dashboard::show, ());

    // Skipping the prompt is tied to "keep me signed in": somebody who didn't ask to stay
    // signed in hasn't asked to skip the second factor either...
    Ok(match remember {
        true => redirect.with_cookie(two_factor::remember_device(&mut second_factor).await?),
        false => redirect,
    })
}

fn forget(session: &Session) {
    session.forget(USER_KEY);
    session.forget(REMEMBER_KEY);
}
