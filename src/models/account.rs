use laravel::hash::PasswordHash;
use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;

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
