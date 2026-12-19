//! Saving and deleting plans from the admin screen. A price is switched off, never deleted,
//! since subscriptions point at it; a changed amount empties the vendors' copies so the next
//! checkout makes fresh ones.

use std::collections::BTreeMap;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::subscriptions::{self, Catalog};
use crate::actions::{currencies, media_folders};
use crate::models::{
    ActivityAction, ActivityLog, Subscription, SubscriptionFeature, SubscriptionInterval, SubscriptionPlan,
    SubscriptionPlanFeature, SubscriptionPlanPrice, User,
};

pub struct PlanInput {
    pub name: String,
    pub description: Option<String>,
    pub is_free: bool,
    pub is_recommended: bool,
    pub trial_days: u32,
    pub includes_plan_id: Option<u64>,
    pub is_active: bool,
    /// Minor units by interval. An interval left out is not sold.
    pub prices: BTreeMap<SubscriptionInterval, u64>,
    /// The features granted, a limit feature with its number (None is unlimited).
    pub features: Vec<(SubscriptionFeature, Option<u64>)>,
}

/// The plans `editing` may include: never itself, nor one that already includes it, which
/// would make a loop.
pub fn includable(catalog: &Catalog, editing: Option<u64>) -> Vec<&SubscriptionPlan> {
    catalog
        .plans
        .iter()
        .filter(|plan| match editing {
            Some(id) => plan.id != id && !catalog.included_chain(plan.id).iter().any(|included| included.id == id),
            None => true,
        })
        .collect()
}

pub async fn save(
    admin: &User,
    existing: Option<SubscriptionPlan>,
    input: PlanInput,
    request: &Request,
) -> laravel::Result<SubscriptionPlan> {
    if !input.is_free && input.prices.is_empty() {
        invalid!(prices => "Give the plan a price for at least one interval, or mark it free.");
    }

    let catalog = Catalog::load().await?;

    if let Some(included) = input.includes_plan_id
        && !includable(&catalog, existing.as_ref().map(|plan| plan.id))
            .iter()
            .any(|plan| plan.id == included)
    {
        invalid!(includes_plan_id => "Choose a plan that doesn't already include this one.");
    }

    let original = existing.as_ref().map(|plan| snapshot(&catalog, plan));
    let currency = currencies::default_code().await?;
    // A free plan is what everybody has already; there is nothing to try...
    let trial_days = if input.is_free { 0 } else { input.trial_days };
    let prices = if input.is_free {
        BTreeMap::new()
    } else {
        input.prices.clone()
    };

    let (plan, changed_prices) = laravel::db::transaction(async |_| {
        let plan = match existing.clone() {
            Some(mut plan) => {
                update!(plan {
                    name: input.name.trim(),
                    description: input.description.clone(),
                    is_free: input.is_free,
                    is_recommended: input.is_recommended,
                    trial_days,
                    includes_plan_id: input.includes_plan_id,
                    is_active: input.is_active,
                })
                .await?;
                plan
            }
            None => {
                create!(SubscriptionPlan {
                    name: input.name.trim(),
                    slug: unique_slug(&input.name).await?,
                    description: input.description.clone(),
                    is_free: input.is_free,
                    is_recommended: input.is_recommended,
                    trial_days,
                    includes_plan_id: input.includes_plan_id,
                    is_active: input.is_active,
                })
                .await?
            }
        };

        // One free plan and one recommended plan at a time: two of either couldn't both be
        // what the label says...
        if plan.is_free {
            update!(SubscriptionPlan::query().filter(SubscriptionPlan::id.ne(plan.id)) { is_free: false }).await?;
        }
        if plan.is_recommended {
            update!(SubscriptionPlan::query().filter(SubscriptionPlan::id.ne(plan.id)) { is_recommended: false })
                .await?;
        }

        let changed = save_prices(&plan, &prices, &currency).await?;
        save_features(&plan, &input.features).await?;

        Ok((plan, changed))
    })
    .await?;

    for price_id in changed_prices {
        subscriptions::price_changed(price_id).await?;
    }

    let catalog = Catalog::load().await?;
    let entry = match original {
        Some(original) => ActivityLog::entry(
            ActivityAction::SubscriptionPlanUpdate,
            format!("Updated the subscription plan {}.", plan.name),
        )
        .changes(original, snapshot(&catalog, &plan)),
        None => ActivityLog::entry(
            ActivityAction::SubscriptionPlanCreate,
            format!("Created the subscription plan {}.", plan.name),
        ),
    };
    entry
        .by(admin)
        .on("subscription_plan", plan.id)
        .from(request)
        .save()
        .await?;

    Ok(plan)
}

