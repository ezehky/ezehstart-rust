use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::{media_folders, notifications};
use crate::models::{ActivityAction, ActivityLog, NotificationType, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NotificationTypeForm {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(1000))]
    description: Option<String>,
    #[serde(default)]
    flow_order: u32,
    #[serde(default)]
    is_active: bool,
    #[serde(default)]
    enabled_by_default: bool,
}

pub async fn index() -> laravel::Result<Page> {
    let mut types = Vec::new();

    for notification_type in NotificationType::query()
        .order_by(NotificationType::flow_order)
        .order_by(NotificationType::id)
        .get()
        .await?
    {
        types.push(json!({
            "id": notification_type.id,
            "slug": notification_type.slug,
            "title": notification_type.title,
            "description": notification_type.description,
            "flow_order": notification_type.flow_order,
            "is_active": notification_type.is_active,
            "enabled_by_default": notification_type.enabled_by_default,
            "shipped": notification_type.is_shipped(),
            "reaches": notifications::subscribers(&notification_type).count().await?,
        }));
    }

    Ok(inertia::render("admin/NotificationTypes", props! { types }))
}

/// The slug is taken from the title once and never changes, because code and campaigns find a
/// type by it.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<NotificationTypeForm>().await?;
    let slug = media_folders::slug(&form.title);

    if slug.is_empty() {
        invalid!(title => "Give the type a title with letters or numbers in it.");
    }
    if NotificationType::query()
        .filter(NotificationType::slug.eq(&slug))
        .exists()
        .await?
    {
        invalid!(title => "There is already a type with this title.");
    }

    let notification_type = create!(NotificationType {
        slug,
        title: form.title.trim(),
        description: clean(form.description),
        flow_order: form.flow_order,
        is_active: form.is_active,
        enabled_by_default: form.enabled_by_default,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::NotificationTypeCreate,
        format!("Added the notification type “{}”.", notification_type.title),
    )
    .by(&admin)
    .on("notification_type", notification_type.id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The notification type has been saved."))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut notification_type: NotificationType,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<NotificationTypeForm>().await?;
    let original = snapshot(&notification_type);

    update!(notification_type {
        title: form.title.trim(),
        description: clean(form.description),
        flow_order: form.flow_order,
        is_active: form.is_active,
        enabled_by_default: form.enabled_by_default,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::NotificationTypeUpdate,
        format!("Updated the notification type “{}”.", notification_type.title),
    )
    .by(&admin)
    .on("notification_type", notification_type.id)
    .changes(original, snapshot(&notification_type))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The notification type has been saved."))
}

/// Every account's switch for the type goes with it. A type the code raises can only be
/// switched off: deleting it would leave a notice with nowhere to ask.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    notification_type: NotificationType,
    request: Request,
) -> laravel::Result<Redirect> {
    if notification_type.is_shipped() {
        return Ok(Redirect::back().with("status", "This type is built in. Switch it off instead."));
    }

    let (title, id) = (notification_type.title.clone(), notification_type.id);
    notification_type.delete().await?;

    ActivityLog::entry(
        ActivityAction::NotificationTypeDelete,
        format!("Deleted the notification type “{title}”."),
    )
    .by(&admin)
    .on("notification_type", id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The notification type has been deleted."))
}

fn snapshot(notification_type: &NotificationType) -> serde_json::Value {
    json!({
        "title": notification_type.title,
        "description": notification_type.description,
        "flow_order": notification_type.flow_order,
        "is_active": notification_type.is_active,
        "enabled_by_default": notification_type.enabled_by_default,
    })
}

fn clean(description: Option<String>) -> Option<String> {
    description
        .map(|description| description.trim().to_owned())
        .filter(|description| !description.is_empty())
}
