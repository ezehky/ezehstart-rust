use laravel::crypt::Encrypted;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{PaymentVendor, User};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionInterval {
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Biannually,
    Annually,
}

impl SubscriptionInterval {
    /// Shortest first, which is also the order a pricing card offers them in.
    pub const ALL: [SubscriptionInterval; 6] = [
        SubscriptionInterval::Daily,
        SubscriptionInterval::Weekly,
        SubscriptionInterval::Monthly,
        SubscriptionInterval::Quarterly,
        SubscriptionInterval::Biannually,
        SubscriptionInterval::Annually,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SubscriptionInterval::Daily => "Daily",
            SubscriptionInterval::Weekly => "Weekly",
            SubscriptionInterval::Monthly => "Monthly",
            SubscriptionInterval::Quarterly => "Every 3 months",
            SubscriptionInterval::Biannually => "Every 6 months",
            SubscriptionInterval::Annually => "Yearly",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            SubscriptionInterval::Daily => "daily",
            SubscriptionInterval::Weekly => "weekly",
            SubscriptionInterval::Monthly => "monthly",
            SubscriptionInterval::Quarterly => "quarterly",
            SubscriptionInterval::Biannually => "biannually",
            SubscriptionInterval::Annually => "annually",
        }
    }

    /// Reads after a price: "₦5,000 / month".
    pub fn per_label(self) -> &'static str {
        match self {
            SubscriptionInterval::Daily => "day",
            SubscriptionInterval::Weekly => "week",
            SubscriptionInterval::Monthly => "month",
            SubscriptionInterval::Quarterly => "3 months",
            SubscriptionInterval::Biannually => "6 months",
            SubscriptionInterval::Annually => "year",
        }
    }

    /// The unit and count, the shape Stripe takes.
    pub fn unit_and_count(self) -> (&'static str, i64) {
        match self {
            SubscriptionInterval::Daily => ("day", 1),
            SubscriptionInterval::Weekly => ("week", 1),
            SubscriptionInterval::Monthly => ("month", 1),
            SubscriptionInterval::Quarterly => ("month", 3),
            SubscriptionInterval::Biannually => ("month", 6),
            SubscriptionInterval::Annually => ("year", 1),
        }
    }

    /// Only for comparing prices across intervals ("save 10%"), never for working out a date.
    pub fn average_days(self) -> f64 {
        match self {
            SubscriptionInterval::Daily => 1.0,
            SubscriptionInterval::Weekly => 7.0,
            SubscriptionInterval::Monthly => 365.25 / 12.0,
            SubscriptionInterval::Quarterly => 365.25 / 4.0,
            SubscriptionInterval::Biannually => 365.25 / 2.0,
            SubscriptionInterval::Annually => 365.25,
        }
    }

    /// The end of a period starting at `from`: the fallback when a vendor doesn't say when the
    /// next charge is due. Calendar months, so a month after January 31 is February 28.
    pub fn add_to(self, from: Timestamp) -> Timestamp {
        let (unit, count) = self.unit_and_count();
        let span = match unit {
            "day" => count.days(),
            "week" => count.weeks(),
            "month" => count.months(),
            _ => count.years(),
        };

        from.in_tz("UTC")
            .map(|zoned| zoned.plus(span).timestamp())
            .unwrap_or(from)
    }
}

/// What a plan can give. Code asks about a case, never about a plan's name, so renaming or
/// repricing a plan never changes what anyone can do. The cases are examples: a starter kit
/// has nothing of its own to sell. Remove a case only after its feature rows are gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "kebab-case")]
pub enum SubscriptionFeature {
    PrioritySupport,
    ApiAccess,
    TeamMembers,
    Projects,
}

