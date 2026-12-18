use laravel::auth::{Authenticatable, RememberToken};
use laravel::db::Json;
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsToMany, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{GateAccess, GateMap, PasswordHistory, Role, UserProfile};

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
}

impl UserStatus {
    /// Why an account in this status may not sign in, or `None` when it may.
    pub fn blocked_message(self) -> Option<&'static str> {
        match self {
            UserStatus::Active => None,
            UserStatus::Suspended => Some("Your account has been suspended. Please contact support."),
        }
    }
}

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    pub phone_number: Option<String>,
    pub avatar: Option<String>,
    #[default]
    pub user_type: UserType,
    #[default]
    pub status: UserStatus,
    #[serde(skip)]
    pub gates: Option<Json<GateMap>>,
    pub timezone: Option<String>,
    pub last_seen_at: Option<Timestamp>,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub roles: BelongsToMany<Role>,
    #[has_one]
    pub profile: HasOne<UserProfile>,
    #[has_many]
    pub password_histories: HasMany<PasswordHistory>,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.user_type == UserType::Admin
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
}
