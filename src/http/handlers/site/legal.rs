use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::policies;
use crate::models::{Policy, PolicyType, SiteConfig};

#[laravel::query]
pub struct Version {
    #[validate(max_length(20))]
    version: Option<String>,
}

/// The version in force, or an earlier one by `?version=` so anyone can reread what they accepted.
pub async fn show(policy_type: PolicyType, Query(query): Query<Version>) -> laravel::Result<Page> {
    let current = policies::current(policy_type).await?;
    let policy = match query.version.as_deref() {
        Some(version) => policies::version(policy_type, version).await?.or(current.clone()),
        None => current.clone(),
    };

    page(policy_type, policy, current, false).await
}

/// The policy page for one version. A preview shows a version that isn't in force yet, a draft
/// included, the way readers will see it once it is.
pub async fn page(
    policy_type: PolicyType,
    policy: Option<Policy>,
    current: Option<Policy>,
    preview: bool,
) -> laravel::Result<Page> {
    let title = policy
        .as_ref()
        .map_or(policy_type.default_title(), |policy| policy.title.as_str());
    let description = match policy.as_ref().and_then(|policy| policy.intro.clone()) {
        Some(intro) => intro,
        None => format!("The {title} for {}.", SiteConfig::load().await?.general.name),
    };

    head::merge(Head::new().title(title).description(&description));

    let related: Vec<_> = PolicyType::ALL
        .into_iter()
        .filter(|other| *other != policy_type)
        .map(|other| json!({ "label": other.default_title(), "href": other.path() }))
        .collect();

    Ok(inertia::render(
        "site/Legal",
        props! {
            title => title,
            intro => policy.as_ref().and_then(|policy| policy.intro.clone()),
            version => policy.as_ref().map(|policy| policy.version.clone()),
            updatedAt => policy.as_ref().map(|policy| policy.updated_at),
            superseded => !preview && policy.as_ref().is_some_and(|policy| current.as_ref().map(|c| c.id) != Some(policy.id)),
            currentUrl => policy_type.path(),
            sections => policy.as_ref().map(|policy| policies::sections(&policy.content)).unwrap_or_default(),
            related,
            preview,
        },
    ))
}
