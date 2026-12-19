use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use serde_json::{Value, json};

use crate::actions::announcements::{self, Draft, Media};
use crate::models::{ANNOUNCEMENT_ICONS, Announcement, AnnouncementLayout, Image, SiteConfig, User};
use crate::tables::{Column, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("title", "Announcement").locked().sortable(),
    Column::new("show_newsletter", "Newsletter form"),
    Column::new("starts_at", "Runs").sortable(),
    Column::new("is_active", "Status").sortable(),
];

#[laravel::input]
#[validate(authenticated)]
pub struct AnnouncementForm {
    #[validate(max_length(255))]
    title: Option<String>,
    #[validate(max_length(1000))]
    body: Option<String>,
    #[serde(default)]
    media: Media,
    #[validate(exists(Image::id))]
    image_id: Option<u64>,
    #[validate(max_length(60))]
    icon: Option<String>,
    #[validate(max_length(500))]
    link_url: Option<String>,
    #[validate(max_length(60))]
    link_label: Option<String>,
    #[serde(default)]
    show_newsletter: bool,
    #[serde(default)]
    layout: AnnouncementLayout,
    starts_on: Option<Date>,
    ends_on: Option<Date>,
    #[serde(default)]
    is_active: bool,
}

impl AnnouncementForm {
    fn draft(self) -> Draft {
        Draft {
            title: self.title,
            body: self.body,
            media: self.media,
            image_id: self.image_id,
            icon: self.icon,
            link_url: self.link_url,
            link_label: self.link_label,
            show_newsletter: self.show_newsletter,
            layout: self.layout,
            starts_on: self.starts_on,
            ends_on: self.ends_on,
            is_active: self.is_active,
        }
    }
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let timezone = SiteConfig::load().await?.general.timezone;
    let table = Table::new("announcements", COLUMNS, state, &admin);
    let page = table
        .apply(Announcement::query(), "id")
        .with(Announcement::image)
        .paginate(20)
        .await?
        .with_query_string();

    let mut rows = Vec::with_capacity(page.items().len());
    for announcement in page.items() {
        rows.push(row(announcement, &timezone).await?);
    }
    let mut rows = rows.into_iter();
    let announcements = page.map(|_| rows.next().unwrap_or_default());

    Ok(inertia::render(
        "admin/Announcements",
        props! {
            announcements,
            currentId => Announcement::current().await?.map(|announcement| announcement.id),
            icons => ANNOUNCEMENT_ICONS,
            layouts => AnnouncementLayout::ALL.map(|layout| json!({
                "value": layout,
                "label": layout.label(),
                "description": layout.description(),
            })),
            table => table.props(),
        },
    ))
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<AnnouncementForm>().await?;

    announcements::save(&admin, None, form.draft(), &request).await?;

    Ok(Redirect::back().with("status", "The announcement has been saved."))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    announcement: Announcement,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<AnnouncementForm>().await?;

    let changed = announcements::save(&admin, Some(announcement), form.draft(), &request).await?;

    Ok(Redirect::back().with(
        "status",
        if changed {
            "The announcement has been saved."
        } else {
            "Nothing changed."
        },
    ))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    announcement: Announcement,
    request: Request,
) -> laravel::Result<Redirect> {
    announcements::delete(&admin, announcement, &request).await?;

    Ok(Redirect::back().with("status", "The announcement has been deleted."))
}

async fn row(announcement: &Announcement, timezone: &str) -> laravel::Result<Value> {
    let image = match announcement.image.try_loaded().and_then(Option::as_ref) {
        Some(image) => Some(json!({ "id": image.id, "title": image.title, "url": image.url().await? })),
        None => None,
    };
    let (starts_on, ends_on) = announcements::window_dates(announcement, timezone);

    Ok(json!({
        "id": announcement.id,
        "title": announcement.title,
        "label": announcement.label(),
        "body": announcement.body,
        "image": image,
        "icon": announcement.icon,
        "link_url": announcement.link_url,
        "link_label": announcement.link_label,
        "show_newsletter": announcement.show_newsletter,
        "layout": announcement.layout,
        "starts_at": announcement.starts_at,
        "ends_at": announcement.ends_at,
        "starts_on": starts_on,
        "ends_on": ends_on,
        "is_active": announcement.is_active,
        "is_live": announcement.is_live(),
    }))
}
