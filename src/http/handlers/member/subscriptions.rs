use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::impersonation;
use crate::actions::subscriptions::{self, Catalog};
use crate::models::{Subscription, SubscriptionPlan, SubscriptionPlanPrice, SubscriptionStatus, User};

/// The member's subscription and the plans on offer, each priced at every interval it's sold
/// at, with its saving against the plan's shortest interval.
pub async fn index(Authenticated(user): Authenticated<User>, session: Session) -> laravel::Result<Page> {
    let catalog = Catalog::load().await?;
    let access = subscriptions::access_for(user.id).await?;
    let current = match &access {
        Some(access) => Some(access.clone()),
        None => {
            Subscription::query()
                .filter(Subscription::user_id.eq(user.id))
                .filter(Subscription::status.eq(SubscriptionStatus::Pending))
                .order_by(Subscription::id.desc())
                .first()
                .await?
        }
    };
    let current_plan_id = match &current {
        Some(current) if current.status != SubscriptionStatus::Pending => Some(current.subscription_plan_id),
        _ => catalog.free_plan().map(|plan| plan.id),
    };
    let can_act = !impersonation::is_impersonating(&session);
    let vendors: Vec<Value> = if can_act {
        subscriptions::vendor_options()
            .into_iter()
            .map(|vendor| json!({ "key": vendor.key(), "label": vendor.label() }))
            .collect()
    } else {
        Vec::new()
    };

    let plans: Vec<Value> = catalog.offered().map(|plan| plan_card(&catalog, plan)).collect();

    Ok(inertia::render(
        "member/Subscriptions",
        props! {
            plans,
            intervals => catalog
                .intervals()
                .into_iter()
                .map(|interval| json!({ "value": interval, "label": interval.label() }))
                .collect::<Vec<_>>(),
            current => current.as_ref().map(|current| subscription_row(&catalog, current)),
            current_plan_id,
            can_trial => !subscriptions::has_used_trial(user.id).await? && access.is_none(),
            can_subscribe => access.as_ref().is_none_or(Subscription::is_trial),
            can_act,
            vendors,
        },
    ))
}

fn plan_card(catalog: &Catalog, plan: &SubscriptionPlan) -> Value {
    let base = catalog.base_price(plan.id);
    let prices: Vec<Value> = if plan.is_free {
        Vec::new()
    } else {
        catalog
            .active_prices(plan.id)
            .into_iter()
            .map(|price| price_row(price, base))
            .collect()
    };

    json!({
        "id": plan.id,
        "name": plan.name,
        "description": plan.description,
        "is_free": plan.is_free,
        "is_recommended": plan.is_recommended,
        "trial_days": plan.trial_days,
        "has_trial": plan.has_trial(),
        "included_plan": plan.includes_plan_id.and_then(|id| catalog.plan(id)).map(|included| included.name.clone()),
        "feature_lines": catalog.feature_lines(plan.id),
        "base_interval": base.map(|price| price.billing_interval.label().to_lowercase()),
        "prices": prices,
    })
}

fn price_row(price: &SubscriptionPlanPrice, base: Option<&SubscriptionPlanPrice>) -> Value {
    json!({
        "id": price.id,
        "interval": price.billing_interval,
        "per_label": price.billing_interval.per_label(),
        "amount": price.amount,
        "currency": price.currency,
        "savings": price.savings_against(base),
    })
}

pub fn subscription_row(catalog: &Catalog, subscription: &Subscription) -> Value {
    json!({
        "id": subscription.id,
        "plan": catalog.plan(subscription.subscription_plan_id).map(|plan| plan.name.clone()),
        "status": subscription.status,
        "status_label": subscription.status.label(),
        "vendor": subscription.vendor.map(|vendor| vendor.label()),
        "amount": subscription.amount,
        "currency": subscription.currency,
        "per_label": subscription.billing_interval.map(|interval| interval.per_label()),
        "is_trial": subscription.is_trial(),
        "current_period_ends_at": subscription.current_period_ends_at,
        "can_cancel": subscription.can_be_cancelled(),
        "can_resume": subscription.can_be_resumed(),
    })
}
