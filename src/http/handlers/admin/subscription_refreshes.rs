use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::subscriptions;
use crate::models::Subscription;

/// Ask the vendor where a subscription stands, for when a webhook went missing.
pub async fn store(subscription: Subscription) -> laravel::Result<Redirect> {
    let vendor = subscription.vendor;

    match subscriptions::refresh(subscription).await? {
        Ok(current) => Ok(Redirect::back().with(
            "status",
            format!(
                "{} reports it as {}.",
                vendor.map_or("The provider", |vendor| vendor.label()),
                current.status.label().to_lowercase()
            ),
        )),
        Err(reason) => invalid!(subscription => reason),
    }
}
