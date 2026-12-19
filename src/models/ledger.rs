use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, HasMany, HasOne, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::models::{TransactionGateway, User};

/// Rates are whole hundred-millionths, so the default currency's rate is exactly this.
pub const RATE_SCALE: u64 = 100_000_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum SymbolPosition {
    #[default]
    Before,
    After,
}

#[model]
pub struct Currency {
    pub id: u64,
    pub name: String,
    pub code: String,
    pub symbol: String,
    #[default]
    pub symbol_position: SymbolPosition,
    #[default]
    pub rate: u64,
    #[default]
    pub is_default: bool,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionType {
    Credit,
    Debit,
    /// Paid straight through without touching a wallet: a ledger row, but no balance movement.
    Direct,
}

/// What the money was for. A project adding a domain adds its case here rather than inventing
/// a second classification beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionGroup {
    Deposit,
    Withdrawal,
    Purchase,
    Refund,
    Subscription,
    /// A correction by an administrator, always logged with who and why.
    Adjustment,
}

impl TransactionGroup {
    pub const ALL: [TransactionGroup; 6] = [
        TransactionGroup::Deposit,
        TransactionGroup::Withdrawal,
        TransactionGroup::Purchase,
        TransactionGroup::Refund,
        TransactionGroup::Subscription,
        TransactionGroup::Adjustment,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TransactionGroup::Deposit => "Deposit",
            TransactionGroup::Withdrawal => "Withdrawal",
            TransactionGroup::Purchase => "Purchase",
            TransactionGroup::Refund => "Refund",
            TransactionGroup::Subscription => "Subscription",
            TransactionGroup::Adjustment => "Adjustment",
        }
    }
}

/// Which balance the row moves. None is the deliberate answer for a direct payment, and it is
/// what keeps those rows out of every balance.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionWallet {
    #[default]
    Balance,
    None,
}

/// How the money reached us, apart from what it was for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionVia {
    PaymentGateway,
    BankTransfer,
    Balance,
    /// Created by the system or an administrator, with no money moving outside.
    #[default]
    Platform,
}

impl TransactionVia {
    pub fn label(self) -> &'static str {
        match self {
            TransactionVia::PaymentGateway => "Payment gateway",
            TransactionVia::BankTransfer => "Bank transfer",
            TransactionVia::Balance => "Balance",
            TransactionVia::Platform => "Platform",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionStatus {
    Failed,
    #[default]
    Confirmed,
    /// Waiting on an administrator: a review, an evidence check.
    Queued,
    /// Handed to a gateway and waiting on its answer.
    Processing,
    Cancelled,
    /// The money moved but the row couldn't be written after it. Kept visible, never swallowed.
    ConfirmedButNotLogged,
    Refunded,
    Rejected,
}

impl TransactionStatus {
    pub const ALL: [TransactionStatus; 8] = [
        TransactionStatus::Confirmed,
        TransactionStatus::Queued,
        TransactionStatus::Processing,
        TransactionStatus::Failed,
        TransactionStatus::Cancelled,
        TransactionStatus::Rejected,
        TransactionStatus::Refunded,
        TransactionStatus::ConfirmedButNotLogged,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TransactionStatus::Failed => "Failed",
            TransactionStatus::Confirmed => "Confirmed",
            TransactionStatus::Queued => "Awaiting review",
            TransactionStatus::Processing => "Processing",
            TransactionStatus::Cancelled => "Cancelled",
            TransactionStatus::ConfirmedButNotLogged => "Confirmed, not logged",
            TransactionStatus::Refunded => "Refunded",
            TransactionStatus::Rejected => "Rejected",
        }
    }

    /// A final state. A settled row is never settled again: a webhook arriving twice is a
    /// no-op, not a second credit.
    pub fn is_settled(self) -> bool {
        matches!(
            self,
            TransactionStatus::Confirmed
                | TransactionStatus::Failed
                | TransactionStatus::Cancelled
                | TransactionStatus::Refunded
                | TransactionStatus::Rejected
        )
    }

    pub fn is_pending(self) -> bool {
        matches!(self, TransactionStatus::Queued | TransactionStatus::Processing)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ChargeType {
    #[default]
    Fee,
    Tax,
}

#[model]
pub struct Transaction {
    pub id: u64,
    pub user_id: u64,
    pub reference: String,
    pub transaction_type: TransactionType,
    pub transaction_group: TransactionGroup,
    #[default]
    pub transaction_wallet: TransactionWallet,
    /// Minor units of the default currency.
    pub amount: u64,
    pub description: String,
    #[default]
    pub via: TransactionVia,
    pub transactionable_type: Option<String>,
    pub transactionable_id: Option<u64>,
    #[default]
    pub status: TransactionStatus,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_one]
    pub balance: HasOne<TransactionBalance>,
    #[has_many]
    pub charges: HasMany<TransactionCharge>,
    #[has_one]
    pub meta: HasOne<TransactionMeta>,
    #[has_one]
    pub gateway: HasOne<TransactionGateway>,
}

impl Transaction {
    /// The amount with its direction, in minor units: what a statement adds up.
    pub fn signed_amount(&self) -> i64 {
        let amount = self.amount as i64;

        if self.transaction_type == TransactionType::Debit {
            -amount
        } else {
            amount
        }
    }
}

#[model]
pub struct TransactionBalance {
    pub id: u64,
    pub transaction_id: u64,
    pub balance_before: i64,
    pub balance_after: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct TransactionCharge {
    pub id: u64,
    pub transaction_id: u64,
    #[default]
    pub charge_type: ChargeType,
    pub amount: u64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What a gateway sent, kept verbatim for support and disputes.
#[model]
pub struct TransactionMeta {
    pub id: u64,
    pub transaction_id: u64,
    pub content: Json<Value>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Currency)]
pub struct CurrencyFactory;

impl CurrencyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Currency> {
        let code: String = format!("X{:02}", fake.unique().number(0_u64..100));

        create!(Currency {
            name: format!("Currency {code}"),
            symbol: code.clone(),
            code,
            rate: RATE_SCALE,
        })
    }
}