/// The ids of prices whose amount changed, for the vendors' copies to be emptied.
async fn save_prices(
    plan: &SubscriptionPlan,
    amounts: &BTreeMap<SubscriptionInterval, u64>,
    currency: &str,
) -> laravel::Result<Vec<u64>> {
    let existing = SubscriptionPlanPrice::query()
        .filter(SubscriptionPlanPrice::subscription_plan_id.eq(plan.id))
        .get()
        .await?;
    let mut changed = Vec::new();

    for interval in SubscriptionInterval::ALL {
        let price = existing
            .iter()
            .find(|price| price.billing_interval == interval)
            .cloned();

        match (price, amounts.get(&interval).copied()) {
            (Some(mut price), None) if price.is_active => {
                update!(price { is_active: false }).await?;
            }
            (Some(mut price), Some(amount)) => {
                if price.amount != amount {
                    changed.push(price.id);
                }
                update!(price {
                    amount,
                    is_active: true
                })
                .await?;
            }
            (None, Some(amount)) => {
                create!(SubscriptionPlanPrice {
                    subscription_plan_id: plan.id,
                    billing_interval: interval,
                    amount,
                    currency,
                    is_active: true,
                })
                .await?;
            }
            _ => {}
        }
    }

    Ok(changed)
}

async fn save_features(
    plan: &SubscriptionPlan,
    features: &[(SubscriptionFeature, Option<u64>)],
) -> laravel::Result<()> {
    SubscriptionPlanFeature::query()
        .filter(SubscriptionPlanFeature::subscription_plan_id.eq(plan.id))
        .delete()
        .await?;

    for (feature, limit) in features {
        create!(SubscriptionPlanFeature {
            subscription_plan_id: plan.id,
            feature: *feature,
            feature_limit: if feature.is_limit() { *limit } else { None },
        })
        .await?;
    }

    Ok(())
}

pub async fn delete(admin: &User, plan: SubscriptionPlan, request: &Request) -> laravel::Result<()> {
    if Subscription::query()
        .filter(Subscription::subscription_plan_id.eq(plan.id))
        .exists()
        .await?
    {
        invalid!(plan => "Somebody has subscribed to this plan, so it stays on file. Switch it off instead.");
    }

    if SubscriptionPlan::query()
        .filter(SubscriptionPlan::includes_plan_id.eq(plan.id))
        .exists()
        .await?
    {
        invalid!(plan => "Another plan includes everything in this one. Change that plan first.");
    }

    let name = plan.name.clone();
    let id = plan.id;
    plan.delete().await?;

    ActivityLog::entry(
        ActivityAction::SubscriptionPlanDelete,
        format!("Deleted the subscription plan {name}."),
    )
    .by(admin)
    .on("subscription_plan", id)
    .from(request)
    .save()
    .await?;

    Ok(())
}

/// What the activity log compares on an edit.
fn snapshot(catalog: &Catalog, plan: &SubscriptionPlan) -> Value {
    let prices: BTreeMap<&str, u64> = catalog
        .active_prices(plan.id)
        .into_iter()
        .map(|price| (price.billing_interval.key(), price.amount))
        .collect();
    let mut features: Vec<String> = catalog
        .features
        .iter()
        .filter(|row| row.subscription_plan_id == plan.id)
        .map(|row| match row.feature_limit {
            Some(limit) if row.feature.is_limit() => format!("{}: {limit}", row.feature.label()),
            _ => row.feature.label().to_owned(),
        })
        .collect();
    features.sort();

    json!({
        "name": plan.name,
        "description": plan.description,
        "is_free": plan.is_free,
        "is_recommended": plan.is_recommended,
        "trial_days": plan.trial_days,
        "includes_plan_id": plan.includes_plan_id,
        "is_active": plan.is_active,
        "prices": prices,
        "features": features,
    })
}

async fn unique_slug(name: &str) -> laravel::Result<String> {
    let base = match media_folders::slug(name) {
        slug if slug.is_empty() => "plan".to_owned(),
        slug => slug,
    };

    for attempt in 1.. {
        let slug = if attempt == 1 {
            base.clone()
        } else {
            format!("{base}-{attempt}")
        };

        if !SubscriptionPlan::query()
            .filter(SubscriptionPlan::slug.eq(&slug))
            .exists()
            .await?
        {
            return Ok(slug);
        }
    }

    unreachable!("an unbounded range always yields a free slug")
}
