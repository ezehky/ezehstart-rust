use laravel::auth::{Authenticatable, RememberToken};
use laravel::db::{Condition, Json};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsToMany, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{
    ActivityLog, GateAccess, GateMap, Image, NotificationPreference, Passkey, PasswordHistory, Role, Transaction, UserConnectedAccount,
    UserConsent,
    UserDeletionReminder, UserProfile, UserTwoFactor, Video,
};

/// Which workspace an account signs in to. Fixed in code because a workspace is: a new one
/// needs its own middleware and route group, which no form can conjure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserType {
    #[default]
    User,
    Admin,
}

impl UserType {
    pub fn dashboard_path(self) -> &'static str {
        match self {
            UserType::Admin => "/app-splash",
            UserType::User => "/app",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum UserStatus {
    #[default]
    Active,
    Suspended,
    /// The account holder asked for the account to go. It still signs in and is still theirs:
    /// the grace period exists so a change of mind has somewhere to land.
    PendingDeletion,
    /// The grace period ran out and the account was anonymized rather than removed, because
    /// other rows still point at it. Nothing signs in from here.
    Deleted,
}

impl UserStatus {
    /// Why an account in this status may not sign in, or `None` when it may.
    pub fn blocked_message(self) -> Option<&'static str> {
        match self {
            UserStatus::Active | UserStatus::PendingDeletion => None,
            UserStatus::Suspended => Some("Your account has been suspended. Please contact support."),
            UserStatus::Deleted => Some("This account has been deleted."),
        }
    }

    /// An active/suspended switch can't express either deletion state, and saving over one
    /// would quietly cancel a deletion or revive an account that is gone.
    pub fn in_deletion_flow(self) -> bool {
        matches!(self, UserStatus::PendingDeletion | UserStatus::Deleted)
    }
}

/// What an account keeps for itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Listing key => the columns this account hides there.
    pub hidden_columns: std::collections::BTreeMap<String, Vec<String>>,
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    /// `None` for an account that signs in by email code, passkey or provider until its holder
    /// sets one.
    #[serde(skip)]
    pub password: Option<PasswordHash>,
    pub phone_number: Option<String>,
    pub avatar: Option<String>,
    #[default]
    pub user_type: UserType,
    #[default]
    pub status: UserStatus,
    #[serde(skip)]
    pub gates: Option<Json<GateMap>>,
    #[serde(skip)]
    pub preferences: Option<Json<Preferences>>,
    pub timezone: Option<String>,
    pub currency_id: Option<u64>,
    pub last_seen_at: Option<Timestamp>,
    pub deletion_requested_at: Option<Timestamp>,
    pub deletion_scheduled_at: Option<Timestamp>,
    #[serde(skip)]
    pub unverified_notice_sent_at: Option<Timestamp>,
    #[serde(skip)]
    pub inactivity_reminder_sent_at: Option<Timestamp>,
    pub deleted_at: Option<Timestamp>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub roles: BelongsToMany<Role>,
    #[has_one]
    pub profile: HasOne<UserProfile>,
    #[has_one]
    pub two_factor: HasOne<UserTwoFactor>,
    #[has_many]
    pub passkeys: HasMany<Passkey>,
    #[has_many]
    pub connected_accounts: HasMany<UserConnectedAccount>,
    #[has_many]
    pub password_histories: HasMany<PasswordHistory>,
    #[has_many]
    pub deletion_reminders: HasMany<UserDeletionReminder>,
    #[has_many]
    pub activity_logs: HasMany<ActivityLog>,
    #[has_many]
    pub consents: HasMany<UserConsent>,
    #[has_many]
    pub images: HasMany<Image>,
    #[has_many]
    pub videos: HasMany<Video>,
    #[has_many]
    pub transactions: HasMany<Transaction>,
    #[has_many]
    pub notification_preferences: HasMany<NotificationPreference>,
}

impl User {
    /// Every account still on the books: anonymized rows are left out of every listing.
    pub fn is_live() -> Condition {
        User::deleted_at.is_null()
    }

    pub fn is_admin(&self) -> bool {
        self.user_type == UserType::Admin
    }

    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }

    pub fn has_verified_email(&self) -> bool {
        self.email_verified_at.is_some()
    }

    /// The access map this account carries: its active roles merged with the highest access
    /// winning each key, then its personal override on top. Members carry none at all.
    pub async fn gate_map(&self) -> laravel::Result<GateMap> {
        if !self.is_admin() {
            return Ok(GateMap::new());
        }

        let roles = self.roles().query().filter(Role::is_active.eq(true)).get().await?;

        let mut gates = GateMap::new();

        for (key, access) in roles.iter().flat_map(Role::gate_map) {
            let held = gates.entry(key).or_default();
            *held = (*held).max(access);
        }

        if let Some(overrides) = &self.gates {
            gates.extend(overrides.0.clone());
        }

        Ok(gates)
    }

    pub fn hidden_columns(&self, table: &str) -> Vec<String> {
        self.preferences
            .as_ref()
            .and_then(|preferences| preferences.0.hidden_columns.get(table).cloned())
            .unwrap_or_default()
    }

    pub async fn can_access(&self, gate: &str, required: GateAccess) -> laravel::Result<bool> {
        let gates = self.gate_map().await?;

        Ok(gates.get(gate).copied().unwrap_or_default().covers(required))
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }

    pub fn admin(self) -> Self {
        self.state(|user, _| user.user_type(UserType::Admin))
    }

    pub fn suspended(self) -> Self {
        self.state(|user, _| user.status(UserStatus::Suspended))
    }

    pub fn pending_deletion(self) -> Self {
        self.state(|user, _| {
            user.status(UserStatus::PendingDeletion)
                .deletion_requested_at(laravel::now())
                .deletion_scheduled_at(laravel::now().plus(30.days()))
        })
    }
}
