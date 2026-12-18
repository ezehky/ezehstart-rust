use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// The legal pages the site publishes. A new case is a new public page: the routes, the admin
/// screen and the footer all walk `ALL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PolicyType {
    Terms,
    Privacy,
    Cookies,
}

impl PolicyType {
    pub const ALL: [PolicyType; 3] = [PolicyType::Terms, PolicyType::Privacy, PolicyType::Cookies];

    pub fn slug(self) -> &'static str {
        match self {
            PolicyType::Terms => "terms",
            PolicyType::Privacy => "privacy",
            PolicyType::Cookies => "cookies",
        }
    }

    pub fn path(self) -> String {
        format!("/{}", self.slug())
    }

    pub fn default_title(self) -> &'static str {
        match self {
            PolicyType::Terms => "Terms of Service",
            PolicyType::Privacy => "Privacy Policy",
            PolicyType::Cookies => "Cookie Policy",
        }
    }

    /// Terms and privacy ask for consent when first drafted; a cookie notice is informational...
    pub fn asks_for_consent(self) -> bool {
        !matches!(self, PolicyType::Cookies)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PolicyStatus {
    #[default]
    Draft,
    Published,
    /// Superseded. Never deleted: a consent record points at the version somebody accepted.
    Archived,
}

/// One version of one legal page. Published text is superseded by a new version, never edited.
#[model]
pub struct Policy {
    pub id: u64,
    pub policy_type: PolicyType,
    pub version: String,
    pub title: String,
    pub intro: Option<String>,
    pub content: String,
    #[default]
    pub requires_consent: bool,
    #[default]
    pub status: PolicyStatus,
    pub effective_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub consents: HasMany<UserConsent>,
}

impl Policy {
    /// Published and past its effective date: the version actually in force.
    pub fn is_live() -> Condition {
        Policy::status.eq(PolicyStatus::Published)
            & (Policy::effective_at.is_null() | Policy::effective_at.le(laravel::now().timestamp()))
    }

    pub fn is_draft(&self) -> bool {
        self.status == PolicyStatus::Draft
    }

    pub fn label(&self) -> String {
        format!("{} v{}", self.title, self.version)
    }

    pub fn url(&self) -> String {
        self.policy_type.path()
    }
}

/// That one account accepted one version of one policy, and when, and from where. Never updated.
#[model]
pub struct UserConsent {
    pub id: u64,
    pub user_id: u64,
    pub policy_id: u64,
    #[default]
    pub accepted_at: Timestamp,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub policy: BelongsTo<Policy>,
}

#[factory(Policy)]
pub struct PolicyFactory;

impl PolicyFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Policy> {
        create!(Policy {
            policy_type: PolicyType::Terms,
            version: "1.0",
            title: "Terms of Service",
            content: "<h2>Using the service</h2><p>Be kind.</p>",
            requires_consent: true,
        })
    }

    pub fn of(self, policy_type: PolicyType) -> Self {
        self.state(move |policy, _| {
            policy
                .policy_type(policy_type)
                .title(policy_type.default_title())
                .requires_consent(policy_type.asks_for_consent())
        })
    }

    pub fn version(self, version: &'static str) -> Self {
        self.state(move |policy, _| policy.version(version))
    }

    pub fn published(self) -> Self {
        self.state(|policy, _| {
            policy
                .status(PolicyStatus::Published)
                .effective_at(laravel::now().plus((-1).minutes()))
        })
    }
}
