//! Refunds: a refund is its own ledger row pointing at the payment it returns, sent through
//! the vendor that took the money, or recorded by hand for a bank transfer.

use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::gateways::{self, Outcome, Refund};
use crate::actions::ledger::{self, NewTransaction};
use crate::actions::{currencies, payments};
use crate::events::{PaymentNeedsReview, RefundFailed, RefundProcessed};
use crate::models::{
    ActivityAction, ActivityLog, PaymentVendor, PaymentWebhook, Transaction, TransactionGateway, TransactionGroup,
    TransactionStatus, TransactionType, TransactionVia, TransactionWallet, User,
};

/// What a refund's `transactionable` names: the payment it returns.
pub const REFUNDS: &str = "transaction";

fn refunds_of(payment_id: u64) -> laravel::db::Builder<Transaction> {
    Transaction::query()
        .filter(Transaction::transaction_group.eq(TransactionGroup::Refund))
        .filter(Transaction::transactionable_type.eq(REFUNDS))
        .filter(Transaction::transactionable_id.eq(payment_id))
}

/// What is left to send back. A refund still on its way counts against it the moment it is
/// written, so two administrators refunding at once can't return more than came in.
pub async fn refundable_amount(payment: &Transaction) -> laravel::Result<u64> {
    let committed: Option<i64> = refunds_of(payment.id)
        .filter(Transaction::status.is_in([
            TransactionStatus::Confirmed,
            TransactionStatus::Processing,
            TransactionStatus::Queued,
        ]))
        .sum(Transaction::amount)
        .await?;

    Ok(payment.amount.saturating_sub(committed.unwrap_or(0).max(0) as u64))
}

/// Money paid in from outside, confirmed, with something left to return.
pub async fn is_refundable(payment: &Transaction) -> laravel::Result<bool> {
    Ok(payment.status == TransactionStatus::Confirmed
        && payment.transaction_group != TransactionGroup::Refund
        && matches!(
            payment.via,
            TransactionVia::PaymentGateway | TransactionVia::BankTransfer
        )
        && refundable_amount(payment).await? > 0)
}

pub async fn blocked_reason(payment: &Transaction, amount: u64) -> laravel::Result<Option<String>> {
    let refundable = refundable_amount(payment).await?;

    let reason = if payment.status != TransactionStatus::Confirmed {
        Some("Only a confirmed payment can be refunded.".to_owned())
    } else if payment.transaction_group == TransactionGroup::Refund {
        Some("A refund cannot itself be refunded.".to_owned())
    } else if !matches!(
        payment.via,
        TransactionVia::PaymentGateway | TransactionVia::BankTransfer
    ) {
        Some(
            "Only money paid in through a gateway or a bank transfer can be refunded. Use an adjustment instead."
                .to_owned(),
        )
    } else if refundable == 0 {
        Some("This payment has already been refunded in full.".to_owned())
    } else if amount == 0 {
        Some("The refund must be more than zero.".to_owned())
    } else if amount > refundable {
        Some(format!(
            "That is more than is left to refund ({}).",
            ledger::money(refundable as i64)
        ))
    // A deposit's refund comes out of the balance it went into. If the member has already
    // spent it, sending it back as well would pay them twice...
    } else if payment.transaction_wallet == TransactionWallet::Balance
        && ledger::balance_for(payment.user_id).await? < amount as i64
    {
        Some(
            "The account balance is lower than the refund. The member has already spent part of this deposit."
                .to_owned(),
        )
    } else {
        None
    };

    if reason.is_some() {
        return Ok(reason);
    }

    let vendor = vendor_of(payment.id).await?;

    Ok((!vendor.is_manual() && !gateways::is_configured(vendor))
        .then(|| format!("{} is not configured, so the refund cannot be sent.", vendor.label())))
}

async fn vendor_of(transaction_id: u64) -> laravel::Result<PaymentVendor> {
    Ok(
        TransactionGateway::first_where(TransactionGateway::transaction_id.eq(transaction_id))
            .await?
            .map(|gateway| gateway.vendor)
            .unwrap_or_default(),
    )
}

