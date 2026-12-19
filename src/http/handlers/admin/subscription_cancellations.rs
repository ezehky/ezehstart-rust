use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::subscriptions;
use crate::models::{ActivityAction, ActivityLog, Subscription, SubscriptionPlan, User};

/// Stop a member's renewals on their behalf. Access runs to the end of the paid period.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    mut subscription: Subscription,
    request: Request,
) -> laravel::Result<Redirect> {
    if let Err(reason) = subscriptions::cancel(&mut subscription).await? {
        invalid!(subscription => reason);
    }

    log(
        &admin,
        &subscription,
        ActivityAction::SubscriptionCancel,
        "Cancelled",
        &request,
    )
    .await?;

    Ok(Redirect::back().with("status", "The subscription will not renew."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    mut subscription: Subscription,
    request: Request,
) -> laravel::Result<Redirect> {
    if let Err(reason) = subscriptions::resume(&mut subscription).await? {
        invalid!(subscription => reason);
    }

    log(
        &admin,
        &subscription,
        ActivityAction::SubscriptionResume,
        "Resumed renewal of",
        &request,
    )
    .await?;

    Ok(Redirect::back().with("status", "The subscription will renew again."))
}

async fn log(
    admin: &User,
    subscription: &Subscription,
    action: ActivityAction,
    verb: &str,
    request: &Request,
) -> laravel::Result<()> {
    let plan = SubscriptionPlan::find(subscription.subscription_plan_id).await?;
    let member = User::find(subscription.user_id).await?;

    ActivityLog::entry(
        action,
        format!(
            "{verb} the {} subscription of {}.",
            plan.map(|plan| plan.name).unwrap_or_default(),
            member.map_or_else(|| format!("account #{}", subscription.user_id), |member| member.email)
        ),
    )
    .by(admin)
    .on("subscription", subscription.id)
    .from(request)
    .save()
    .await?;

    Ok(())
}
