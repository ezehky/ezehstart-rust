//! Gateway payments, from opening a checkout to the ledger row being settled.
//!
//! The drivers in `actions::gateways` only translate; this decides. Every route to a settled
//! payment (the customer's return, a webhook, the reconcile sweep) comes through `verify`, so
//! the rules are written once:
//!
//! - Nothing the browser carries back is believed. The vendor is asked.
//! - The amount and currency the vendor reports must match what was asked for, or the row is
//!   held for review instead of credited.
//! - A row is settled once. A second answer about it is a no-op.

use laravel::db::Json;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::validation::invalid;
use serde_json::{Map, Value, json};

use crate::actions::gateways::{self, Checkout, Outcome, SubaccountDetails};
use crate::actions::ledger::{self, NewTransaction};
use crate::actions::{currencies, refunds, subaccounts, subscriptions};
use crate::events::{PaymentFailed, PaymentNeedsReview, PaymentSucceeded};
use crate::models::{
    ActivityAction, ActivityLog, ChargeType, PaymentSubaccount, PaymentVendor, PaymentWebhook, SiteConfig, Transaction,
    TransactionGateway, TransactionGroup, TransactionMeta, TransactionStatus, TransactionVia, TransactionWallet, User,
    WebhookStatus, WebhookTopic,
};

/// How long a checkout may sit unpaid before the sweep asks about it, and before it is given up.
const RECONCILE_AFTER_MINUTES: i64 = 15;
const ABANDON_AFTER_HOURS: i64 = 24;

pub struct Started {
    pub transaction: Transaction,
    pub url: String,
}

/// Write a processing row and open a checkout for it. A purchase passes its own group, a
/// Direct type and the None wallet; the processing fee goes on top of it as its own charge
/// row. A deposit is left alone: its amount is what lands in the wallet, and a balance is a
/// sum of amounts.
///
/// `subaccount` splits the payment with a payee: the vendor settles the payee's share to it and
/// the rest to the site. It is checked before anything is written, and a wallet deposit is
/// never split, since the whole amount has to land in the wallet.
pub async fn checkout(
    user: &User,
    vendor: PaymentVendor,
    mut entry: NewTransaction,
    subaccount: Option<&PaymentSubaccount>,
) -> laravel::Result<Outcome<Started>> {
    if !gateways::is_available(vendor) {
        return Ok(Err("That payment method is not available right now.".into()));
    }

    if let Some(subaccount) = subaccount {
        if let Some(reason) = subaccounts::usable_with(subaccount, vendor).await? {
            return Ok(Err(reason));
        }

        if entry.wallet == TransactionWallet::Balance {
            return Ok(Err("A wallet deposit cannot be split with a subaccount.".into()));
        }
    }
    let split = subaccount.map(SubaccountDetails::from);

    if entry.amount == 0 {
        return Ok(Err("The amount must be more than zero.".into()));
    }

    if entry.wallet != TransactionWallet::Balance {
        let fee = fee_for(vendor, entry.amount).await?;

        if fee > 0 {
            entry.amount += fee;
            entry.charges.push((ChargeType::Fee, fee));
        }
    }

    entry.user_id = user.id;
    entry.via = TransactionVia::PaymentGateway;
    entry.status = TransactionStatus::Processing;

    let currency = currencies::default_code().await?;
    let expires_in_minutes = gateways::keys().checkout_expiry_minutes.max(5);

    let (transaction, mut gateway) = laravel::db::transaction(async |_| {
        let transaction = ledger::record(&entry).await?;
        let gateway = create!(TransactionGateway {
            transaction_id: transaction.id,
            vendor,
            currency: Some(currency.clone()),
            expires_at: Some(laravel::now().plus(i64::from(expires_in_minutes).minutes()).timestamp()),
            payment_subaccount_id: subaccount.map(|subaccount| subaccount.id),
        })
        .await?;

        Ok((transaction, gateway))
    })
    .await?;

    // The vendor is called after the commit: an HTTP call must never hold the write lock...
    let opened = gateways::initialize(
        vendor,
        &Checkout {
            reference: &transaction.reference,
            description: &transaction.description,
            email: &user.email,
            name: &user.name,
            amount: transaction.amount,
            currency: &currency,
            callback_url: callback_url(vendor, &transaction.reference, false),
            cancel_url: callback_url(vendor, &transaction.reference, true),
            expires_in_minutes,
            plan: None,
            split: split.as_ref(),
        },
    )
    .await;

    match opened {
        Ok(opened) => {
            update!(gateway {
                gateway_url: Some(opened.url.clone()),
                gateway_id: opened.gateway_id.or(gateway.gateway_id.clone()),
            })
            .await?;

            Ok(Ok(Started {
                transaction,
                url: opened.url,
            }))
        }
        // Refused before any money could move, so it is closed now rather than left for the sweep...
        Err(reason) => {
            update!(gateway {
                failure_reason: Some(limit(&reason, 250))
            })
            .await?;

            if ledger::claim(transaction.id, TransactionStatus::Failed)
                .await?
                .is_some()
            {
                PaymentFailed {
                    transaction_id: transaction.id,
                    reason: Some(reason.clone()),
                }
                .dispatch()
                .await?;
            }

            Ok(Err(reason))
        }
    }
}

