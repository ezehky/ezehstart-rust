use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::subscription_plans::{self, PlanInput};
use crate::actions::subscriptions::Catalog;
use crate::models::{
    Subscription, SubscriptionFeature, SubscriptionInterval, SubscriptionPlan, SubscriptionStatus, User,
};

#[laravel::input]
#[validate(authenticated)]
pub struct PlanForm {
    #[validate(required, max_length(150))]
    name: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[serde(default)]
    is_free: bool,
    #[serde(default)]
    is_recommended: bool,
    #[serde(default)]
    trial_days: Option<u32>,
    includes_plan_id: Option<u64>,
    #[serde(default)]
    is_active: bool,
    /// Amounts as typed ("5000.00") by interval; a blank one isn't sold.
    #[serde(default)]
    prices: PriceAmounts,
    #[serde(default)]
    features: Vec<FeatureGrant>,
}

#[laravel::input]
#[derive(Default)]
pub struct PriceAmounts {
    #[validate(max_length(20))]
    daily: Option<String>,
    #[validate(max_length(20))]
    weekly: Option<String>,
    #[validate(max_length(20))]
    monthly: Option<String>,
    #[validate(max_length(20))]
    quarterly: Option<String>,
    #[validate(max_length(20))]
    biannually: Option<String>,
    #[validate(max_length(20))]
    annually: Option<String>,
}

impl PriceAmounts {
    fn into_pairs(self) -> [(SubscriptionInterval, Option<String>); 6] {
        [
            (SubscriptionInterval::Daily, self.daily),
            (SubscriptionInterval::Weekly, self.weekly),
            (SubscriptionInterval::Monthly, self.monthly),
            (SubscriptionInterval::Quarterly, self.quarterly),
            (SubscriptionInterval::Biannually, self.biannually),
            (SubscriptionInterval::Annually, self.annually),
        ]
    }
}

#[laravel::input]
pub struct FeatureGrant {
    feature: SubscriptionFeature,
    limit: Option<u64>,
}

pub async fn index() -> laravel::Result<Page> {
    let catalog = Catalog::load().await?;
    let mut plans = Vec::new();

    for plan in &catalog.plans {
        let subscribers = Subscription::query()
            .filter(Subscription::subscription_plan_id.eq(plan.id))
            .filter(Subscription::status.is_in(SubscriptionStatus::CURRENT))
            .count()
            .await?;
        plans.push(row(&catalog, plan, subscribers));
    }

    Ok(inertia::render(
        "admin/SubscriptionPlans",
        props! {
            plans,
            intervals => SubscriptionInterval::ALL
                .map(|interval| json!({ "value": interval, "label": interval.label() })),
            features => SubscriptionFeature::ALL.map(|feature| json!({
                "value": feature,
                "label": feature.label(),
                "is_limit": feature.is_limit(),
            })),
        },
    ))
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let input = checked(request.validate::<PlanForm>().await?)?;

    subscription_plans::save(&admin, None, input, &request).await?;

    Ok(Redirect::back().with("status", "Plan created."))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    plan: SubscriptionPlan,
    request: Request,
) -> laravel::Result<Redirect> {
    let input = checked(request.validate::<PlanForm>().await?)?;

    subscription_plans::save(&admin, Some(plan), input, &request).await?;

    Ok(Redirect::back().with("status", "Plan updated."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    plan: SubscriptionPlan,
    request: Request,
) -> laravel::Result<Redirect> {
    subscription_plans::delete(&admin, plan, &request).await?;

    Ok(Redirect::back().with("status", "Plan deleted."))
}

fn checked(form: PlanForm) -> laravel::Result<PlanInput> {
    let trial_days = form.trial_days.unwrap_or(0);
    if trial_days > 365 {
        invalid!(trial_days => "A trial can last a year at most.");
    }

    let mut prices = BTreeMap::new();
    for (interval, amount) in form.prices.into_pairs() {
        let Some(amount) = amount.as_deref().map(str::trim).filter(|amount| !amount.is_empty()) else {
            continue;
        };
        match crate::actions::ledger::parse_amount(amount) {
            Some(amount) if amount >= 100 => {
                prices.insert(interval, amount);
            }
            _ => invalid!(prices => format!("Enter the {} price as at least 1.00.", interval.label().to_lowercase())),
        }
    }

    let mut features: Vec<(SubscriptionFeature, Option<u64>)> = Vec::new();
    for grant in form.features {
        if grant.limit == Some(0) {
            invalid!(features => format!("A limit on {} must be at least 1, or blank for unlimited.", grant.feature.label().to_lowercase()));
        }
        if !features.iter().any(|(feature, _)| *feature == grant.feature) {
            features.push((grant.feature, grant.limit));
        }
    }

    Ok(PlanInput {
        name: form.name,
        description: form
            .description
            .map(|description| description.trim().to_owned())
            .filter(|description| !description.is_empty()),
        is_free: form.is_free,
        is_recommended: form.is_recommended,
        trial_days,
        includes_plan_id: form.includes_plan_id,
        is_active: form.is_active,
        prices,
        features,
    })
}

fn row(catalog: &Catalog, plan: &SubscriptionPlan, subscribers: u64) -> Value {
    let prices: BTreeMap<&str, u64> = catalog
        .active_prices(plan.id)
        .into_iter()
        .map(|price| (price.billing_interval.key(), price.amount))
        .collect();
    let features: Vec<Value> = catalog
        .features
        .iter()
        .filter(|row| row.subscription_plan_id == plan.id)
        .map(|row| json!({ "feature": row.feature, "limit": row.feature_limit }))
        .collect();

    json!({
        "id": plan.id,
        "name": plan.name,
        "slug": plan.slug,
        "description": plan.description,
        "is_free": plan.is_free,
        "is_recommended": plan.is_recommended,
        "trial_days": plan.trial_days,
        "includes_plan_id": plan.includes_plan_id,
        "included_plan": plan.includes_plan_id.and_then(|id| catalog.plan(id)).map(|included| included.name.clone()),
        "is_active": plan.is_active,
        "prices": prices,
        "features": features,
        "feature_lines": catalog.feature_lines(plan.id),
        "subscribers": subscribers,
        "includable": subscription_plans::includable(catalog, Some(plan.id))
            .into_iter()
            .map(|included| included.id)
            .collect::<Vec<_>>(),
    })
}
