use laravel::auth::Auth;
use laravel::auth::events::Registered;
use laravel::db;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::mail;
use laravel::model::create;
use laravel::prelude::*;

use serde_json::json;

use crate::actions::{OneTimeCode, captcha, email_templates, policies, social_accounts};
use crate::http::handlers::{auth::email_verification, dashboard};
use crate::mail::Welcome;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, SystemEmail, User};

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password, confirmed)]
    password: Password,
    #[serde(default)]
    #[validate(accepted.message("Please accept our policies to create an account."))]
    agreed_to_terms: bool,
    #[serde(default)]
    captcha: Option<String>,
}

pub async fn create() -> laravel::Result<Page> {
    let config = ensure_open().await?;

    let policies: Vec<_> = policies::requiring_consent()
        .await?
        .into_iter()
        .map(|policy| json!({ "title": policy.title, "href": policy.url() }))
        .collect();

    Ok(inertia::render(
        "auth/Register",
        props! {
            policies,
            socialProviders => social_accounts::buttons(&config),
            codeSignIn => config.security.email_code_sign_in,
            passkeys => config.security.passkeys,
        },
    ))
}

pub async fn store(auth: Auth<User>, request: Request) -> laravel::Result<Redirect> {
    let config = ensure_open().await?;
    let form = request.validate::<Register>().await?;
    captcha::check(form.captcha.as_deref(), &request).await?;

    // Read before the transaction, against the same rows the checkbox was rendered from...
    let consented = policies::requiring_consent().await?;

    let user = db::transaction(async |_| {
        let user = create!(User {
            name: &form.name,
            email: &form.email,
            password: &form.password,
        })
        .await?;

        policies::accept(&user, &consented, &request).await?;

        Ok(user)
    })
    .await?;

    laravel::event::dispatch(Registered { user: user.clone() }).await?;
    auth.login(&user).await?;

    ActivityLog::entry(ActivityAction::Register, "Created an account.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    let code = send_welcome(&user, &config).await?;

    Ok(match code {
        Some(_) => redirect!(email_verification::show),
        None => redirect!(dashboard::show),
    })
}

/// The welcome email, carrying a verification code while verification is on and the address
/// hasn't been verified already. Returns the code, so the caller knows where to send them next.
pub async fn send_welcome(user: &User, config: &SiteConfig) -> laravel::Result<Option<String>> {
    let verification = OneTimeCode::email_verification(user);
    let code = match config.email.verification && !user.has_verified_email() {
        true => Some(verification.issue().await?),
        false => None,
    };

    let redesigned = email_templates::system_mail(
        SystemEmail::Welcome,
        user,
        &[
            ("welcome.code", code.clone().unwrap_or_default()),
            ("welcome.expires_minutes", verification.lifetime_minutes().to_string()),
            ("welcome.dashboard_url", route!(dashboard::show)?.to_string()),
        ],
    )
    .await?;
    match redesigned {
        Some(redesigned) => mail::to(user).send(redesigned).await?,
        None => {
            mail::to(user)
                .send(Welcome {
                    app_name: config.general.name.clone(),
                    name: user.name.clone(),
                    code: code.clone(),
                    minutes: verification.lifetime_minutes(),
                })
                .await?
        }
    };

    Ok(code)
}

/// Closing registration closes the route, not just the link to it...
async fn ensure_open() -> laravel::Result<SiteConfig> {
    let config = SiteConfig::load().await?;

    laravel::abort_unless(config.security.registration, 404)?;

    Ok(config)
}
