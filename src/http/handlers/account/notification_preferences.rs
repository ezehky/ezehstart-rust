use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::notifications;
use crate::models::{NotificationType, User};

#[laravel::input]
#[validate(authenticated)]
pub struct PreferencesForm {
    /// The types switched on; every other offered type is switched off.
    #[serde(default)]
    enabled: Vec<u64>,
}

/// Only the types still on offer, so a type the site switched off is no switch at all.
pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut types = Vec::new();

    for notification_type in NotificationType::offered().await? {
        types.push(json!({
            "id": notification_type.id,
            "title": notification_type.title,
            "description": notification_type.description,
            "enabled": notifications::accepts(user.id, &notification_type).await?,
        }));
    }

    Ok(inertia::render("account/Notifications", props! { types }))
}

pub async fn update(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<PreferencesForm>().await?;
    notifications::save_choices(&user, &form.enabled).await?;

    Ok(Redirect::back().with("status", "Your notification settings have been saved."))
}
