use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions::{captcha, impersonation, social_accounts, two_factor};
use crate::http::handlers::auth::two_factor_challenge;
use crate::http::handlers::dashboard;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
    #[serde(default)]
    captcha: Option<String>,
}

#[laravel::auth::page(login)]
pub async fn create(request: Request) -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;

    Ok(inertia::render(
        "auth/Login",
        props! {
            canRegister => config.security.registration,
            passkeys => config.security.passkeys,
            captchaRequired => captcha::login_challenged(&request).await?,
            socialProviders => social_accounts::buttons(&config),
            codeSignIn => config.security.email_code_sign_in,
        },
    ))
}

pub async fn store(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<Login>().await?;
    let security = SiteConfig::load().await?.security;

    // Keyed on the address and the client together, so nobody can lock out an address they merely know...
    let key = format!("login:{}|{}", form.email, request.ip());
    let limit = Limit::per(
        security.login_max_attempts.max(1),
        i64::from(security.login_decay_seconds.max(1)).seconds(),
    );

    if let Err(error) = rate_limit::attempt(&key, limit).await? {
        let seconds = error.retry_after().as_secs().max(1);

        invalid!(email => format!("Too many sign-in attempts. Please try again in {seconds} seconds."));
    }

    // Asked for only once this address has failed twice; a first try just signs in...
    if captcha::login_challenged(&request).await? {
        captcha::check(form.captcha.as_deref(), &request).await?;
    }

    let Some(user) = auth.validate(&form.email, &form.password).await? else {
        captcha::record_login_failure(&request).await?;

        if User::query()
            .filter(User::email.eq(&form.email) & User::password.is_null() & User::is_live())
            .exists()
            .await?
        {
            invalid!(email => "This account has no password yet. Sign in with an email code, or reset your password to set one.");
        }
        invalid!(email => "These credentials do not match our records.");
    };
    captcha::clear_login_failures(&request).await?;

    if let Some(message) = user.status.blocked_message() {
        invalid!(email => message);
    }

    // The first factor passed, but nothing is signed in until the second does...
    if let Some(second_factor) = two_factor::enabled_for(&user).await?
        && !two_factor::remembers_device(&second_factor, &request).await
    {
        rate_limit::clear(&key).await?;
        two_factor_challenge::begin(&session, &user, form.remember);

        return Ok(redirect!(two_factor_challenge::create));
    }

    auth.login(&user).remember(form.remember).await?;
    rate_limit::clear(&key).await?;

    ActivityLog::entry(ActivityAction::Login, "Signed in.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

pub async fn destroy(
    auth: Auth<User>,
    inertia: Inertia,
    session: Session,
    request: Request,
) -> laravel::Result<Redirect> {
    // Signing out of a borrowed session mustn't rotate the member's remember token as well...
    if impersonation::is_impersonating(&session) {
        impersonation::forget(&session);
        auth.logout_current_device().await?;
        inertia.clear_history();

        return Ok(Redirect::to("/login"));
    }

    if let Some(user) = auth.user().await? {
        ActivityLog::entry(ActivityAction::Logout, "Signed out.")
            .by(&user)
            .from(&request)
            .save()
            .await?;
    }

    auth.logout().await?;
    inertia.clear_history();

    Ok(Redirect::to("/login"))
}
