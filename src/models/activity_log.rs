use laravel::model::{BelongsTo, create, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ActivityAction {
    Login,
    Logout,
    Register,
    EmailVerified,
    PasswordReset,
    PasswordUpdate,
    ProfileUpdate,
    UserUpdate,
    RoleCreate,
    RoleUpdate,
    RoleDelete,
    SettingsUpdate,
    AccountDeleteSchedule,
    AccountDeleteCancel,
    AccountDelete,
    AccountAnonymize,
    AccountRestore,
    AccountPurge,
    ImpersonationStart,
    ImpersonationStop,
    TwoFactorEnable,
    TwoFactorDisable,
    TwoFactorRecoveryUsed,
    TwoFactorRecoveryRegenerate,
    PasskeyCreate,
    PasskeyDelete,
    SocialAccountLink,
    SocialAccountUnlink,
    Export,
    PolicyCreate,
    PolicyUpdate,
    PolicyPublish,
    FaqCreate,
    FaqUpdate,
    FaqDelete,
    EnquiryUpdate,
    EnquiryDelete,
    CareerCreate,
    CareerUpdate,
    CareerDelete,
    ImageUpload,
    ImageUpdate,
    ImageDelete,
    ImageFolderCreate,
    ImageFolderUpdate,
    ImageFolderDelete,
    VideoAdd,
    VideoUpdate,
    VideoDelete,
    VideoFolderCreate,
    VideoFolderUpdate,
    VideoFolderDelete,
    StorageSync,
    PostCreate,
    PostUpdate,
    PostPublish,
    PostDelete,
    CategoryCreate,
    CategoryUpdate,
    CategoryDelete,
    TagCreate,
    TagUpdate,
    TagDelete,
    TransactionCreate,
    TransactionConfirm,
    TransactionReject,
    TransactionRefund,
    PaymentFeeUpdate,
    SubaccountCreate,
    SubaccountUpdate,
    SubaccountDelete,
    WebhookRetry,
    SubscriptionPlanCreate,
    SubscriptionPlanUpdate,
    SubscriptionPlanDelete,
    SubscriptionCancel,
    SubscriptionResume,
    CurrencyCreate,
    CurrencyUpdate,
    CurrencyDefault,
    CurrencyDelete,
    AnnouncementCreate,
    AnnouncementUpdate,
    AnnouncementDelete,
    NewsletterSubscribe,
    NewsletterUnsubscribe,
    EmailCampaignCreate,
    EmailCampaignUpdate,
    EmailCampaignDelete,
    EmailCampaignSchedule,
    EmailCampaignSend,
    EmailCampaignTest,
    EmailTemplateCreate,
    EmailTemplateUpdate,
    EmailTemplateDelete,
    EmailSectionCreate,
    EmailSectionUpdate,
    EmailSectionDelete,
    NotificationTypeCreate,
    NotificationTypeUpdate,
    NotificationTypeDelete,
    DataExport,
    Import,
}

/// The audit trail: who did what, from where, and what it changed from.
#[model]
pub struct ActivityLog {
    pub id: u64,
    pub user_id: Option<u64>,
    pub action: ActivityAction,
    pub description: String,
    pub original: Option<Value>,
    pub changes: Option<Value>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub loggable_type: Option<String>,
    pub loggable_id: Option<u64>,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl ActivityLog {
    pub fn entry(action: ActivityAction, description: impl Into<String>) -> Entry {
        Entry {
            action,
            description: description.into(),
            user_id: None,
            original: None,
            changes: None,
            ip_address: None,
            user_agent: None,
            loggable: None,
        }
    }
}

pub struct Entry {
    action: ActivityAction,
    description: String,
    user_id: Option<u64>,
    original: Option<Value>,
    changes: Option<Value>,
    ip_address: Option<String>,
    user_agent: Option<String>,
    loggable: Option<(&'static str, u64)>,
}

impl Entry {
    pub fn by(mut self, user: &User) -> Self {
        self.user_id = Some(user.id);
        self
    }

    /// The actor when there may not be one, such as a scheduled sweep...
    pub fn by_maybe(mut self, user: Option<&User>) -> Self {
        self.user_id = user.map(|user| user.id);
        self
    }

    pub fn on(mut self, kind: &'static str, id: u64) -> Self {
        self.loggable = Some((kind, id));
        self
    }

    pub fn changes(mut self, original: Value, changes: Value) -> Self {
        self.original = Some(original);
        self.changes = Some(changes);
        self
    }

    pub fn from(mut self, request: &Request) -> Self {
        self.ip_address = Some(request.ip().to_string());
        self.user_agent = request
            .header("user-agent")
            .map(|agent| agent.chars().take(500).collect());
        self
    }

    pub async fn save(self) -> laravel::Result<ActivityLog> {
        let (loggable_type, loggable_id) = self.loggable.unzip();

        create!(ActivityLog {
            user_id: self.user_id,
            action: self.action,
            description: self.description,
            original: self.original,
            changes: self.changes,
            ip_address: self.ip_address,
            user_agent: self.user_agent,
            loggable_type: loggable_type.map(str::to_owned),
            loggable_id,
        })
        .await
    }
}
