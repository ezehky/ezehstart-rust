//! Asking the account holder to prove it's them before something that changes the account. An
//! account with a password types it; one without (made by an email code, a passkey or a
//! provider) is sent a code instead, scoped to the one change it was asked for.

use laravel::hash::{self, Password};
use laravel::mail;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};

use crate::actions::OneTimeCode;
use crate::mail::ConfirmationCode;
use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum Purpose {
    SetPassword,
    DisableTwoFactor,
    DeleteAccount,
}

impl Purpose {
    pub fn key(self) -> &'static str {
        match self {
            Purpose::SetPassword => "set-password",
            Purpose::DisableTwoFactor => "disable-two-factor",
            Purpose::DeleteAccount => "delete-account",
        }
    }

    fn phrase(self) -> &'static str {
        match self {
            Purpose::SetPassword => "set a password on your account",
            Purpose::DisableTwoFactor => "turn off two-factor authentication",
            Purpose::DeleteAccount => "delete your account",
        }
    }
}

/// Mail a code for an account without a password. Refused inside the resend window.
pub async fn send_code(user: &User, purpose: Purpose) -> laravel::Result<()> {
    let code = OneTimeCode::confirmation(user, purpose.key());
    let wait = code.seconds_until_resend().await?;
    if wait > 0 {
        invalid!(email_code => format!("Please wait {wait} seconds before asking for another code."));
    }

    mail::to(user)
        .send(ConfirmationCode {
            name: user.name.clone(),
            code: code.issue().await?,
            minutes: code.lifetime_minutes(),
            purpose: purpose.phrase().into(),
        })
        .await?;

    Ok(())
}

/// The password on an account that has one, the emailed code on one that doesn't. Fails as a
/// validation error on `password_field` or `email_code`.
pub async fn confirm(
    user: &User,
    password: Option<&Password>,
    code: Option<&str>,
    purpose: Purpose,
    password_field: &str,
) -> laravel::Result<()> {
    match &user.password {
        Some(current) => {
            let matches = match password {
                Some(password) => hash::check(password, current).await,
                None => false,
            };
            if !matches {
                invalid!(password_field.to_owned() => "The password is incorrect.");
            }
        }
        None => {
            let verified = match code.map(str::trim).filter(|code| !code.is_empty()) {
                Some(code) => OneTimeCode::confirmation(user, purpose.key()).verify(code).await?,
                None => false,
            };
            if !verified {
                invalid!(email_code => "That code is invalid or has expired.");
            }
        }
    }

    Ok(())
}
