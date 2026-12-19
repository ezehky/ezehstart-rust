use laravel::db::{self, Condition};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Image, User};

/// One address on the mailing list. Unsubscribing keeps the row with `unsubscribed_at` set, so
/// a later sign-up from the same address is the same row coming back.
#[model]
pub struct NewsletterSubscriber {
    pub id: u64,
    pub email: String,
    pub user_id: Option<u64>,
    pub unsubscribed_at: Option<Timestamp>,
    pub ip_address: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl NewsletterSubscriber {
    pub fn is_subscribed() -> Condition {
        NewsletterSubscriber::unsubscribed_at.is_null()
    }

    pub fn subscribed(&self) -> bool {
        self.unsubscribed_at.is_none()
    }
}

#[factory(NewsletterSubscriber)]
pub struct NewsletterSubscriberFactory;

impl NewsletterSubscriberFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<NewsletterSubscriber> {
        create!(NewsletterSubscriber {
            email: format!("{}{}", fake.unique().number(1_u64..1_000_000), fake.email()),
        })
    }
}

/// Where the picture sits while copy or the sign-up form shares the card with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AnnouncementLayout {
    /// The picture across the top. The narrower card, and the one that reads best on a phone.
    #[default]
    Stacked,
    /// Copy beside the picture; drops back to stacked on a small screen.
    Split,
}

impl AnnouncementLayout {
    pub const ALL: [AnnouncementLayout; 2] = [Self::Stacked, Self::Split];

    pub fn label(self) -> &'static str {
        match self {
            Self::Stacked => "Stacked",
            Self::Split => "Side by side",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Stacked => "Picture on top, copy and form below.",
            Self::Split => "Copy and form beside the picture.",
        }
    }
}

/// The icons an announcement may show in place of a picture. The popup draws each by name, so a
/// new one is added here and in the page's icon map together.
pub const ANNOUNCEMENT_ICONS: &[&str] = &[
    "megaphone",
    "gift",
    "sparkles",
    "bell",
    "rocket",
    "tag",
    "calendar",
    "star",
    "heart",
    "party-popper",
    "mail",
    "info",
];

/// The popup on the public pages: a promotion, a notice, or the newsletter sign-up with a picture.
#[model]
pub struct Announcement {
    pub id: u64,
    pub user_id: Option<u64>,
    pub title: Option<String>,
    pub body: Option<String>,
    pub image_id: Option<u64>,
    pub icon: Option<String>,
    pub link_url: Option<String>,
    pub link_label: Option<String>,
    #[default]
    pub show_newsletter: bool,
    #[default]
    pub layout: AnnouncementLayout,
    pub starts_at: Option<Timestamp>,
    /// The moment it stops: midnight after the last day it runs.
    pub ends_at: Option<Timestamp>,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub image: BelongsTo<Option<Image>>,
}

impl Announcement {
    pub const USAGE_TYPE: &str = "announcement";

    /// Switched on and inside its window.
    pub fn live() -> Condition {
        let now = laravel::now().timestamp();

        Announcement::is_active.eq(true)
            & (Announcement::starts_at.is_null() | Announcement::starts_at.le(now))
            & (Announcement::ends_at.is_null() | Announcement::ends_at.gt(now))
    }

    /// What the popup shows, if anything: the newest live row by when it started running, so
    /// one scheduled for tomorrow takes over tomorrow rather than sitting behind a later draft.
    pub async fn current() -> laravel::Result<Option<Announcement>> {
        Announcement::query()
            .filter(Announcement::live())
            .order_by(db::raw!("coalesce(starts_at, created_at)").desc())
            .order_by(Announcement::id.desc())
            .first()
            .await
    }

    pub fn is_live(&self) -> bool {
        let now = laravel::now().timestamp();

        self.is_active
            && self.starts_at.is_none_or(|starts| starts <= now)
            && self.ends_at.is_none_or(|ends| ends > now)
    }

    pub fn label(&self) -> String {
        match self.title.as_deref().filter(|title| !title.is_empty()) {
            Some(title) => title.to_owned(),
            None => format!("#{}", self.id),
        }
    }

    /// Changes whenever the announcement does, so an edited popup is shown again to a visitor
    /// who dismissed the earlier wording.
    pub fn dismiss_key(&self) -> String {
        format!("announcement-{}-{}", self.id, self.updated_at.as_second())
    }
}

#[factory(Announcement)]
pub struct AnnouncementFactory;

impl AnnouncementFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Announcement> {
        create!(Announcement {
            title: Some(fake.sentence()),
            body: Some(fake.sentence()),
            show_newsletter: true,
            is_active: true,
        })
    }
}
