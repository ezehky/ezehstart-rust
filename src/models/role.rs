use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::{BelongsToMany, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

/// How far an administrator may go inside one area of the admin workspace.
///
/// A ladder, not a set: `Full` contains `Create`, which contains `Modify`, which contains `View`.
/// A screen asks only for the lowest level it needs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum GateAccess {
    #[default]
    None,
    View,
    Modify,
    Create,
    Full,
}

impl GateAccess {
    pub fn covers(self, required: GateAccess) -> bool {
        // None is the floor, so it never satisfies a request, not even a request for None...
        if self == GateAccess::None || required == GateAccess::None {
            return false;
        }

        self >= required
    }
}

/// Gate key => access. Child areas use dotted keys (`users.roles`).
pub type GateMap = BTreeMap<String, GateAccess>;

/// Every gated area of the admin workspace, as (key, label). The gate editor and the
/// navigation both read this list, so a new screen starts here.
pub const ADMIN_GATES: &[(&str, &str)] = &[
    ("dashboard", "Dashboard"),
    ("config.site", "Site configuration"),
    ("config.json", "Raw configuration"),
    ("config.brand-colour", "Brand colour"),
    ("config.security", "Security"),
    ("config.file-storage", "File storage"),
    ("config.currencies", "Currencies"),
    ("config.email-settings", "Email settings"),
    ("config.notification-types", "Notification types"),
    ("users.admins", "Administrators"),
    ("users.members", "Members"),
    ("users.roles", "Roles"),
    ("users.activity", "Activity log"),
    ("users.deleted", "Deleted accounts"),
    ("users.newsletter", "Newsletter"),
    ("static.policies", "Policies"),
    ("static.faqs", "FAQs"),
    ("website.enquiries", "Enquiries"),
    ("website.careers", "Careers"),
    ("content.image-library", "Image library"),
    ("content.video-library", "Video library"),
    ("content.blogs", "Blog posts"),
    ("content.categories", "Categories"),
    ("content.tags", "Tags"),
    ("content.announcements", "Announcements"),
    ("marketing.campaigns", "Email campaigns"),
    ("marketing.templates", "Email templates"),
    ("finance.transactions", "Transactions"),
    ("finance.payments", "Payments"),
    ("finance.subscriptions", "Subscriptions"),
    ("finance.subaccounts", "Subaccounts"),
];

pub fn full_gates() -> GateMap {
    ADMIN_GATES
        .iter()
        .map(|(key, _)| ((*key).to_owned(), GateAccess::Full))
        .collect()
}

#[model]
pub struct Role {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub gates: Option<Json<GateMap>>,
    #[default]
    pub is_active: bool,
    #[default]
    pub is_protected: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub users: BelongsToMany<User>,
}

impl Role {
    pub const SUPER_ADMIN: &str = "super-admin";

    pub fn gate_map(&self) -> GateMap {
        self.gates.as_ref().map(|gates| gates.0.clone()).unwrap_or_default()
    }
}

#[factory(Role)]
pub struct RoleFactory;

impl RoleFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Role> {
        create!(Role {
            name: fake.words(2),
            slug: fake.unique().slug(),
            gates: GateMap::new(),
        })
    }

    pub fn with_gates(self, gates: GateMap) -> Self {
        self.state(move |role, _| role.gates(gates.clone()))
    }
}
