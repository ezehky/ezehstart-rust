//! TOTP two-factor sign-in: enrolment, codes, single-use recovery codes, remembered devices.

use laravel::cookie::Cookie;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::{hash, str};
use qrcode::QrCode;
use qrcode::render::svg;
use totp_rs::{Builder, Secret, Totp};

use crate::actions::notifications;
use crate::models::{ActivityAction, ActivityLog, SiteConfig, User, UserTwoFactor};

const RECOVERY_CODE_COUNT: usize = 8;
const REMEMBER_DAYS: i64 = 30;

pub const REMEMBER_COOKIE: &str = "two_factor_remember";

/// The account's confirmed second factor, when the site offers two-factor at all.
pub async fn enabled_for(user: &User) -> laravel::Result<Option<UserTwoFactor>> {
    if !SiteConfig::load().await?.security.two_factor {
        return Ok(None);
    }

    Ok(user.two_factor().first().await?.filter(UserTwoFactor::is_confirmed))
}

/// Start (or restart) enrolment with a fresh secret. Keeping the old one would let an
/// authenticator scanned earlier carry on working after somebody deliberately started again.
pub async fn begin(user: &User) -> laravel::Result<UserTwoFactor> {
    let secret = Secret::generate().to_base32();

    match user.two_factor().first().await? {
        Some(mut two_factor) => {
            update!(two_factor {
                secret: secret,
                recovery_codes: None::<Vec<String>>,
                confirmed_at: None::<Timestamp>,
                last_used_step: None::<u64>,
            })
            .await?;

            Ok(two_factor)
        }
        None => {
            create!(UserTwoFactor {
                user_id: user.id,
                secret: secret
            })
            .await
        }
    }
}

/// The enrolment QR code, rendered here rather than by a third party that would see the secret.
pub fn qr_svg(user: &User, two_factor: &UserTwoFactor, issuer: &str) -> laravel::Result<String> {
    let uri = totp(two_factor, Some((issuer, &user.email)))?
        .to_url()
        .map_err(failure)?;

    let svg = QrCode::new(uri.as_bytes())
        .map_err(failure)?
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .build();

    Ok(svg)
}

/// The first code that verifies switches two-factor on and hands out the recovery codes.
pub async fn confirm(user: &User, code: &str, request: &Request) -> laravel::Result<Option<Vec<String>>> {
    let Some(mut two_factor) = user.two_factor().first().await? else {
        return Ok(None);
    };

    if two_factor.is_confirmed() || !verify(&mut two_factor, code).await? {
        return Ok(None);
    }

    let codes = recovery_codes();

    update!(two_factor {
        recovery_codes: codes.clone(),
        recovery_generated_count: 1_u32,
        confirmed_at: laravel::now(),
    })
    .await?;

    log(
        ActivityAction::TwoFactorEnable,
        "Turned on two-factor authentication.",
        user,
        request,
    )
    .await?;
    notifications::security_alert(user, "Two-factor authentication was turned on.").await;

    Ok(Some(codes))
}

pub async fn disable(user: &User, request: &Request) -> laravel::Result<()> {
    user.two_factor().delete().await?;
    notifications::security_alert(user, "Two-factor authentication was turned off.").await;

    log(
        ActivityAction::TwoFactorDisable,
        "Turned off two-factor authentication.",
        user,
        request,
    )
    .await
}

/// Check a six-digit code, accepting each time step once: a code seen over somebody's shoulder
/// is spent by the time they type it...
pub async fn verify(two_factor: &mut UserTwoFactor, code: &str) -> laravel::Result<bool> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();

    if code.len() != 6 {
        return Ok(false);
    }

    let now = u64::try_from(laravel::now().timestamp().as_second()).unwrap_or_default();

    let Some(step) = totp(two_factor, None)?.check(&code, now) else {
        return Ok(false);
    };

    if two_factor.last_used_step.is_some_and(|last| step <= last) {
        return Ok(false);
    }

    update!(two_factor {
        last_used_step: step,
        last_used_at: laravel::now(),
    })
    .await?;

    Ok(true)
}

