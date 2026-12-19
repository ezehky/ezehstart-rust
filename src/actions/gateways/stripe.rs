//! Stripe Checkout, over its form-encoded REST API. Webhooks carry a `t=..,v1=..` signature:
//! an HMAC-SHA256 of the timestamp and raw body under the endpoint's whsec_ secret, refused
//! when more than five minutes old so a captured delivery can't be replayed.

use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use serde_json::Value;

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, Verification, body_key, error_message, keys, text,
    unreachable,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

const BASE_URL: &str = "https://api.stripe.com/v1";
const SIGNATURE_TOLERANCE_SECONDS: i64 = 300;
const ZERO_DECIMAL: [&str; 16] = [
    "BIF", "CLP", "DJF", "GNF", "JPY", "KMF", "KRW", "MGA", "PYG", "RWF", "UGX", "VND", "VUV", "XAF", "XOF", "XPF",
];

fn api() -> PendingRequest {
    client::base_url(BASE_URL)
        .token(keys().stripe_secret.unwrap_or_default())
        .accept_json()
}

async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request
        .await
        .map_err(|error| unreachable(PaymentVendor::Stripe, error))?;

    if response.successful() {
        Ok(response.json().unwrap_or_default())
    } else {
        Err(error_message(&response))
    }
}

/// The ledger keeps hundredths; a zero-decimal currency has none to send.
fn to_stripe(amount: u64, currency: &str) -> u64 {
    if ZERO_DECIMAL.contains(&currency.to_uppercase().as_str()) {
        amount / 100
    } else {
        amount
    }
}

fn from_stripe(amount: u64, currency: &str) -> u64 {
    if ZERO_DECIMAL.contains(&currency.to_uppercase().as_str()) {
        amount * 100
    } else {
        amount
    }
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    // Stripe refuses an expiry under thirty minutes or over a day...
    let expires_at = laravel::now()
        .plus(i64::from(checkout.expires_in_minutes.clamp(30, 1440)).minutes())
        .timestamp()
        .as_second();

    let form = [
        ("mode", "payment".to_owned()),
        ("client_reference_id", checkout.reference.to_owned()),
        ("customer_email", checkout.email.to_owned()),
        ("success_url", checkout.callback_url.clone()),
        ("cancel_url", checkout.cancel_url.clone()),
        ("expires_at", expires_at.to_string()),
        ("line_items[0][quantity]", "1".to_owned()),
        ("line_items[0][price_data][currency]", checkout.currency.to_lowercase()),
        (
            "line_items[0][price_data][unit_amount]",
            to_stripe(checkout.amount, checkout.currency).to_string(),
        ),
        (
            "line_items[0][price_data][product_data][name]",
            checkout.description.to_owned(),
        ),
        ("metadata[transaction_reference]", checkout.reference.to_owned()),
        (
            "payment_intent_data[metadata][transaction_reference]",
            checkout.reference.to_owned(),
        ),
    ];

    let data = send(api().post("/checkout/sessions").form(form)).await?;

    match data["url"].as_str() {
        Some(url) if !url.is_empty() => Ok(Opened {
            url: url.to_owned(),
            gateway_id: text(&data["id"]),
        }),
        _ => Err("The payment provider did not return a checkout link.".into()),
    }
}

pub async fn verify(session_id: Option<&str>) -> Outcome<Verification> {
    let Some(session_id) = session_id else {
        return Err("This checkout was never opened with Stripe.".into());
    };

    let data = send(
        api()
            .get("/checkout/sessions/{id}")
            .url_parameters([("id", session_id)]),
    )
    .await?;

    let currency = data["currency"].as_str().unwrap_or_default().to_uppercase();
    let status = match (data["payment_status"].as_str(), data["status"].as_str()) {
        (Some("paid" | "no_payment_required"), _) => TransactionStatus::Confirmed,
        (_, Some("expired")) => TransactionStatus::Cancelled,
        _ => TransactionStatus::Processing,
    };
    // The payment intent is what a refund is issued against...
    let intent = match &data["payment_intent"] {
        Value::Object(intent) => intent.get("id").and_then(text),
        other => text(other),
    };

    Ok(Verification {
        status,
        amount: data["amount_total"]
            .as_u64()
            .map(|amount| from_stripe(amount, &currency)),
        currency: (!currency.is_empty()).then_some(currency),
        payment_id: intent,
        channel: text(&data["payment_method_types"][0]),
        message: None,
        raw: data,
    })
}

