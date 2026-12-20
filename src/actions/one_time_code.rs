use laravel::prelude::*;
use laravel::{cache, hash, str};

use crate::models::User;

/// A six-digit code sent by email, with the two bounds every such code needs.
///
/// An expiry alone is not a bound: six digits is a million guesses wide, and at an unlimited
/// guess rate the whole space fits inside the window. So a code is destroyed after
/// `MAX_ATTEMPTS` wrong guesses, and another may not be issued for `RESEND_SECONDS`, which is
/// what stops the destruction being undone by simply asking again.
pub struct OneTimeCode {
    scope: String,
    lifetime_minutes: i64,
}

impl OneTimeCode {
    pub const MAX_ATTEMPTS: i64 = 5;
    pub const RESEND_SECONDS: i64 = 60;

    pub fn email_verification(user: &User) -> Self {
        Self {
            scope: format!("email-verification:{}", user.id),
            lifetime_minutes: 15,
        }
    }

    pub fn password_reset(email: &str) -> Self {
        Self {
            scope: format!("password-reset:{}", email.trim().to_lowercase()),
            lifetime_minutes: 15,
        }
    }

    /// Keyed by address, because a new account's code is issued before the account exists.
    pub fn sign_in(email: &str) -> Self {
        Self {
            scope: format!("sign-in:{}", email.trim().to_lowercase()),
            lifetime_minutes: 10,
        }
    }

    /// Stands in for the password on an account without one, separately for each purpose so a
    /// code asked for one change can't be spent on another.
    pub fn confirmation(user: &User, purpose: &str) -> Self {
        Self {
            scope: format!("confirmation:{purpose}:{}", user.id),
            lifetime_minutes: 10,
        }
    }

    pub fn lifetime_minutes(&self) -> i64 {
        self.lifetime_minutes
    }

    /// Issue a fresh code, replacing any outstanding one and resetting both counters.
    pub async fn issue(&self) -> laravel::Result<String> {
        let code = format!("{:06}", str::uuid().as_u128() % 1_000_000);
        let hashed = hash::make(&code).await?.into_string();

        cache::put(&self.code_key(), hashed, self.lifetime_minutes.minutes()).await?;
        cache::forget(&self.attempts_key()).await?;
        cache::put(
            &self.throttle_key(),
            laravel::now().timestamp().as_second() + Self::RESEND_SECONDS,
            Self::RESEND_SECONDS.seconds(),
        )
        .await?;

        Ok(code)
    }

    /// Seconds left before another code may be issued, zero when the requester may ask again.
    pub async fn seconds_until_resend(&self) -> laravel::Result<i64> {
        let available_at: Option<i64> = cache::get(&self.throttle_key()).await?;

        Ok(available_at.map_or(0, |at| (at - laravel::now().timestamp().as_second()).max(0)))
    }

    /// Check a guess. The code is spent on success, and destroyed once the allowance runs out.
    pub async fn verify(&self, code: &str) -> laravel::Result<bool> {
        let stored: Option<String> = cache::get(&self.code_key()).await?;

        if let Some(stored) = stored
            && hash::check(code.trim(), &stored).await
        {
            self.forget().await?;

            return Ok(true);
        }

        let attempts = cache::increment_or_add(&self.attempts_key(), 1, self.lifetime_minutes.minutes()).await?;

        if attempts >= Self::MAX_ATTEMPTS {
            self.forget().await?;
        }

        Ok(false)
    }

    pub async fn forget(&self) -> laravel::Result<()> {
        cache::forget(&self.code_key()).await?;
        cache::forget(&self.attempts_key()).await?;

        Ok(())
    }

    fn code_key(&self) -> String {
        format!("otp:{}", self.scope)
    }

    fn attempts_key(&self) -> String {
        format!("otp-attempts:{}", self.scope)
    }

    fn throttle_key(&self) -> String {
        format!("otp-throttle:{}", self.scope)
    }
}
