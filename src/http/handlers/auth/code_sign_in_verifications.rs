use laravel::auth::Auth;
use laravel::auth::events::Registered;
use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{code_sign_in, policies, two_factor};
use crate::http::handlers::auth::code_sign_in::{self as page, ensure_available};
use crate::http::handlers::auth::{registration, two_factor_challenge};
use crate::http::handlers::dashboard;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User};

#[laravel::input]
#[validate(anyone)]
pub struct EnterCode {
    #[validate(required, digits(6))]
    code: String,
}

/// The code proves the visitor controls the mailbox, which is all either signing in or
/// creating the account needs.
pub async fn store(auth: Auth<User>, session: Session, request: Request) -> laravel::Result<Redirect> {
    ensure_available().await?;
    let Some(pending) = code_sign_in::pending(&session).filter(|pending| pending.code_sent) else {
        return Ok(redirect!(page::create));
    };
    let form = request.validate::<EnterCode>().await?;

    if !code_sign_in::verify(&pending, &form.code).await? {
        invalid!(code => "That code is invalid or has expired.");
    }
    code_sign_in::forget(&session).await?;

    if pending.new_account {
        return register(&auth, &pending, &request).await;
    }

    // The account may have been suspended, or removed, while the code was in flight...
    let Some(mut user) = code_sign_in::account_for(&pending.email).await? else {
        return Ok(redirect!(page::create).with("status", "We couldn't find that account. Please start again."));
    };
    if let Some(message) = user.status.blocked_message() {
        invalid!(code => message);
    }
    if !user.has_verified_email() {
        update!(user {
            email_verified_at: Some(laravel::now())
        })
        .await?;
    }

    // An emailed code is one factor; without this it would be the way round two-factor...
    if let Some(second_factor) = two_factor::enabled_for(&user).await?
        && !two_factor::remembers_device(&second_factor, &request).await
    {
        two_factor_challenge::begin(&session, &user, true);

        return Ok(redirect!(two_factor_challenge::create));
    }

    auth.login(&user).remember(true).await?;

    ActivityLog::entry(ActivityAction::Login, "Signed in with an email code.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::intended(dashboard::show, ()))
}

/// The address is proven by the code, so the account starts verified and with no password.
async fn register(auth: &Auth<User>, pending: &code_sign_in::Pending, request: &Request) -> laravel::Result<Redirect> {
    let config = SiteConfig::load().await?;
    // Registration closed, or somebody took the address, while the code was in flight...
    if !config.security.registration || code_sign_in::account_for(&pending.email).await?.is_some() {
        return Ok(redirect!(page::create).with("status", "That account couldn't be created. Please start again."));
    }

    let name = pending.name.clone().unwrap_or_else(|| "New member".into());
    let consented = policies::requiring_consent().await?;
    let user = db::transaction(async |_| {
        let user = create!(User {
            name: &name,
            email: &pending.email,
            email_verified_at: Some(laravel::now()),
        })
        .await?;

        policies::accept(&user, &consented, request).await?;

        Ok(user)
    })
    .await?;

    laravel::event::dispatch(Registered { user: user.clone() }).await?;
    registration::send_welcome(&user, &config).await?;
    auth.login(&user).remember(true).await?;

    ActivityLog::entry(ActivityAction::Register, "Created an account with an email code.")
        .by(&user)
        .from(request)
        .save()
        .await?;

    Ok(redirect!(dashboard::show))
}
