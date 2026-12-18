use laravel::cache;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[model]
pub struct SiteSetting {
    pub id: u64,
    pub key: String,
    pub value: Value,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The site configuration an administrator edits from the dashboard rather than a deploy.
///
/// Every field has a default, so an install that never saved anything, or a stored document
/// missing a key added later, still reads as a complete configuration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SiteConfig {
    pub general: General,
    pub security: Security,
    pub email: EmailSettings,
    pub accounts: Accounts,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub name: String,
    pub email: String,
    pub phone: String,
    pub address: String,
    pub timezone: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Security {
    pub registration: bool,
    pub login_max_attempts: u32,
    pub login_decay_seconds: u32,
    /// How many earlier passwords an account may not reuse. Zero switches the check off...
    pub password_history: u32,
    /// Offer TOTP two-factor sign-in. Off closes the routes, and stops asking for codes...
    pub two_factor: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailSettings {
    pub verification: bool,
    /// Keep an unverified member out of their workspace until they verify, rather than only nagging...
    pub verification_strict: bool,
    /// Warn an account that never verifies, then remove it. Never while verification is off,
    /// when every new account is unverified and the sweep would take the whole member list...
    pub unverified_auto_delete: bool,
    pub unverified_notice_days: u32,
    pub unverified_delete_days: u32,
}

/// What happens to accounts over their lifetime: deletion on request, and the nudges.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accounts {
    /// Whether members may ask for their own account to be deleted at all.
    pub deletion: bool,
    pub deletion_days: u32,
    /// At the end of the window, keep an anonymized row where other records point at the
    /// account. Off removes it outright along with everything it owns.
    pub anonymize_after_deletion: bool,
    pub inactivity_reminder: bool,
    pub inactivity_reminder_days: u32,
}

impl Default for General {
    fn default() -> Self {
        Self {
            name: laravel::config().app.name.clone(),
            email: String::new(),
            phone: String::new(),
            address: String::new(),
            timezone: "UTC".to_owned(),
        }
    }
}

impl Default for Security {
    fn default() -> Self {
        Self {
            registration: true,
            login_max_attempts: 5,
            login_decay_seconds: 60,
            password_history: 3,
            two_factor: false,
        }
    }
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            verification: true,
            verification_strict: false,
            unverified_auto_delete: true,
            unverified_notice_days: 2,
            unverified_delete_days: 3,
        }
    }
}

impl Default for Accounts {
    fn default() -> Self {
        Self {
            deletion: false,
            deletion_days: 30,
            anonymize_after_deletion: true,
            inactivity_reminder: true,
            inactivity_reminder_days: 30,
        }
    }
}

// The getters below clamp to the bounds the settings form enforces, so a hand-edited
// document can't set a window of zero and have the next sweep act on it...

impl EmailSettings {
    pub fn prunes_unverified(&self) -> bool {
        self.verification && self.unverified_auto_delete
    }

    pub fn unverified_notice_days(&self) -> i64 {
        i64::from(self.unverified_notice_days.clamp(1, 30))
    }

    /// Always at least a day past the notice, so the warning and the removal never share a run.
    pub fn unverified_delete_days(&self) -> i64 {
        let notice = self.unverified_notice_days();

        i64::from(self.unverified_delete_days.min(60)).max(notice + 1)
    }

    /// What the warning promises: the days between it and the removal.
    pub fn unverified_grace_days(&self) -> i64 {
        self.unverified_delete_days() - self.unverified_notice_days()
    }
}

impl Accounts {
    pub fn deletion_days(&self) -> i64 {
        i64::from(self.deletion_days.clamp(1, 365))
    }

    pub fn inactivity_reminder_days(&self) -> i64 {
        i64::from(self.inactivity_reminder_days.clamp(1, 365))
    }
}

const KEY: &str = "site";
const CACHE_KEY: &str = "site-settings:site";

impl SiteConfig {
    pub async fn load() -> laravel::Result<SiteConfig> {
        cache::remember(CACHE_KEY, 1.day(), async || {
            let stored = SiteSetting::query()
                .filter(SiteSetting::key.eq(KEY))
                .value(SiteSetting::value)
                .await?;

            Ok(stored
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_default())
        })
        .await
    }

    pub async fn save(&self) -> laravel::Result<()> {
        let value = serde_json::to_value(self)?;

        match SiteSetting::first_where(SiteSetting::key.eq(KEY)).await? {
            Some(mut setting) => {
                update!(setting { value }).await?;
            }
            None => {
                create!(SiteSetting { key: KEY, value }).await?;
            }
        }

        cache::forget(CACHE_KEY).await?;

        Ok(())
    }
}
