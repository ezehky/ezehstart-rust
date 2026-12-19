use laravel::db::Json;
use laravel::model::{BelongsTo, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::Transaction;

/// Where money came in. Manual is a bank transfer recorded by an administrator; every other
/// case is a gateway with a driver in `actions::gateways`. Adding a vendor is a case here,
/// its keys in `config::services::Payments`, and its driver.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentVendor {
    #[default]
    Manual,
    Paystack,
    Stripe,
    Flutterwave,
    Paypal,
    Opay,
    Monnify,
    Korapay,
    Bachs,
}

impl PaymentVendor {
    pub const GATEWAYS: [PaymentVendor; 8] = [
        PaymentVendor::Paystack,
        PaymentVendor::Stripe,
        PaymentVendor::Flutterwave,
        PaymentVendor::Paypal,
        PaymentVendor::Opay,
        PaymentVendor::Monnify,
        PaymentVendor::Korapay,
        PaymentVendor::Bachs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PaymentVendor::Manual => "Bank transfer",
            PaymentVendor::Paystack => "Paystack",
            PaymentVendor::Stripe => "Stripe",
            PaymentVendor::Flutterwave => "Flutterwave",
            PaymentVendor::Paypal => "PayPal",
            PaymentVendor::Opay => "OPay",
            PaymentVendor::Monnify => "Monnify",
            PaymentVendor::Korapay => "Korapay",
            PaymentVendor::Bachs => "Bachs",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            PaymentVendor::Manual => "manual",
            PaymentVendor::Paystack => "paystack",
            PaymentVendor::Stripe => "stripe",
            PaymentVendor::Flutterwave => "flutterwave",
            PaymentVendor::Paypal => "paypal",
            PaymentVendor::Opay => "opay",
            PaymentVendor::Monnify => "monnify",
            PaymentVendor::Korapay => "korapay",
            PaymentVendor::Bachs => "bachs",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::GATEWAYS.into_iter().find(|vendor| vendor.key() == key)
    }

    pub fn is_manual(self) -> bool {
        self == PaymentVendor::Manual
    }

    /// The vendors whose drivers bill subscriptions; the rest are never offered for a plan.
    pub fn bills_subscriptions(self) -> bool {
        matches!(self, PaymentVendor::Paystack | PaymentVendor::Stripe)
    }
}

#[model]
pub struct TransactionGateway {
    pub id: u64,
    pub transaction_id: u64,
    #[default]
    pub vendor: PaymentVendor,
    pub currency: Option<String>,
    pub gateway_id: Option<String>,
    pub gateway_request_id: Option<String>,
    pub gateway_url: Option<String>,
    pub channel: Option<String>,
    /// Why the row wasn't settled automatically: a short or wrong-currency payment, or the
    /// vendor's own failure message. Set on a processing row, it means a person must decide.
    pub failure_reason: Option<String>,
    pub expires_at: Option<Timestamp>,
    pub paid_at: Option<Timestamp>,
    pub verified_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub transaction: BelongsTo<Transaction>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WebhookTopic {
    Charge,
    Refund,
    /// A renewal, a failed renewal, or a change to a subscription the vendor bills.
    Subscription,
    #[default]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WebhookStatus {
    #[default]
    Pending,
    Processed,
    /// Understood, but nothing of ours to act on.
    Ignored,
    /// The queue gave up asking the vendor. Retryable from the Payments screen.
    Failed,
}

impl WebhookStatus {
    pub const ALL: [WebhookStatus; 4] = [
        WebhookStatus::Pending,
        WebhookStatus::Processed,
        WebhookStatus::Ignored,
        WebhookStatus::Failed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WebhookStatus::Pending => "Pending",
            WebhookStatus::Processed => "Processed",
            WebhookStatus::Ignored => "Ignored",
            WebhookStatus::Failed => "Failed",
        }
    }

    pub fn is_retryable(self) -> bool {
        matches!(self, WebhookStatus::Pending | WebhookStatus::Failed)
    }
}

#[model]
pub struct PaymentWebhook {
    pub id: u64,
    pub vendor: PaymentVendor,
    pub event_key: String,
    pub event_name: Option<String>,
    #[default]
    pub topic: WebhookTopic,
    pub reference: Option<String>,
    pub payload: Json<Value>,
    #[default]
    pub status: WebhookStatus,
    #[default]
    pub attempts: u32,
    pub last_error: Option<String>,
    pub processed_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
