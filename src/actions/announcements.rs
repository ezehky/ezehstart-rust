//! The popup on the public pages. Only the newest live announcement is ever shown, so older
//! ones are history rather than a queue. Its picture comes from the image library and is
//! recorded as a usage, which is what stops the image being deleted while the popup shows it.

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::validation::invalid;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::image_library;
use crate::models::{
    ANNOUNCEMENT_ICONS, ActivityAction, ActivityLog, Announcement, AnnouncementLayout, SiteConfig, User,
};

/// A picture or an icon, never both: switching drops the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Media {
    #[default]
    Image,
    Icon,
}

pub struct Draft {
    pub title: Option<String>,
    pub body: Option<String>,
    pub media: Media,
    pub image_id: Option<u64>,
    pub icon: Option<String>,
    pub link_url: Option<String>,
    pub link_label: Option<String>,
    pub show_newsletter: bool,
    pub layout: AnnouncementLayout,
    pub starts_on: Option<Date>,
    /// The last day it runs, inclusive.
    pub ends_on: Option<Date>,
    pub is_active: bool,
}

fn text(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn start_of(date: Date, timezone: &str) -> Option<Timestamp> {
    date.at(0, 0, 0, 0)
        .in_tz(timezone)
        .or_else(|_| date.at(0, 0, 0, 0).in_tz("UTC"))
        .ok()
        .map(|zoned| zoned.timestamp())
}

/// The window as the dates the form shows: the stored end is the midnight after the last day.
pub fn window_dates(announcement: &Announcement, timezone: &str) -> (Option<Date>, Option<Date>) {
    let date = |at: Timestamp| {
        at.in_tz(timezone)
            .or_else(|_| at.in_tz("UTC"))
            .ok()
            .map(|zoned| zoned.date())
    };

    (
        announcement.starts_at.and_then(date),
        announcement
            .ends_at
            .and_then(date)
            .and_then(|date| date.yesterday().ok()),
    )
}

fn snapshot(announcement: &Announcement) -> Value {
    json!({
        "title": announcement.title,
        "body": announcement.body,
        "image_id": announcement.image_id,
        "icon": announcement.icon,
        "link_url": announcement.link_url,
        "link_label": announcement.link_label,
        "show_newsletter": announcement.show_newsletter,
        "layout": announcement.layout,
        "starts_at": announcement.starts_at,
        "ends_at": announcement.ends_at,
        "is_active": announcement.is_active,
    })
}

fn is_web_url(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|url| matches!(url.scheme(), "http" | "https") && url.host().is_some())
}

/// Create (`existing` None) or update. Whether anything changed, so saving the same form again
/// is not a log line.
pub async fn save(
    admin: &User,
    existing: Option<Announcement>,
    draft: Draft,
    request: &Request,
) -> laravel::Result<bool> {
    let title = text(draft.title);
    let body = text(draft.body);
    let has_copy = title.is_some() || body.is_some();
    let link_url = text(draft.link_url);
    let (image_id, icon) = match draft.media {
        Media::Image => (draft.image_id, None),
        Media::Icon => (None, text(draft.icon)),
    };

    match draft.media {
        Media::Image if image_id.is_none() && !has_copy => {
            invalid!(image_id => "Add a picture, or write a title or some copy for the popup to show.");
        }
        Media::Icon if icon.as_deref().is_none_or(|icon| !ANNOUNCEMENT_ICONS.contains(&icon)) => {
            invalid!(icon => "Choose an icon, or switch back to a picture.");
        }
        // An icon is decoration, not a message, so it never stands in for the copy.
        Media::Icon if !has_copy => {
            invalid!(title => "An icon needs a title or some copy beside it.");
        }
        _ => {}
    }
    if link_url.as_deref().is_some_and(|url| !is_web_url(url)) {
        invalid!(link_url => "Enter a full web address, starting with https://.");
    }
    if let (Some(starts), Some(ends)) = (draft.starts_on, draft.ends_on)
        && ends < starts
    {
        invalid!(ends_on => "The last day can't be before the first.");
    }

    let timezone = SiteConfig::load().await?.general.timezone;
    let starts_at = draft.starts_on.and_then(|date| start_of(date, &timezone));
    // The whole of the last day counts, so the window closes at the midnight after it.
    let ends_at = draft
        .ends_on
        .and_then(|date| date.tomorrow().ok())
        .and_then(|date| start_of(date, &timezone));
    let link_label = link_url.as_ref().and_then(|_| text(draft.link_label));

    let (announcement, action, original) = match existing {
        None => {
            let announcement = create!(Announcement {
                user_id: Some(admin.id),
                title,
                body,
                image_id,
                icon,
                link_url,
                link_label,
                show_newsletter: draft.show_newsletter,
                layout: draft.layout,
                starts_at,
                ends_at,
                is_active: draft.is_active,
            })
            .await?;

            (announcement, ActivityAction::AnnouncementCreate, None)
        }
        Some(mut announcement) => {
            let original = snapshot(&announcement);

            update!(announcement {
                title,
                body,
                image_id,
                icon,
                link_url,
                link_label,
                show_newsletter: draft.show_newsletter,
                layout: draft.layout,
                starts_at,
                ends_at,
                is_active: draft.is_active,
            })
            .await?;

            if snapshot(&announcement) == original {
                return Ok(false);
            }

            (announcement, ActivityAction::AnnouncementUpdate, Some(original))
        }
    };

    image_library::sync_usages(
        Announcement::USAGE_TYPE,
        announcement.id,
        "image",
        &announcement.image_id.into_iter().collect::<Vec<_>>(),
    )
    .await?;

    let verb = match original {
        None => "Created",
        Some(_) => "Updated",
    };
    let mut entry = ActivityLog::entry(action, format!("{verb} the announcement {}.", announcement.label()))
        .by(admin)
        .on("announcement", announcement.id)
        .from(request);
    if let Some(original) = original {
        entry = entry.changes(original, snapshot(&announcement));
    }
    entry.save().await?;

    Ok(true)
}

pub async fn delete(admin: &User, announcement: Announcement, request: &Request) -> laravel::Result<()> {
    let (label, id) = (announcement.label(), announcement.id);

    // Releases the picture, so the library can delete it once nothing else uses it.
    image_library::sync_usages(Announcement::USAGE_TYPE, id, "image", &[]).await?;
    announcement.delete().await?;

    ActivityLog::entry(
        ActivityAction::AnnouncementDelete,
        format!("Deleted the announcement {label}."),
    )
    .by(admin)
    .on("announcement", id)
    .from(request)
    .save()
    .await?;

    Ok(())
}
