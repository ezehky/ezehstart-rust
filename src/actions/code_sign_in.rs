//! Signing in, or signing up, with a six-digit code mailed to the address: no password.
//!
//! Where the visitor has got to is kept in the session, so each step only takes what it adds.
//! An unknown address goes through the account details (name and consent) before any code is
//! sent, so consent is on record before the account exists. The code proves the mailbox, which
//! is one factor: an account with two-factor on still owes the second.

use laravel::mail;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::actions::OneTimeCode;
use crate::mail::SignInCode;
use crate::models::{SiteConfig, User};

const KEY: &str = "code_sign_in";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pending {
    pub email: String,
    /// Set once a new account's details are in.
    pub name: Option<String>,
    pub new_account: bool,
    pub code_sent: bool,
}

impl Pending {
    pub fn step(&self) -> &'static str {
        match (self.code_sent, self.new_account) {
            (true, _) => "code",
            (false, true) => "details",
            (false, false) => "email",
        }
    }
}

pub async fn is_available() -> laravel::Result<bool> {
    Ok(SiteConfig::load().await?.security.email_code_sign_in)
}

pub fn pending(session: &Session) -> Option<Pending> {
    session.get(KEY)
}

pub fn remember(session: &Session, pending: &Pending) {
    session.put(KEY, pending);
}

/// Drop the step and any outstanding code, so an abandoned one can't be used later.
pub async fn forget(session: &Session) -> laravel::Result<()> {
    if let Some(pending) = session.pull::<Pending>(KEY) {
        OneTimeCode::sign_in(&pending.email).forget().await?;
    }

    Ok(())
}

/// The live account behind an address. An anonymized one no longer has its address.
pub async fn account_for(email: &str) -> laravel::Result<Option<User>> {
    User::query()
        .filter(User::email.eq(email) & User::is_live())
        .first()
        .await
}

/// Mail a fresh code, refusing inside the resend window. `field` is where a refusal shows.
pub async fn send(pending: &Pending, field: &str) -> laravel::Result<()> {
    let code = OneTimeCode::sign_in(&pending.email);
    let wait = code.seconds_until_resend().await?;
    if wait > 0 {
        invalid!(field.to_owned() => format!("Please wait {wait} seconds before asking for another code."));
    }

    let name = match &pending.name {
        Some(name) => name.clone(),
        None => account_for(&pending.email)
            .await?
            .map_or_else(|| "there".to_owned(), |user| user.name),
    };

    mail::to(pending.email.as_str())
        .send(SignInCode {
            name,
            code: code.issue().await?,
            minutes: code.lifetime_minutes(),
            new_account: pending.new_account,
        })
        .await?;

    Ok(())
}

pub async fn verify(pending: &Pending, code: &str) -> laravel::Result<bool> {
    OneTimeCode::sign_in(&pending.email).verify(code).await
}
