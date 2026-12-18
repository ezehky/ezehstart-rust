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