fn from_refund(data: Value) -> RefundResult {
    RefundResult {
        status: match data["status"].as_str().unwrap_or_default() {
            "succeeded" => TransactionStatus::Confirmed,
            "failed" | "canceled" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["id"]),
        message: text(&data["failure_reason"]).or_else(|| text(&data["status"])),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let Some(payment_id) = refund.payment_id else {
        return Err("This payment was never verified with Stripe, so there is no payment intent to refund.".into());
    };

    let note: String = refund.reason.chars().take(450).collect();
    let form = [
        ("payment_intent", payment_id.to_owned()),
        ("amount", to_stripe(refund.amount, refund.currency).to_string()),
        ("reason", "requested_by_customer".to_owned()),
        ("metadata[transaction_reference]", refund.payment_reference.to_owned()),
        ("metadata[refund_reference]", refund.refund_reference.to_owned()),
        ("metadata[note]", note),
    ];

    // The refund's reference as the idempotency key: a double-submitted refund is the same
    // request twice, and Stripe answers it once...
    let data = send(
        api()
            .post("/refunds")
            .header("idempotency-key", format!("refund-{}", refund.refund_reference))
            .form(form),
    )
    .await?;

    Ok(from_refund(data))
}

pub async fn refund_status(refund_id: Option<&str>) -> Outcome<RefundResult> {
    let Some(refund_id) = refund_id else {
        return Err("Stripe never acknowledged this refund.".into());
    };

    let data = send(api().get("/refunds/{id}").url_parameters([("id", refund_id)])).await?;

    Ok(from_refund(data))
}

pub fn verify_webhook(body: &[u8], header: Option<&str>) -> bool {
    let secret = keys().stripe_webhook_secret.unwrap_or_default();
    let Some(header) = header.filter(|header| !header.is_empty() && !secret.is_empty()) else {
        return false;
    };

    let mut timestamp = None;
    let mut signatures = Vec::new();

    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", value)) => timestamp = value.parse::<i64>().ok(),
            Some(("v1", value)) => signatures.push(value),
            _ => {}
        }
    }

    let Some(timestamp) = timestamp else {
        return false;
    };

    if (laravel::now().timestamp().as_second() - timestamp).abs() > SIGNATURE_TOLERANCE_SECONDS {
        return false;
    }

    let mut signed = format!("{timestamp}.").into_bytes();
    signed.extend_from_slice(body);

    signatures
        .into_iter()
        .any(|signature| super::sha256_signature_matches(secret.as_bytes(), &signed, signature))
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let kind = payload["type"].as_str().unwrap_or_default();
    let object = &payload["data"]["object"];

    ParsedWebhook {
        event_key: text(&payload["id"]).unwrap_or_else(|| body_key(body)),
        event_name: (!kind.is_empty()).then(|| kind.to_owned()),
        topic: if kind.starts_with("checkout.session.") || kind.starts_with("payment_intent.") {
            WebhookTopic::Charge
        } else if kind == "charge.refunded" || kind.starts_with("refund.") || kind.starts_with("charge.refund.") {
            WebhookTopic::Refund
        } else {
            WebhookTopic::Other
        },
        reference: text(&object["client_reference_id"])
            .or_else(|| text(&object["metadata"]["transaction_reference"]))
            .or_else(|| text(&object["payment_intent"])),
    }
}
