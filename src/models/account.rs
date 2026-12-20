use laravel::crypt::Encrypted;
use laravel::hash::PasswordHash;
use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[model]
pub struct UserProfile {
    pub id: u64,
    pub user_id: u64,
    pub gender: Option<String>,
    pub city: Option<String>,
    pub bio: Option<String>,
    pub work: Option<String>,
    pub country_id: Option<u64>,
    pub region_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

#[model]
pub struct PasswordHistory {
    pub id: u64,
    pub user_id: u64,
    #[serde(skip)]
    pub password: PasswordHash,
    #[default]
    pub created_at: Timestamp,
}

/// The warnings sent before a scheduled deletion, longest lead first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum DeletionReminder {
    FiveDays,
    OneDay,
}

impl DeletionReminder {
    pub const ALL: [DeletionReminder; 2] = [DeletionReminder::FiveDays, DeletionReminder::OneDay];

    pub fn days(self) -> i64 {
        match self {
            DeletionReminder::FiveDays => 5,
            DeletionReminder::OneDay => 1,
        }
    }

    pub fn lead(self) -> &'static str {
        match self {
            DeletionReminder::FiveDays => "in 5 days",
            DeletionReminder::OneDay => "tomorrow",
        }
    }
}

/// One reminder actually sent. The unique (user, reminder) pair is what claims it.
#[model]
pub struct UserDeletionReminder {
    pub id: u64,
    pub user_id: u64,
    pub reminder: DeletionReminder,
    #[default]
    pub sent_at: Timestamp,
}

/// An account's second factor. Live only once `confirmed_at` is set: enrolment writes the
/// secret first, and the first code that verifies confirms it.
#[model]
pub struct UserTwoFactor {
    pub id: u64,
    pub user_id: u64,
    #[serde(skip)]
    pub secret: Option<Encrypted<String>>,
    #[serde(skip)]
    pub recovery_codes: Option<Encrypted<Vec<String>>>,
    #[serde(skip)]
    pub remember_token: Option<String>,
    pub remember_expires_at: Option<Timestamp>,
    #[default]
    pub recovery_generated_count: u32,
    #[serde(skip)]
    pub last_used_step: Option<u64>,
    pub confirmed_at: Option<Timestamp>,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl UserTwoFactor {
    pub fn is_confirmed(&self) -> bool {
        self.confirmed_at.is_some()
    }

    pub fn recovery_codes_left(&self) -> usize {
        self.recovery_codes.as_ref().map_or(0, |codes| codes.len())
    }
}

/// A passkey: a WebAuthn key pair whose private half never leaves the device. Enrolled and
/// checked through `actions::passkeys`.
#[model]
pub struct Passkey {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub credential_id: String,
    #[serde(skip)]
    pub user_handle: String,
    #[serde(skip)]
    pub credential: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The OAuth providers an account may sign in with. A new one is a case here, its keys in
/// `.env` (`{NAME}_CLIENT_ID` / `_SECRET`), and, unless the framework ships a driver for it, a
/// driver registered in `app.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SocialProvider {
    Google,
    Github,
    Facebook,
}

impl SocialProvider {
    pub const ALL: [SocialProvider; 3] = [SocialProvider::Google, SocialProvider::Github, SocialProvider::Facebook];

    pub fn slug(self) -> &'static str {
        match self {
            SocialProvider::Google => "google",
            SocialProvider::Github => "github",
            SocialProvider::Facebook => "facebook",
        }
    }

    pub fn from_slug(slug: &str) -> Option<SocialProvider> {
        Self::ALL.into_iter().find(|provider| provider.slug() == slug)
    }

    /// The name `laravel::auth::social` knows the driver by, which also prefixes its `.env` keys.
    pub fn driver_name(self) -> laravel::auth::social::Provider {
        laravel::auth::social::Provider::new(self.slug())
    }

    pub fn label(self) -> &'static str {
        match self {
            SocialProvider::Google => "Google",
            SocialProvider::Github => "GitHub",
            SocialProvider::Facebook => "Facebook",
        }
    }
}

/// A provider identity linked to an account, matched by the provider's own id.
#[model]
pub struct UserConnectedAccount {
    pub id: u64,
    pub user_id: u64,
    pub provider: SocialProvider,
    #[serde(skip)]
    pub provider_id: String,
    pub nickname: Option<String>,
    pub email: Option<String>,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