impl SubscriptionFeature {
    pub const ALL: [SubscriptionFeature; 4] = [
        SubscriptionFeature::PrioritySupport,
        SubscriptionFeature::ApiAccess,
        SubscriptionFeature::TeamMembers,
        SubscriptionFeature::Projects,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SubscriptionFeature::PrioritySupport => "Priority support",
            SubscriptionFeature::ApiAccess => "API access",
            SubscriptionFeature::TeamMembers => "Team members",
            SubscriptionFeature::Projects => "Projects",
        }
    }

    /// A limit carries a number on the plan; anything else is simply granted or not.
    pub fn is_limit(self) -> bool {
        matches!(self, SubscriptionFeature::TeamMembers | SubscriptionFeature::Projects)
    }

    /// The line on a pricing card. A missing limit is unlimited.
    pub fn display_line(self, limit: Option<u64>) -> String {
        if !self.is_limit() {
            return self.label().to_owned();
        }

        match limit {
            None => format!("Unlimited {}", self.label().to_lowercase()),
            Some(limit) => format!("Up to {} {}", group_thousands(limit), self.label().to_lowercase()),
        }
    }
}

fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();

    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }

    grouped
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionStatus {
    /// Checkout opened, first payment not yet confirmed.
    #[default]
    Pending,
    Active,
    /// A renewal failed; the vendor is retrying, and access carries on meanwhile.
    PastDue,
    /// Won't renew. Access runs to the end of the paid period.
    Cancelled,
    Expired,
    /// A card-less free trial, which no vendor bills.
    Trialing,
}

impl SubscriptionStatus {
    pub const ALL: [SubscriptionStatus; 6] = [
        SubscriptionStatus::Pending,
        SubscriptionStatus::Active,
        SubscriptionStatus::PastDue,
        SubscriptionStatus::Cancelled,
        SubscriptionStatus::Expired,
        SubscriptionStatus::Trialing,
    ];

    /// Every status that may still grant access, depending on the period.
    pub const CURRENT: [SubscriptionStatus; 4] = [
        SubscriptionStatus::Active,
        SubscriptionStatus::PastDue,
        SubscriptionStatus::Cancelled,
        SubscriptionStatus::Trialing,
    ];

    /// The ones a vendor is still billing or winding down, which the sync keeps in step.
    pub const LIVE: [SubscriptionStatus; 3] = [
        SubscriptionStatus::Active,
        SubscriptionStatus::PastDue,
        SubscriptionStatus::Cancelled,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SubscriptionStatus::Pending => "Pending",
            SubscriptionStatus::Active => "Active",
            SubscriptionStatus::PastDue => "Past due",
            SubscriptionStatus::Cancelled => "Cancelled",
            SubscriptionStatus::Expired => "Expired",
            SubscriptionStatus::Trialing => "Trial",
        }
    }
}

#[model]
pub struct SubscriptionPlan {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    /// What an account without a subscription has. One plan at most.
    #[default]
    pub is_free: bool,
    #[default]
    pub is_recommended: bool,
    #[default]
    pub trial_days: u32,
    pub includes_plan_id: Option<u64>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many]
    pub prices: HasMany<SubscriptionPlanPrice>,
    #[has_many]
    pub features: HasMany<SubscriptionPlanFeature>,
    #[has_many]
    pub subscriptions: HasMany<Subscription>,
}

impl SubscriptionPlan {
    pub fn has_trial(&self) -> bool {
        !self.is_free && self.trial_days > 0
    }
}

#[model]
pub struct SubscriptionPlanPrice {
    pub id: u64,
    pub subscription_plan_id: u64,
    pub billing_interval: SubscriptionInterval,
    /// Minor units of `currency`.
    pub amount: u64,
    pub currency: String,
    /// A price is switched off rather than deleted, since subscriptions point at it.
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "subscription_plan_id")]
    pub plan: BelongsTo<SubscriptionPlan>,
}

