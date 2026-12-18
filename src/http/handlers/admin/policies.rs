use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{policies, rich_text};
use crate::models::{ActivityAction, ActivityLog, Policy, PolicyType, User, UserStatus, UserType};

#[laravel::input]
#[validate(authenticated)]
pub struct PolicyForm {
    policy_type: PolicyType,
    #[validate(required, max_length(20))]
    version: String,
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(500))]
    intro: Option<String>,
    #[validate(required, max_length(200000))]
    content: String,
    #[serde(default)]
    requires_consent: bool,
}

#[laravel::query]
pub struct Drafting {
    policy_type: Option<PolicyType>,
}

/// Every version of every policy, newest first; the page groups them by type.
pub async fn index() -> laravel::Result<Page> {
    let policies = Policy::query()
        .with_count(Policy::consents)
        .order_by(Policy::id.desc())
        .get()
        .await?;

    let member_count = User::query()
        .filter(User::user_type.eq(UserType::User) & User::status.eq(UserStatus::Active) & User::is_live())
        .count()
        .await?;

    Ok(inertia::render(
        "admin/policies/Index",
        props! { policies, types => types(), memberCount => member_count },
    ))
}

/// A new version starts from the text in force, so it's an edit rather than a blank page.
pub async fn create(Query(drafting): Query<Drafting>) -> laravel::Result<Page> {
    let policy_type = drafting.policy_type.unwrap_or(PolicyType::Terms);
    let current = policies::current(policy_type).await?;

    let draft = json!({
        "id": null,
        "policy_type": policy_type,
        "version": policies::next_version(policy_type).await?,
        "title": current.as_ref().map_or(policy_type.default_title(), |policy| policy.title.as_str()),
        "intro": current.as_ref().and_then(|policy| policy.intro.clone()),
        "content": current.as_ref().map(|policy| policy.content.clone()).unwrap_or_default(),
        "requires_consent": current.as_ref().map_or(policy_type.asks_for_consent(), |policy| policy.requires_consent),
    });

    Ok(inertia::render(
        "admin/policies/Form",
        props! { policy => draft, types => types() },
    ))
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<PolicyForm>().await?;
    ensure_unique_version(&form, None).await?;

    let policy = create!(Policy {
        policy_type: form.policy_type,
        version: &form.version,
        title: &form.title,
        intro: form.intro.clone(),
        content: rich_text::sanitize(&form.content),
        requires_consent: form.requires_consent,
    })
    .await?;

    ActivityLog::entry(ActivityAction::PolicyCreate, format!("Drafted {}.", policy.label()))
        .by(&admin)
        .on("policy", policy.id)
        .from(&request)
        .save()
        .await?;

    Ok(redirect!(index).with("status", "Draft saved. Publish it when you're ready."))
}

/// Published text is what people consented to: it's superseded, never edited.
pub async fn edit(policy: Policy) -> laravel::Result<Page> {
    laravel::abort_unless(policy.is_draft(), 403)?;

    Ok(inertia::render(
        "admin/policies/Form",
        props! { policy, types => types() },
    ))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut policy: Policy,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(policy.is_draft(), 403)?;

    let form = request.validate::<PolicyForm>().await?;
    ensure_unique_version(&form, Some(policy.id)).await?;

    let original = json!({ "version": policy.version, "title": policy.title, "intro": policy.intro, "requires_consent": policy.requires_consent });

    update!(policy {
        policy_type: form.policy_type,
        version: &form.version,
        title: &form.title,
        intro: form.intro.clone(),
        content: rich_text::sanitize(&form.content),
        requires_consent: form.requires_consent,
    })
    .await?;

    ActivityLog::entry(ActivityAction::PolicyUpdate, format!("Updated the draft {}.", policy.label()))
        .by(&admin)
        .on("policy", policy.id)
        .changes(
            original,
            json!({ "version": policy.version, "title": policy.title, "intro": policy.intro, "requires_consent": policy.requires_consent }),
        )
        .from(&request)
        .save()
        .await?;

    Ok(redirect!(index).with("status", "Draft saved. Publish it when you're ready."))
}

async fn ensure_unique_version(form: &PolicyForm, ignore: Option<u64>) -> laravel::Result<()> {
    let mut taken =
        Policy::query().filter(Policy::policy_type.eq(form.policy_type) & Policy::version.eq(&form.version));

    if let Some(id) = ignore {
        taken = taken.filter(Policy::id.ne(id));
    }

    if taken.exists().await? {
        invalid!(version => "This policy already has a version with that number.");
    }

    Ok(())
}

fn types() -> Vec<serde_json::Value> {
    PolicyType::ALL
        .into_iter()
        .map(|policy_type| json!({ "value": policy_type, "title": policy_type.default_title(), "path": policy_type.path() }))
        .collect()
}