pub async fn fee_for(vendor: PaymentVendor, amount: u64) -> laravel::Result<u64> {
    let config = SiteConfig::load().await?;

    Ok(config
        .payments
        .fees
        .get(vendor.key())
        .map_or(0, |terms| terms.fee_for(amount)))
}

pub fn callback_url(vendor: PaymentVendor, reference: &str, cancelled: bool) -> String {
    let path = format!("/payments/{}/callback/{reference}", vendor.key());

    laravel::url::to(&if cancelled { format!("{path}?cancelled=1") } else { path })
}

/// Already confirmed or refunded, or held for a person after money landed on a closed row:
/// nothing the vendor could say should change it.
fn is_decided(status: TransactionStatus) -> bool {
    matches!(
        status,
        TransactionStatus::Confirmed | TransactionStatus::Refunded | TransactionStatus::ConfirmedButNotLogged
    )
}

/// Ask the vendor about a gateway row and settle it if the answer is final. Returns the row
/// as it now stands, or why the vendor couldn't be asked. Safe to call any number of times,
/// from anywhere, at once.
pub async fn verify(transaction: &Transaction) -> laravel::Result<Outcome<Transaction>> {
    if transaction.transaction_group == TransactionGroup::Refund {
        return refunds::verify(transaction).await;
    }

    let Some(gateway) = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(transaction.id)).await?
    else {
        return Ok(Err("This is not a gateway payment.".into()));
    };

    if gateway.vendor.is_manual() {
        return Ok(Err("This is not a gateway payment.".into()));
    }

    if is_decided(transaction.status) {
        return Ok(Ok(transaction.clone()));
    }

    if !gateways::is_configured(gateway.vendor) {
        return Ok(Err(format!("{} is not configured.", gateway.vendor.label())));
    }

    let result = match gateways::verify(
        gateway.vendor,
        &transaction.reference,
        gateway.gateway_id.as_deref(),
        subscriptions::subscription_of(transaction).is_some(),
    )
    .await
    {
        Ok(result) => result,
        Err(reason) => return Ok(Err(reason)),
    };

    let current = Transaction::find_or_fail(transaction.id).await?;

    if is_decided(current.status) {
        return Ok(Ok(current));
    }

    let mut gateway = gateway;
    update!(gateway {
        verified_at: Some(laravel::now().timestamp()),
        channel: result.channel.clone().or(gateway.channel.clone()),
        gateway_request_id: result.payment_id.clone().or(gateway.gateway_request_id.clone()),
    })
    .await?;

    remember(current.id, "gateway", redact(result.raw.clone())).await?;
    let started = (result.subscription_id.clone(), result.customer_id.clone());

    match result.status {
        TransactionStatus::Confirmed => {
            confirm(&current, &mut gateway, result.amount, result.currency.as_deref()).await?
        }
        TransactionStatus::Failed | TransactionStatus::Cancelled => {
            close(&current, &mut gateway, result.status, result.message).await?
        }
        _ => {}
    }

    let current = Transaction::find_or_fail(transaction.id).await?;

    if current.status == TransactionStatus::Confirmed
        && let Some(subscription_id) = subscriptions::subscription_of(&current)
    {
        subscriptions::activate(subscription_id, started.0, started.1).await?;
    }

    Ok(Ok(current))
}

