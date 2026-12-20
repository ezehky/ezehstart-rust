use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use serde_json::{Value, json};

use crate::models::User;

/// What a bell entry is about. The topic decides its heading, icon and tint, so the message only
/// carries the detail; it is stored by `key`, so a topic retired from the code still reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationTopic {
    SecurityAlert,
    PaymentConfirmed,
    PaymentFailed,
    PaymentRefunded,
    SubscriptionStarted,
    SubscriptionPaymentFailed,
    SubscriptionEnded,
    /// Raised for the team rather than the account the payment belongs to.
    PaymentReview,
}

impl NotificationTopic {
    pub const ALL: [NotificationTopic; 8] = [
        Self::SecurityAlert,
        Self::PaymentConfirmed,
        Self::PaymentFailed,
        Self::PaymentRefunded,
        Self::SubscriptionStarted,
        Self::SubscriptionPaymentFailed,
        Self::SubscriptionEnded,
        Self::PaymentReview,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::SecurityAlert => "security-alert",
            Self::PaymentConfirmed => "payment-confirmed",
            Self::PaymentFailed => "payment-failed",
            Self::PaymentRefunded => "payment-refunded",
            Self::SubscriptionStarted => "subscription-started",
            Self::SubscriptionPaymentFailed => "subscription-payment-failed",
            Self::SubscriptionEnded => "subscription-ended",
            Self::PaymentReview => "admin.payment-review",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|topic| topic.key() == key)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SecurityAlert => "Security alert",
            Self::PaymentConfirmed => "Payment received",
            Self::PaymentFailed => "Payment not completed",
            Self::PaymentRefunded => "Refund sent",
            Self::SubscriptionStarted => "Subscription started",
            Self::SubscriptionPaymentFailed => "Subscription payment failed",
            Self::SubscriptionEnded => "Subscription ended",
            Self::PaymentReview => "Payment needs review",
        }
    }

    /// A name the bell maps to an icon; an unknown one falls back to the bell itself.
    pub fn icon(self) -> &'static str {
        match self {
            Self::SecurityAlert => "shield-alert",
            Self::PaymentConfirmed => "banknote",
            Self::PaymentFailed => "circle-x",
            Self::PaymentRefunded => "undo",
            Self::SubscriptionStarted => "sparkles",
            Self::SubscriptionPaymentFailed => "triangle-alert",
            Self::SubscriptionEnded => "calendar-x",
            Self::PaymentReview => "scale",
        }
    }

    pub fn tone(self) -> &'static str {
        match self {
            Self::PaymentConfirmed | Self::SubscriptionStarted => "green",
            Self::SecurityAlert | Self::PaymentFailed => "red",
            Self::SubscriptionPaymentFailed | Self::PaymentReview => "amber",
            Self::PaymentRefunded | Self::SubscriptionEnded => "blue",
        }
    }

    /// The switch an account holder can turn this off with. Team topics have none: they follow
    /// the gate that reaches the screen they point at.
    pub fn kind(self) -> Option<NotificationKind> {
        match self {
            Self::SecurityAlert => Some(NotificationKind::Security),
            Self::PaymentConfirmed
            | Self::PaymentFailed
            | Self::PaymentRefunded
            | Self::SubscriptionStarted
            | Self::SubscriptionPaymentFailed
            | Self::SubscriptionEnded => Some(NotificationKind::Billing),
            Self::PaymentReview => None,
        }
    }
}

/// The notification types the code raises itself, by slug. Seeded, and never deleted: an
/// administrator switches one off instead, so a missing row only means the seeder hasn't run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationKind {
    Billing,
    Security,
}

impl NotificationKind {
    pub const ALL: [NotificationKind; 2] = [Self::Billing, Self::Security];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Billing => "billing",
            Self::Security => "security",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Billing => "Payments and subscriptions",
            Self::Security => "Security",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Billing => "Receipts, payments that didn't go through, refunds and changes to your plan.",
            Self::Security => "Changes to your password, two-factor authentication and passkeys.",
        }
    }

    pub fn is_shipped(slug: &str) -> bool {
        Self::ALL.into_iter().any(|kind| kind.slug() == slug)
    }
}

/// One entry in an account's bell menu.
#[model]
pub struct Notification {
    pub id: u64,
    pub user_id: u64,
    pub topic: String,
    pub message: String,
    pub url: Option<String>,
    pub read_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl Notification {
    pub fn is_unread() -> Condition {
        Notification::read_at.is_null()
    }

    /// The shape the bell renders, with the topic's heading, icon and tint resolved here.
    pub fn entry(&self) -> Value {
        let topic = NotificationTopic::from_key(&self.topic);

        json!({
            "id": self.id,
            "label": topic.map_or("Notification", NotificationTopic::label),
            "icon": topic.map_or("bell", NotificationTopic::icon),
            "tone": topic.map_or("neutral", NotificationTopic::tone),
            "message": self.message,
            "url": self.url,
            "read": self.read_at.is_some(),
            "created_at": self.created_at,
        })
    }
}

#[factory(Notification)]
pub struct NotificationFactory;

impl NotificationFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Notification> {
        create!(Notification {
            user: User::factory(),
            topic: NotificationTopic::PaymentConfirmed.key(),
            message: fake.sentence(),
        })
    }

    pub fn owned_by(self, user: &User) -> Self {
        let id = user.id;
        self.state(move |notification, _| notification.user_id(id))
    }

    pub fn read(self) -> Self {
        self.state(|notification, _| notification.read_at(laravel::now()))
    }
}

/// A kind of notice an account can switch off.
#[model]
pub struct NotificationType {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub description: Option<String>,
    #[default]
    pub flow_order: u32,
    #[default]
    pub is_active: bool,
    #[default]
    pub enabled_by_default: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl NotificationType {
    /// The types offered on the settings page, in the order set; id keeps ties stable.
    pub async fn offered() -> laravel::Result<Vec<NotificationType>> {
        NotificationType::query()
            .filter(NotificationType::is_active.eq(true))
            .order_by(NotificationType::flow_order)
            .order_by(NotificationType::id)
            .get()
            .await
    }

    pub fn is_shipped(&self) -> bool {
        NotificationKind::is_shipped(&self.slug)
    }
}

#[factory(NotificationType)]
pub struct NotificationTypeFactory;

impl NotificationTypeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<NotificationType> {
        create!(NotificationType {
            slug: fake.unique().slug(),
            title: fake.words(2),
        })
    }
}

/// A choice an account made about one type. No row means the type's default.
#[model]
pub struct NotificationPreference {
    pub id: u64,
    pub user_id: u64,
    pub notification_type_id: u64,
    pub enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
