use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use serde_json::json;

use crate::actions::reauthentication::{self, Purpose};
use crate::actions::{notifications, passwords, social_accounts, two_factor};
use crate::models::{ActivityAction, ActivityLog, Passkey, SiteConfig, User, UserTwoFactor};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    current_password: Option<Password>,
    #[validate(digits(6))]
    email_code: Option<String>,
    #[validate(required, password, confirmed)]
    password: Password,
}

/// The password form and, where the site offers it, the two-factor section. A pending
/// enrolment carries its QR code and secret; recovery codes appear only in the flash that
/// follows confirming or regenerating them.
pub async fn edit(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;
    let current = user.two_factor().first().await?;

    let pending = match &current {
        Some(enrolment) if !enrolment.is_confirmed() => Some(json!({
            "qr": two_factor::qr_svg(&user, enrolment, &config.general.name)?,
            "secret": enrolment.secret.as_deref(),
        })),
        _ => None,
    };

    let two_factor = json!({
        "available": config.security.two_factor,
        "enabled": current.as_ref().is_some_and(UserTwoFactor::is_confirmed),
        "pending": pending,
        "recoveryCodesLeft": current.as_ref().map_or(0, UserTwoFactor::recovery_codes_left),
        "recoveryCodes": session.get::<Vec<String>>("recoveryCodes"),
    });

    let passkeys = json!({
        "available": config.security.passkeys,
        "keys": user.passkeys().latest(Passkey::created_at).get().await?,
    });

    // Members only: an administrator never signs in through a provider...
    let connected_accounts = match user.is_admin() {
        true => serde_json::Value::Null,
        false => social_accounts::connections(&user, &config).await?,
    };

    Ok(inertia::render(
        "account/Security",
        props! {
            hasPassword => user.has_password(),
            twoFactor => two_factor,
            passkeys,
            connectedAccounts => connected_accounts,
        },
    ))
}

/// Changing the password also signs every other session out, including any an attacker holds.
/// An account without one sets it the same way, proving itself with an emailed code instead.
pub async fn update(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<UpdatePassword>().await?;
    reauthentication::confirm(
        &user,
        form.current_password.as_ref(),
        form.email_code.as_deref(),
        Purpose::SetPassword,
        "current_password",
    )
    .await?;

    passwords::ensure_unused(&user, &form.password).await?;
    passwords::remember_current(&user).await?;
    auth.update_password(&form.password).await?;

    let (entry, alert, status) = match user.has_password() {
        true => (
            "Changed their password.",
            "Your password was changed.",
            "Password updated. Your other sessions have been signed out.",
        ),
        false => (
            "Set a password.",
            "A password was set on your account.",
            "Password set. You can now sign in with it too.",
        ),
    };
    ActivityLog::entry(ActivityAction::PasswordUpdate, entry)
        .by(&user)
        .from(&request)
        .save()
        .await?;
    notifications::security_alert(&user, alert).await;

    Ok(Redirect::back().with("status", status))
}