impl SubscriptionPlanPrice {
    /// Whole percent cheaper per day than `base`, rounded down so a saving is never overstated.
    pub fn savings_against(&self, base: Option<&SubscriptionPlanPrice>) -> u32 {
        let Some(base) = base.filter(|base| base.id != self.id && base.amount > 0) else {
            return 0;
        };
        let per_day = self.amount as f64 / self.billing_interval.average_days();
        let base_per_day = base.amount as f64 / base.billing_interval.average_days();

        ((1.0 - per_day / base_per_day) * 100.0 + 1e-9).floor().max(0.0) as u32
    }
}

#[model]
pub struct SubscriptionPlanFeature {
    pub id: u64,
    pub subscription_plan_id: u64,
    pub feature: SubscriptionFeature,
    /// None is unlimited; only a limit feature carries a number.
    pub feature_limit: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// A price's copy on a vendor: a plan of its own on Paystack, a price under the plan's product
/// on Stripe. Created on the first checkout through that vendor.
#[model]
pub struct SubscriptionPlanVendor {
    pub id: u64,
    pub subscription_plan_id: u64,
    pub subscription_plan_price_id: u64,
    pub vendor: PaymentVendor,
    #[default]
    pub vendor_plan_id: String,
    pub vendor_product_id: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Subscription {
    pub id: u64,
    pub user_id: u64,
    pub subscription_plan_id: u64,
    pub subscription_plan_price_id: Option<u64>,
    pub vendor: Option<PaymentVendor>,
    pub vendor_subscription_id: Option<String>,
    pub vendor_customer_id: Option<String>,
    pub vendor_plan_id: Option<String>,
    /// Paystack's email token, which enabling or disabling a subscription needs.
    #[serde(skip)]
    pub vendor_token: Option<Encrypted<String>>,
    #[default]
    pub amount: u64,
    pub currency: String,
    pub billing_interval: Option<SubscriptionInterval>,
    #[default]
    pub status: SubscriptionStatus,
    pub current_period_ends_at: Option<Timestamp>,
    #[default]
    pub cancel_at_period_end: bool,
    pub cancelled_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to(foreign_key = "subscription_plan_id")]
    pub plan: BelongsTo<SubscriptionPlan>,
}

impl Subscription {
    fn period_running(&self) -> bool {
        self.current_period_ends_at
            .is_some_and(|ends_at| ends_at > laravel::now().timestamp())
    }

    /// Past due keeps access while the vendor retries; cancelled and trials run to the end of
    /// their period.
    pub fn grants_access(&self) -> bool {
        match self.status {
            SubscriptionStatus::Active | SubscriptionStatus::PastDue => true,
            SubscriptionStatus::Cancelled | SubscriptionStatus::Trialing => self.period_running(),
            _ => false,
        }
    }

    pub fn is_trial(&self) -> bool {
        self.status == SubscriptionStatus::Trialing
    }

    pub fn can_be_cancelled(&self) -> bool {
        matches!(self.status, SubscriptionStatus::Active | SubscriptionStatus::PastDue)
    }

    /// Both vendors can switch renewal back on while the paid time still runs.
    pub fn can_be_resumed(&self) -> bool {
        self.status == SubscriptionStatus::Cancelled && self.period_running() && self.vendor.is_some()
    }

    /// Cancelled and its paid time over: the sync marks it expired.
    pub fn is_over(&self) -> bool {
        self.status == SubscriptionStatus::Cancelled && !self.grants_access()
    }
}

#[factory(SubscriptionPlan)]
pub struct SubscriptionPlanFactory;

impl SubscriptionPlanFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<SubscriptionPlan> {
        let name = format!("{} {}", fake.words(2), fake.unique().number(1_u64..1_000_000));

        create!(SubscriptionPlan {
            slug: crate::actions::media_folders::slug(&name),
            name,
            is_active: true,
        })
    }

    pub fn free(self) -> Self {
        self.state(|plan, _| plan.is_free(true))
    }

    pub fn trial(self, days: u32) -> Self {
        self.state(move |plan, _| plan.trial_days(days))
    }

    pub fn including(self, plan_id: u64) -> Self {
        self.state(move |plan, _| plan.includes_plan_id(Some(plan_id)))
    }
}
