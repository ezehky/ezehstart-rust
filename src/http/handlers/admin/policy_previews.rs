use laravel::inertia::Page;

use crate::actions::policies;
use crate::http::handlers::site;
use crate::models::Policy;

/// Any version, a draft included, on the public policy page.
pub async fn show(policy: Policy) -> laravel::Result<Page> {
    let current = policies::current(policy.policy_type).await?;

    site::legal::page(policy.policy_type, Some(policy), current, true).await
}