pub async fn refund(
    admin: &User,
    payment: &Transaction,
    amount: u64,
    reason: &str,
    request: &Request,
) -> laravel::Result<Outcome<Transaction>> {
    let written = laravel::db::transaction_with_attempts(3, async |_| {
        let payment = Transaction::find_or_fail(payment.id).await?;

        if let Some(blocked) = blocked_reason(&payment, amount).await? {
            return Ok(Err(blocked));
        }

        let original = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(payment.id)).await?;
        let vendor = original.as_ref().map(|gateway| gateway.vendor).unwrap_or_default();
        let to_balance = payment.transaction_wallet == TransactionWallet::Balance;

        let refund = ledger::record(&NewTransaction {
            transaction_type: if to_balance {
                TransactionType::Debit
            } else {
                TransactionType::Direct
            },
            wallet: payment.transaction_wallet,
            via: payment.via,
            status: TransactionStatus::Processing,
            transactionable: Some((REFUNDS.to_owned(), payment.id)),
            meta: Some(json!({ "reason": reason, "refunded_by": admin.id })),
            ..NewTransaction::debit(
                payment.user_id,
                TransactionGroup::Refund,
                amount,
                format!("Refund of {}", payment.reference),
            )
        })
        .await?;

        let currency = match original.as_ref().and_then(|gateway| gateway.currency.clone()) {
            Some(currency) => currency,
            None => currencies::default_code().await?,
        };

        create!(TransactionGateway {
            transaction_id: refund.id,
            vendor,
            currency: Some(currency),
        })
        .await?;

        Ok(Ok(refund))
    })
    .await?;

    let refund = match written {
        Ok(refund) => refund,
        Err(blocked) => return Ok(Err(blocked)),
    };

    ActivityLog::entry(
        ActivityAction::TransactionRefund,
        format!(
            "Refunded {} of {} as {}: {reason}",
            ledger::money(amount as i64),
            payment.reference,
            refund.reference
        ),
    )
    .by(admin)
    .from(request)
    .on("transaction", refund.id)
    .save()
    .await?;

    let mut gateway = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(refund.id))
        .await?
        .expect("written with the refund");

    // Paid in by hand, paid back by hand: the administrator recording it is the confirmation...
    if gateway.vendor.is_manual() {
        apply(
            &refund,
            &mut gateway,
            TransactionStatus::Confirmed,
            Some("Paid back by bank transfer.".into()),
        )
        .await?;

        return Ok(Ok(Transaction::find_or_fail(refund.id).await?));
    }

    let original = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(payment.id)).await?;
    let currency = gateway.currency.clone().unwrap_or_default();
    let sent = gateways::refund(
        gateway.vendor,
        &Refund {
            payment_reference: &payment.reference,
            payment_id: original
                .as_ref()
                .and_then(|original| original.gateway_request_id.as_deref()),
            checkout_id: original.as_ref().and_then(|original| original.gateway_id.as_deref()),
            refund_reference: &refund.reference,
            amount,
            currency: &currency,
            reason,
        },
    )
    .await;

    match sent {
        Err(message) => {
            apply(&refund, &mut gateway, TransactionStatus::Failed, Some(message.clone())).await?;

            Ok(Err(message))
        }
        Ok(result) => {
            update!(gateway {
                gateway_id: result.refund_id.clone().or(gateway.gateway_id.clone()),
            })
            .await?;
            payments::remember(refund.id, "gateway", payments::redact(result.raw)).await?;
            apply(&refund, &mut gateway, result.status, result.message).await?;

            Ok(Ok(Transaction::find_or_fail(refund.id).await?))
        }
    }
}

/// Ask the vendor how a refund stands, through its refund API rather than its payment API.
pub async fn verify(refund: &Transaction) -> laravel::Result<Outcome<Transaction>> {
    let Some(mut gateway) = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(refund.id)).await?
    else {
        return Ok(Err("This is not a refund.".into()));
    };

    if refund.status.is_settled() || gateway.vendor.is_manual() {
        return Ok(Ok(refund.clone()));
    }

    if !gateways::is_configured(gateway.vendor) {
        return Ok(Err(format!("{} is not configured.", gateway.vendor.label())));
    }

    let result = match gateways::refund_status(gateway.vendor, gateway.gateway_id.as_deref(), &refund.reference).await {
        Ok(result) => result,
        Err(reason) => return Ok(Err(reason)),
    };

    update!(gateway {
        gateway_id: gateway.gateway_id.clone().or(result.refund_id.clone()),
        verified_at: Some(laravel::now().timestamp()),
    })
    .await?;
    apply(refund, &mut gateway, result.status, result.message).await?;

    Ok(Ok(Transaction::find_or_fail(refund.id).await?))
}

/// None when acted on. Some vendors name the refund itself; the rest name the payment, and
/// every refund still on its way against it is asked about.
pub async fn handle_webhook(webhook: &PaymentWebhook) -> laravel::Result<Option<String>> {
    let Some(found) = payments::find_for_webhook(webhook).await? else {
        return Ok(Some("No transaction matches this webhook.".into()));
    };

    let pending = if found.transaction_group == TransactionGroup::Refund {
        vec![found.clone()]
    } else {
        refunds_of(found.id)
            .filter(Transaction::status.eq(TransactionStatus::Processing))
            .get()
            .await?
    };

    if pending.is_empty() {
        // Refunded from the vendor's own dashboard, most likely: the money is gone and the
        // balance doesn't know, which is a person's decision...
        if found.transaction_group != TransactionGroup::Refund && !refunds_of(found.id).exists().await? {
            PaymentNeedsReview {
                transaction_id: found.id,
                reason: format!(
                    "{} reports a refund that was not made through this site.",
                    webhook.vendor.label()
                ),
            }
            .dispatch()
            .await?;
        }

        return Ok(Some("No refund is waiting on this webhook.".into()));
    }

    for refund in pending {
        if let Err(reason) = verify(&refund).await? {
            return Err(laravel::Error::msg(reason));
        }
    }

    Ok(None)
}

async fn apply(
    refund: &Transaction,
    gateway: &mut TransactionGateway,
    status: TransactionStatus,
    message: Option<String>,
) -> laravel::Result<()> {
    match status {
        TransactionStatus::Confirmed => {
            update!(gateway {
                failure_reason: None::<String>,
                paid_at: Some(gateway.paid_at.unwrap_or_else(|| laravel::now().timestamp())),
            })
            .await?;

            if ledger::claim(refund.id, TransactionStatus::Confirmed).await?.is_some() {
                RefundProcessed {
                    transaction_id: refund.id,
                }
                .dispatch()
                .await?;
            }
        }
        TransactionStatus::Failed | TransactionStatus::Cancelled => {
            update!(gateway {
                failure_reason: message
                    .as_deref()
                    .map(|message| message.chars().take(250).collect::<String>()),
            })
            .await?;

            if ledger::claim(refund.id, TransactionStatus::Failed).await?.is_some() {
                RefundFailed {
                    transaction_id: refund.id,
                    reason: message,
                }
                .dispatch()
                .await?;
            }
        }
        _ => {}
    }

    Ok(())
}
