use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::code_sign_in::{self, Pending};
use crate::actions::{captcha, policies};
use crate::models::SiteConfig;

#[laravel::input]
#[validate(anyone)]
pub struct StartWithEmail {
    #[transform(lowercase)]
    #[validate(required, email, max_length(255))]
    email: String,
    #[serde(default)]
    captcha: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct AccountDetails {
    #[validate(required, max_length(255))]
    name: String,
    #[serde(default)]
    #[validate(accepted.message("Please accept our policies to create an account."))]
    agreed_to_terms: bool,
}

pub async fn create(session: Session) -> laravel::Result<Page> {
    ensure_available().await?;
    let pending = code_sign_in::pending(&session);

    let policies: Vec<_> = match pending.as_ref().is_some_and(|pending| pending.step() == "details") {
        true => policies::requiring_consent()
            .await?
            .into_iter()
            .map(|policy| json!({ "title": policy.title, "href": policy.url() }))
            .collect(),
        false => Vec::new(),
    };

    Ok(inertia::render(
        "auth/CodeSignIn",
        props! {
            step => pending.as_ref().map_or("email", Pending::step),
            email => pending.as_ref().map(|pending| pending.email.clone()),
            newAccount => pending.as_ref().is_some_and(|pending| pending.new_account),
            policies,
        },
    ))
}

/// The first step. A known address is sent its code straight away; an unknown one is asked for
/// its details first. The captcha sits here, because this is the step that mails a stranger.
pub async fn store(session: Session, request: Request) -> laravel::Result<Redirect> {
    ensure_available().await?;
    let form = request.validate::<StartWithEmail>().await?;
    captcha::check(form.captcha.as_deref(), &request).await?;
    code_sign_in::forget(&session).await?;

    let mut pending = match code_sign_in::account_for(&form.email).await? {
        Some(user) => {
            if let Some(message) = user.status.blocked_message() {
                invalid!(email => message);
            }

            Pending {
                email: form.email,
                name: None,
                new_account: false,
                code_sent: false,
            }
        }
        None => {
            if !SiteConfig::load().await?.security.registration {
                invalid!(email => "No account uses this address, and new accounts aren't being accepted.");
            }

            Pending {
                email: form.email,
                name: None,
                new_account: true,
                code_sent: false,
            }
        }
    };

    if !pending.new_account {
        code_sign_in::send(&pending, "email").await?;
        pending.code_sent = true;
    }
    code_sign_in::remember(&session, &pending);

    Ok(redirect!(create))
}

/// A new account's details, then its code.
pub async fn update(session: Session, request: Request) -> laravel::Result<Redirect> {
    ensure_available().await?;
    let Some(mut pending) = code_sign_in::pending(&session).filter(|pending| pending.step() == "details") else {
        return Ok(redirect!(create));
    };
    let form = request.validate::<AccountDetails>().await?;

    pending.name = Some(form.name);
    code_sign_in::send(&pending, "name").await?;
    pending.code_sent = true;
    code_sign_in::remember(&session, &pending);

    Ok(redirect!(create))
}

/// Start over with another address.
pub async fn destroy(session: Session) -> laravel::Result<Redirect> {
    code_sign_in::forget(&session).await?;

    Ok(redirect!(create))
}

/// Switching it off closes the routes, not just the link to them...
pub async fn ensure_available() -> laravel::Result<()> {
    laravel::abort_unless(code_sign_in::is_available().await?, 404)
}
