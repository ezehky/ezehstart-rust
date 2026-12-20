//! The captcha on the guest forms, backed by Cloudflare Turnstile. A check on each form that
//! is abused, rather than a challenge in front of the whole site: that would sit in front of
//! webhooks and the social callback too.
//!
//! The widget proves nothing on its own; the token is exchanged with Cloudflare here, with
//! the secret. A captcha that can't reach Cloudflare refuses: one that failed open would be
//! no captcha at all.

use laravel::http::client;
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;
use serde::Deserialize;

use crate::config::services::Turnstile;
use crate::models::SiteConfig;

const VERIFY_URL: &str = "https://challenges.cloudflare.com/turnstile/v0/siteverify";

/// Failed sign-ins from one address before the sign-in form asks for the captcha too: the
/// right password on the first try shouldn't have to argue with a widget.
const LOGIN_FAILURES: u32 = 2;

#[derive(Deserialize)]
struct Verdict {
    #[serde(default)]
    success: bool,
}

/// The switch and a configured key pair together: a switch on against empty keys would render
/// a widget that never issues a token, and every guest form would stop submitting.
pub async fn is_available() -> laravel::Result<bool> {
    Ok(site_key(&SiteConfig::load().await?).is_some())
}

pub fn is_configured() -> bool {
    let config = laravel::config();
    let keys = config.section::<Turnstile>();

    filled(&keys.site_key) && filled(&keys.secret)
}

/// The public half, for the widget; `None` while the captcha is off.
pub fn site_key(config: &SiteConfig) -> Option<String> {
    match config.security.captcha && is_configured() {
        true => laravel::config().section::<Turnstile>().site_key.clone(),
        false => None,
    }
}

/// Refuse the form unless the token is one Cloudflare issued to this site. Does nothing while
/// the captcha is off.
pub async fn check(token: Option<&str>, request: &Request) -> laravel::Result<()> {
    if is_available().await? && !verify(token, request).await {
        invalid!(captcha => "Please complete the check to show you're not a robot.");
    }

    Ok(())
}

/// Whether the sign-in form asks for the captcha: counted by address, so it can be decided
/// before an email has been typed.
pub async fn login_challenged(request: &Request) -> laravel::Result<bool> {
    Ok(is_available().await? && rate_limit::check(&login_key(request), login_limit()).await?.is_err())
}

pub async fn record_login_failure(request: &Request) -> laravel::Result<()> {
    rate_limit::hit(&login_key(request), login_limit()).await?;

    Ok(())
}

pub async fn clear_login_failures(request: &Request) -> laravel::Result<()> {
    rate_limit::clear(&login_key(request)).await?;

    Ok(())
}

async fn verify(token: Option<&str>, request: &Request) -> bool {
    let Some(token) = token.map(str::trim).filter(|token| !token.is_empty()) else {
        return false;
    };
    let Some(secret) = laravel::config().section::<Turnstile>().secret.clone() else {
        return false;
    };
    let ip = request.ip().to_string();

    let response = client::post(VERIFY_URL)
        .timeout(10.seconds())
        .form([
            ("secret", secret.as_str()),
            ("response", token),
            ("remoteip", ip.as_str()),
        ])
        .await;

    match response.and_then(|response| response.json::<Verdict>()) {
        Ok(verdict) => verdict.success,
        Err(error) => {
            tracing::warn!(%error, "Turnstile verification could not be completed");
            false
        }
    }
}

fn login_key(request: &Request) -> String {
    format!("captcha:{}", request.ip())
}

fn login_limit() -> Limit {
    Limit::per(LOGIN_FAILURES, 15.minutes())
}

fn filled(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|value| !value.trim().is_empty())
}
