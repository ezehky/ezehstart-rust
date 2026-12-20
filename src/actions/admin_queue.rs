//! "Waiting on you": queues that stay until the records behind them are dealt with, read live
//! rather than from notifications. The dashboard lists them and the bell counts them.

use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{
    Enquiry, EnquiryStatus, GateAccess, GateMap, PaymentWebhook, Role, Transaction, TransactionStatus, User, UserType,
    WebhookStatus,
};

/// One queue and how long its oldest record has waited.
#[derive(Serialize)]
pub struct Pending {
    key: &'static str,
    label: &'static str,
    message: String,
    href: &'static str,
    since: Option<Timestamp>,
}

/// Only the queues this admin's gates reach, longest waiting first.
pub async fn pending_for(gates: &GateMap) -> laravel::Result<Vec<Pending>> {
    let reaches = |gate: &str| gates.get(gate).is_some_and(|access| access.covers(GateAccess::View));
    let mut items = Vec::new();

    if reaches("users.admins") {
        let count = stranded_admins().count().await?;
        if count > 0 {
            items.push(Pending {
                key: "stranded-admins",
                label: "Admins without a role",
                message: format!(
                    "{} can't reach anything until a live role is assigned.",
                    plural(count, "admin account", "admin accounts")
                ),
                href: "/app-splash/admins?role=none",
                since: stranded_admins()
                    .oldest(User::created_at)
                    .value(User::created_at)
                    .await?,
            });
        }
    }

    if reaches("finance.transactions") {
        for (status, key, label, href, message) in [
            (
                TransactionStatus::ConfirmedButNotLogged,
                "unlogged-transactions",
                "Money moved without a record",
                "/app-splash/transactions?status=confirmed_but_not_logged",
                "the gateway confirmed but the ledger row couldn't be written.",
            ),
            (
                TransactionStatus::Queued,
                "queued-transactions",
                "Transactions to review",
                "/app-splash/transactions?status=queued",
                "waiting on an administrator.",
            ),
        ] {
            let query = Transaction::query().filter(Transaction::status.eq(status));
            let count = query.clone().count().await?;
            if count > 0 {
                items.push(Pending {
                    key,
                    label,
                    message: format!("{}: {message}", plural(count, "transaction", "transactions")),
                    href,
                    since: query
                        .oldest(Transaction::created_at)
                        .value(Transaction::created_at)
                        .await?,
                });
            }
        }
    }

    if reaches("finance.payments") {
        let query = PaymentWebhook::query().filter(PaymentWebhook::status.eq(WebhookStatus::Failed));
        let count = query.clone().count().await?;
        if count > 0 {
            items.push(Pending {
                key: "failed-webhooks",
                label: "Payment webhooks that failed",
                message: format!(
                    "{} the queue gave up on. Retry them from Payments.",
                    plural(count, "webhook", "webhooks")
                ),
                href: "/app-splash/payments?status=failed",
                since: query
                    .oldest(PaymentWebhook::created_at)
                    .value(PaymentWebhook::created_at)
                    .await?,
            });
        }
    }

    if reaches("website.enquiries") {
        let query = Enquiry::query().filter(Enquiry::status.eq(EnquiryStatus::New));
        let count = query.clone().count().await?;
        if count > 0 {
            items.push(Pending {
                key: "new-enquiries",
                label: "Enquiries to answer",
                message: format!(
                    "{} from the contact form nobody has picked up.",
                    plural(count, "enquiry", "enquiries")
                ),
                href: "/app-splash/enquiries?status=new",
                since: query.oldest(Enquiry::created_at).value(Enquiry::created_at).await?,
            });
        }
    }

    items.sort_by_key(|item| item.since);

    Ok(items)
}

fn plural(count: u64, one: &str, many: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        _ => format!("{count} {many}"),
    }
}

pub fn stranded_admins() -> laravel::db::Builder<User> {
    User::query()
        .filter(User::user_type.eq(UserType::Admin) & User::is_live())
        .filter(!User::roles.exists_where(Role::is_active.eq(true)))
}
