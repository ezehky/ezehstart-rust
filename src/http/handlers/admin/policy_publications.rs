use laravel::prelude::*;

use crate::actions::policies;
use crate::models::{ActivityAction, ActivityLog, Policy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Publication {
    /// Tell every active member the policy changed. Off by default...
    #[serde(default)]
    notify_members: bool,
}

/// Put a draft in force and archive the version it replaces; everyone owes consent again.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    mut policy: Policy,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<Publication>().await?;

    if !policy.is_draft() {
        return Ok(Redirect::back().with("status", "Only a draft can be published."));
    }

    policies::publish(&mut policy).await?;

    let emailed = match form.notify_members {
        true => Some(policies::email_members(&policy).await?),
        false => None,
    };

    let suffix = emailed
        .map(|count| format!(", emailed to {}", members(count)))
        .unwrap_or_default();

    ActivityLog::entry(
        ActivityAction::PolicyPublish,
        format!("Published {}{suffix}.", policy.label()),
    )
    .by(&admin)
    .on("policy", policy.id)
    .from(&request)
    .save()
    .await?;

    let status = match emailed {
        Some(count) => format!("{} is now live. Emailing {} about it.", policy.label(), members(count)),
        None => format!("{} is now live.", policy.label()),
    };

    Ok(Redirect::back().with("status", status))
}

fn members(count: u64) -> String {
    match count {
        1 => "1 member".to_owned(),
        count => format!("{count} members"),
    }
}