async fn confirm(
    transaction: &Transaction,
    gateway: &mut TransactionGateway,
    received: Option<u64>,
    currency: Option<&str>,
) -> laravel::Result<()> {
    let expected = transaction.amount;
    let asked_in = gateway.currency.clone().unwrap_or_default();
    let reason = match (received, currency) {
        // Paid after the row was closed: the customer came back to an expired checkout, or a
        // cancel raced the payment. The money is real, the row says otherwise...
        _ if transaction.status.is_settled() => Some(format!(
            "Paid after the checkout had been closed as {}.",
            transaction.status.label().to_lowercase()
        )),
        (None, _) => Some("The provider confirmed the payment without an amount.".to_owned()),
        (Some(received), _) if received < expected => Some(format!(
            "Paid {asked_in} {} against {asked_in} {} requested.",
            ledger::money(received as i64),
            ledger::money(expected as i64)
        )),
        (_, Some(currency)) if !asked_in.is_empty() && !currency.eq_ignore_ascii_case(&asked_in) => {
            Some(format!("Paid in {currency} against {asked_in} requested."))
        }
        _ => None,
    };

    if let Some(reason) = reason {
        let is_new = gateway.failure_reason.as_deref() != Some(reason.as_str());

        update!(gateway {
            failure_reason: Some(limit(&reason, 250))
        })
        .await?;

        if transaction.status.is_settled() {
            update!(Transaction::query()
                .filter(Transaction::id.eq(transaction.id))
                .filter(Transaction::status.eq(transaction.status)) {
                status: TransactionStatus::ConfirmedButNotLogged,
            })
            .await?;
        }

        if is_new {
            PaymentNeedsReview {
                transaction_id: transaction.id,
                reason,
            }
            .dispatch()
            .await?;
        }

        return Ok(());
    }

    update!(gateway {
        failure_reason: None::<String>,
        paid_at: Some(gateway.paid_at.unwrap_or_else(|| laravel::now().timestamp())),
    })
    .await?;

    if ledger::claim(transaction.id, TransactionStatus::Confirmed)
        .await?
        .is_some()
    {
        PaymentSucceeded {
            transaction_id: transaction.id,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

async fn close(
    transaction: &Transaction,
    gateway: &mut TransactionGateway,
    status: TransactionStatus,
    reason: Option<String>,
) -> laravel::Result<()> {
    if let Some(reason) = &reason {
        update!(gateway {
            failure_reason: Some(limit(reason, 250))
        })
        .await?;
    }

    if !transaction.status.is_settled() && ledger::claim(transaction.id, status).await?.is_some() {
        if let Some(subscription_id) = subscriptions::subscription_of(transaction) {
            subscriptions::checkout_closed(subscription_id).await?;
        }

        PaymentFailed {
            transaction_id: transaction.id,
            reason,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

/// What the vendor said, kept on the row's meta with credentials stripped, so support can see
/// it later.
pub async fn remember(transaction_id: u64, key: &str, value: Value) -> laravel::Result<()> {
    match TransactionMeta::first_where(TransactionMeta::transaction_id.eq(transaction_id)).await? {
        Some(mut meta) => {
            let mut content = meta.content.0.clone();
            if !content.is_object() {
                content = json!({});
            }
            content[key] = value;

            update!(meta { content: Json(content) }).await?;
        }
        None => {
            create!(TransactionMeta {
                transaction_id,
                content: Json(json!({ key: value })),
            })
            .await?;
        }
    }

    Ok(())
}

const REDACTED_KEYS: [&str; 12] = [
    "authorization",
    "secret",
    "token",
    "password",
    "signature",
    "card",
    "cvv",
    "pin",
    "bin",
    "last4",
    "account_number",
    "client_secret",
];

/// Every credential and card field replaced before a vendor payload is written anywhere.
pub fn redact(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| {
                    let lower = key.to_lowercase();
                    if REDACTED_KEYS.iter().any(|secret| lower.contains(secret)) {
                        (key, Value::String("[redacted]".into()))
                    } else {
                        (key, redact(value))
                    }
                })
                .collect::<Map<_, _>>(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(redact).collect()),
        other => other,
    }
}

/// Store a verified webhook and queue it. None when this exact delivery is already on file:
/// the vendor retried something already accepted.
pub async fn receive_webhook(
    vendor: PaymentVendor,
    body: &[u8],
    payload: Value,
) -> laravel::Result<Option<PaymentWebhook>> {
    let parsed = gateways::parse_webhook(vendor, body, &payload);
    let event_key = limit(&parsed.event_key, 185);
    let duplicate = PaymentWebhook::query()
        .filter(PaymentWebhook::vendor.eq(vendor))
        .filter(PaymentWebhook::event_key.eq(&event_key));

    if duplicate.clone().exists().await? {
        return Ok(None);
    }

    let created = create!(PaymentWebhook {
        vendor,
        event_key: event_key.clone(),
        event_name: parsed.event_name.map(|name| limit(&name, 185)),
        topic: parsed.topic,
        reference: parsed.reference.map(|reference| limit(&reference, 195)),
        payload: Json(redact(payload)),
    })
    .await;

    let webhook = match created {
        Ok(webhook) => webhook,
        // Two deliveries of the same event racing: the unique index refused the second...
        Err(_) if duplicate.exists().await? => return Ok(None),
        Err(error) => return Err(error),
    };

    ProcessPaymentWebhook { webhook_id: webhook.id }.dispatch().await?;

    Ok(Some(webhook))
}

/// Work one stored webhook. Errs when the vendor couldn't be asked, so the queue retries it
/// with backoff; everything else ends in a status.
pub async fn process_webhook(webhook_id: u64) -> laravel::Result<()> {
    let mut webhook = PaymentWebhook::find_or_fail(webhook_id).await?;
    let attempts = webhook.attempts + 1;
    update!(webhook { attempts }).await?;

    if !webhook.status.is_retryable() {
        return Ok(());
    }

    let outcome = match webhook.topic {
        WebhookTopic::Charge => handle_charge(&webhook).await?,
        WebhookTopic::Refund => refunds::handle_webhook(&webhook).await?,
        WebhookTopic::Subscription => subscriptions::handle_webhook(&webhook).await?,
        WebhookTopic::Other => Some("No handler for this event.".to_owned()),
    };

    update!(webhook {
        status: if outcome.is_none() {
            WebhookStatus::Processed
        } else {
            WebhookStatus::Ignored
        },
        last_error: outcome,
        processed_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

/// None when the webhook was acted on; otherwise why not.
async fn handle_charge(webhook: &PaymentWebhook) -> laravel::Result<Option<String>> {
    // A renewal charge carries the vendor's own reference, not one of ours...
    let Some(transaction) = find_for_webhook(webhook).await? else {
        return Ok(subscriptions::handle_webhook(webhook)
            .await?
            .map(|_| "No transaction matches this webhook.".into()));
    };

    match verify(&transaction).await? {
        Ok(_) => Ok(None),
        Err(reason) => Err(laravel::Error::msg(reason)),
    }
}

/// The row a webhook is about: by our reference where the vendor echoed it, otherwise by the
/// vendor's own id. Never across vendors: a Stripe webhook can't settle a Paystack row.
pub async fn find_for_webhook(webhook: &PaymentWebhook) -> laravel::Result<Option<Transaction>> {
    let Some(reference) = webhook.reference.as_deref().filter(|reference| !reference.is_empty()) else {
        return Ok(None);
    };

    let transaction = match Transaction::first_where(Transaction::reference.eq(reference)).await? {
        Some(transaction) => Some(transaction),
        None => match TransactionGateway::query()
            .filter(TransactionGateway::vendor.eq(webhook.vendor))
            .filter(TransactionGateway::gateway_id.eq(reference) | TransactionGateway::gateway_request_id.eq(reference))
            .first()
            .await?
        {
            Some(gateway) => Transaction::find(gateway.transaction_id).await?,
            None => None,
        },
    };

    let Some(transaction) = transaction else {
        return Ok(None);
    };

    let same_vendor = TransactionGateway::query()
        .filter(TransactionGateway::transaction_id.eq(transaction.id))
        .filter(TransactionGateway::vendor.eq(webhook.vendor))
        .exists()
        .await?;

    Ok(same_vendor.then_some(transaction))
}

pub async fn fail_webhook(webhook_id: u64, error: &str) -> laravel::Result<()> {
    if let Some(mut webhook) = PaymentWebhook::find(webhook_id).await? {
        update!(webhook {
            status: WebhookStatus::Failed,
            last_error: Some(limit(error, 1000)),
        })
        .await?;
    }

    tracing::error!(webhook = webhook_id, %error, "payment webhook gave up");

    Ok(())
}

pub async fn retry_webhook(admin: &User, mut webhook: PaymentWebhook, request: &Request) -> laravel::Result<()> {
    if !webhook.status.is_retryable() {
        invalid!(webhook => "Only a pending or failed webhook can be retried.");
    }

    update!(webhook {
        status: WebhookStatus::Pending,
        last_error: None::<String>,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::WebhookRetry,
        format!(
            "Retried {} webhook #{} ({}).",
            webhook.vendor.label(),
            webhook.id,
            webhook.event_name.as_deref().unwrap_or("unnamed")
        ),
    )
    .by(admin)
    .from(request)
    .save()
    .await?;

    ProcessPaymentWebhook { webhook_id: webhook.id }.dispatch().await?;

    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reconciled {
    pub checked: u32,
    pub confirmed: u32,
    pub closed: u32,
    pub abandoned: u32,
    pub errors: u32,
}

/// Ask the vendor about every checkout still processing after the window, and close the ones
/// it still reports unpaid long after they expired. The safety net for a webhook that never
/// came. A row held for review is waiting on a person, not the vendor, so it is left alone.
pub async fn reconcile(dry_run: bool) -> laravel::Result<Reconciled> {
    let now = laravel::now();
    let cutoff = now.minus(RECONCILE_AFTER_MINUTES.minutes()).timestamp();
    let abandon_before = now.minus(ABANDON_AFTER_HOURS.hours()).timestamp();
    let mut counts = Reconciled::default();

    let candidates = Transaction::query()
        .filter(Transaction::via.eq(TransactionVia::PaymentGateway))
        .filter(Transaction::status.eq(TransactionStatus::Processing))
        .filter(Transaction::created_at.le(cutoff))
        .filter(Transaction::gateway.exists_where(
            TransactionGateway::vendor.ne(PaymentVendor::Manual) & TransactionGateway::failure_reason.is_null(),
        ))
        .order_by(Transaction::id)
        .get()
        .await?;

    for transaction in candidates {
        counts.checked += 1;

        if dry_run {
            continue;
        }

        let current = match verify(&transaction).await? {
            Ok(current) => current,
            Err(reason) => {
                counts.errors += 1;
                tracing::warn!(transaction = transaction.id, %reason, "reconcile could not verify a payment");
                continue;
            }
        };

        match current.status {
            TransactionStatus::Confirmed => counts.confirmed += 1,
            TransactionStatus::Failed | TransactionStatus::Cancelled => counts.closed += 1,
            // A refund still on its way is the vendor's to finish; only an unpaid checkout is given up on...
            TransactionStatus::Processing if current.transaction_group != TransactionGroup::Refund => {
                let mut gateway = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(current.id))
                    .await?
                    .expect("filtered on having a gateway");
                let expired_at = gateway.expires_at.unwrap_or(current.created_at);

                if gateway.failure_reason.is_none() && expired_at <= abandon_before {
                    close(
                        &current,
                        &mut gateway,
                        TransactionStatus::Cancelled,
                        Some("The checkout was never completed.".into()),
                    )
                    .await?;
                    counts.abandoned += 1;
                }
            }
            _ => {}
        }
    }

    Ok(counts)
}

fn limit(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Off the request cycle: the vendor got its 200 the moment the row was written. A vendor that
/// couldn't be reached errs, and the queue tries again with a widening gap; when it gives up,
/// the row is marked failed and can be retried from the Payments screen.
#[derive(Queueable)]
pub struct ProcessPaymentWebhook {
    pub webhook_id: u64,
}

#[job(
    tries = 5,
    backoff = [30.seconds(), 2.minutes(), 10.minutes(), 30.minutes(), 1.hours()],
    unique_for = 3.hours(),
)]
impl ProcessPaymentWebhook {
    fn unique_id(&self) -> u64 {
        self.webhook_id
    }

    async fn handle(self) -> laravel::Result<()> {
        process_webhook(self.webhook_id).await
    }

    async fn failed(self, error: &laravel::Error) -> laravel::Result<()> {
        fail_webhook(self.webhook_id, &error.to_string()).await
    }
}
