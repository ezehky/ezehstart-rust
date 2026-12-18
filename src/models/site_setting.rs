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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmailSettings {
    pub verification: bool,
    /// Keep an unverified member out of their workspace until they verify, rather than only nagging...
    pub verification_strict: bool,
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
        }
    }
}

impl Default for EmailSettings {
    fn default() -> Self {
        Self {
            verification: true,
            verification_strict: false,
        }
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