/// Spend a recovery code. Every stored code is compared, so the time taken doesn't depend on
/// how close the guess was.
pub async fn use_recovery_code(
    user: &User,
    two_factor: &mut UserTwoFactor,
    code: &str,
    request: &Request,
) -> laravel::Result<bool> {
    let codes: Vec<String> = two_factor.recovery_codes.as_deref().cloned().unwrap_or_default();
    let candidate = normalise(code);

    let matched = codes
        .iter()
        .fold(None, |found, stored| match same(&normalise(stored), &candidate) {
            true => Some(stored.clone()),
            false => found,
        });

    let Some(matched) = matched else {
        return Ok(false);
    };

    let remaining: Vec<String> = codes.into_iter().filter(|stored| *stored != matched).collect();

    update!(two_factor {
        recovery_codes: remaining,
        last_used_at: laravel::now(),
    })
    .await?;

    log(
        ActivityAction::TwoFactorRecoveryUsed,
        "Signed in with a recovery code.",
        user,
        request,
    )
    .await?;

    Ok(true)
}

/// A new set, which invalidates the old one. People do lose them; the count lets support see how often.
pub async fn regenerate_recovery_codes(user: &User, request: &Request) -> laravel::Result<Option<Vec<String>>> {
    let Some(mut two_factor) = user.two_factor().first().await?.filter(UserTwoFactor::is_confirmed) else {
        return Ok(None);
    };

    let codes = recovery_codes();

    update!(two_factor {
        recovery_codes: codes.clone(),
        recovery_generated_count += 1,
    })
    .await?;

    log(
        ActivityAction::TwoFactorRecoveryRegenerate,
        "Generated new two-factor recovery codes.",
        user,
        request,
    )
    .await?;

    Ok(Some(codes))
}

/// Remember this browser for a while. The cookie carries the token; the row keeps only its hash.
pub async fn remember_device(two_factor: &mut UserTwoFactor) -> laravel::Result<Cookie> {
    let token = str::random(60);

    update!(two_factor {
        remember_token: hash::make(&token).await?.into_string(),
        remember_expires_at: laravel::now().plus(REMEMBER_DAYS.days()),
    })
    .await?;

    Ok(Cookie::new(REMEMBER_COOKIE, token).max_age(REMEMBER_DAYS.days()))
}

pub async fn remembers_device(two_factor: &UserTwoFactor, request: &Request) -> bool {
    let (Some(token), Some(stored), Some(expires_at)) = (
        request.cookie(REMEMBER_COOKIE),
        &two_factor.remember_token,
        two_factor.remember_expires_at,
    ) else {
        return false;
    };

    !expires_at.is_past() && hash::check(&token, stored).await
}

fn totp(two_factor: &UserTwoFactor, label: Option<(&str, &str)>) -> laravel::Result<Totp> {
    let secret = two_factor
        .secret
        .as_deref()
        .ok_or_else(|| laravel::Error::msg("two-factor secret missing"))?;
    let secret = Secret::try_from_base32(secret).map_err(failure)?;

    let mut builder = Builder::new().with_secret(secret);

    if let Some((issuer, account)) = label {
        builder = builder
            .with_issuer(Some(issuer.replace(':', "")))
            .with_account_name(account.replace(':', ""));
    }

    builder.build().map_err(failure)
}

fn recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODE_COUNT)
        .map(|_| format!("{}-{}", str::random(5), str::random(5)).to_uppercase())
        .collect()
}

fn normalise(code: &str) -> String {
    code.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_uppercase()
}

fn same(left: &str, right: &str) -> bool {
    left.len() == right.len()
        && left
            .bytes()
            .zip(right.bytes())
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

async fn log(action: ActivityAction, description: &str, user: &User, request: &Request) -> laravel::Result<()> {
    ActivityLog::entry(action, description)
        .by(user)
        .from(request)
        .save()
        .await
        .map(drop)
}

fn failure(error: impl std::fmt::Display) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}
