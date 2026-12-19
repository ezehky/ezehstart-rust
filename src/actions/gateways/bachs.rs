//! Bachs hosted checkout: cards, bank transfer, mobile money and stablecoins in one session.
//! Amounts go out as decimal strings in major units, priced ad hoc so nothing is created on
//! Bachs first. The session id is the gateway id, and the payment it collected is what a refund
//! is made against. An sk_live_ key talks to the live API, anything else to the sandbox.

use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, Verification, body_key, error_message, keys,
    major_text, minor_from, take, text, unreachable,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

const SIGNATURE_TOLERANCE_SECONDS: i64 = 300;

fn api() -> PendingRequest {
    let secret = keys().bachs_secret.unwrap_or_default();
    let base = if secret.starts_with("sk_live_") {
        "https://api.bachs.io/v1"
    } else {
        "https://sandbox-api.bachs.io/v1"
    };

    client::base_url(base).token(secret).accept_json()
}

async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request
        .await
        .map_err(|error| unreachable(PaymentVendor::Bachs, error))?;

    if response.successful() {
        Ok(response.json().unwrap_or_default())
    } else {
        Err(error_message(&response))
    }
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    let data = send(api().post("/checkout-sessions").json(json!({
        "pricing": { "currency": checkout.currency, "amount": major_text(checkout.amount) },
        "customer": { "email": checkout.email, "name": checkout.name },
        "reference": checkout.reference,
        "success_url": checkout.callback_url,
        "cancel_url": checkout.cancel_url,
        "expires_in_minutes": checkout.expires_in_minutes.min(1440),
        "metadata": {
            "transaction_reference": checkout.reference,
            "description": take(checkout.description, 200),
        },
    })))
    .await?;

    match data["checkout_url"].as_str() {
        Some(url) if !url.is_empty() => Ok(Opened {
            url: url.to_owned(),
            gateway_id: text(&data["checkout_id"]),
        }),
        _ => Err("The payment provider did not return a checkout link.".into()),
    }
}

/// A failed attempt leaves the session open for another try, so only an expired or cancelled
/// session is final without a payment. Underpaid still moved money: it's reported with what
/// arrived and held as short.
pub async fn verify(session_id: Option<&str>) -> Outcome<Verification> {
    let Some(session_id) = session_id else {
        return Err("Bachs has no checkout on record for this payment.".into());
    };

    let data = send(
        api()
            .get("/checkout-sessions/{id}")
            .url_parameters([("id", session_id)]),
    )
    .await?;
    let charge = &data["charge"];
    let charge_status = charge["status"].as_str().unwrap_or_default();
    let status = if matches!(charge_status, "succeeded" | "accepted" | "overpaid" | "underpaid") {
        TransactionStatus::Confirmed
    } else if matches!(data["status"].as_str(), Some("expired" | "cancelled")) {
        TransactionStatus::Cancelled
    } else {
        TransactionStatus::Processing
    };
    let paid = if charge["amount_paid"].is_null() {
        &charge["amount"]
    } else {
        &charge["amount_paid"]
    };

    Ok(Verification {
        amount: (status == TransactionStatus::Confirmed)
            .then(|| minor_from(paid))
            .flatten(),
        status,
        currency: text(&charge["currency"])
            .or_else(|| text(&data["currency"]))
            .map(|currency| currency.to_uppercase()),
        payment_id: text(&charge["payment_id"]),
        channel: text(&charge["payment_method"]).or_else(|| text(&data["payment_method"])),
        message: if charge_status.is_empty() {
            text(&data["status"])
        } else {
            Some(charge_status.to_owned())
        },
        subscription_id: None,
        customer_id: None,
        raw: data.clone(),
    })
}

fn from_refund(data: Value) -> RefundResult {
    RefundResult {
        status: match data["status"].as_str().unwrap_or_default() {
            "success" | "paid" => TransactionStatus::Confirmed,
            "failed" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["refund_id"]),
        message: text(&data["status"]),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let Some(charge_id) = refund.payment_id else {
        return Err("Bachs has not reported the payment this refund is against.".into());
    };

    let data = send(api().post("/refunds").json(json!({
        "charge_id": charge_id,
        "reference": refund.refund_reference,
        "amount": major_text(refund.amount),
        "reason": take(refund.reason, 495),
        // A retry of the same refund answers with the one already made...
        "idempotency_key": refund.refund_reference,
    })))
    .await?;

    Ok(from_refund(data))
}

pub async fn refund_status(refund_id: Option<&str>) -> Outcome<RefundResult> {
    let Some(refund_id) = refund_id else {
        return Err("Bachs has not reported an id for this refund yet.".into());
    };

    let data = send(api().get("/refunds/{id}").url_parameters([("id", refund_id)])).await?;

    Ok(from_refund(data))
}

/// An HMAC-SHA256 of "{timestamp}.{raw body}" under the endpoint's secret. The V2 header carries
/// the timestamp beside one signature, or two while a secret rotates; the older pair of headers
/// is still accepted.
pub fn verify_webhook(body: &[u8], request: &Request) -> bool {
    let secret = keys().bachs_webhook_secret.unwrap_or_default();
    if secret.is_empty() {
        return false;
    }

    let mut timestamp = request.header("x-bachs-timestamp").map(str::to_owned);
    let mut signatures: Vec<String> = request
        .header("x-bachs-signature")
        .filter(|signature| !signature.is_empty())
        .map(str::to_owned)
        .into_iter()
        .collect();

    for part in request.header("x-bachs-signature-v2").unwrap_or_default().split(',') {
        match part.trim().split_once('=') {
            Some(("t", value)) => timestamp = Some(value.to_owned()),
            Some(("v1", value)) => signatures.push(value.to_owned()),
            _ => {}
        }
    }

    let Some(timestamp) = timestamp.and_then(|timestamp| timestamp.parse::<i64>().ok()) else {
        return false;
    };
    if signatures.is_empty() || (laravel::now().timestamp().as_second() - timestamp).abs() > SIGNATURE_TOLERANCE_SECONDS
    {
        return false;
    }

    let mut signed = format!("{timestamp}.").into_bytes();
    signed.extend_from_slice(body);

    signatures
        .iter()
        .any(|signature| super::sha256_signature_matches(secret.as_bytes(), &signed, signature))
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let kind = payload["type"].as_str().unwrap_or_default();

    ParsedWebhook {
        event_key: text(&payload["id"]).unwrap_or_else(|| body_key(body)),
        event_name: (!kind.is_empty()).then(|| kind.to_owned()),
        topic: if kind.starts_with("collection.") || kind.starts_with("checkout.") {
            WebhookTopic::Charge
        } else if kind.starts_with("refund.") {
            WebhookTopic::Refund
        } else {
            WebhookTopic::Other
        },
        reference: text(&payload["data"]["reference"]).or_else(|| text(&payload["data"]["checkout_id"])),
    }
}
