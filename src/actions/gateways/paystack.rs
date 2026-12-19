//! Paystack, over its REST API. Amounts go out in kobo, and our reference is Paystack's
//! reference, so verification and webhooks both find a row by it. Webhooks are signed with
//! an HMAC-SHA512 of the raw body, keyed with the secret key itself.

use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, Verification, body_key, error_message, keys, text,
    unreachable,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

const BASE_URL: &str = "https://api.paystack.co";

fn api() -> PendingRequest {
    client::base_url(BASE_URL)
        .token(keys().paystack_secret.unwrap_or_default())
        .accept_json()
}

/// Paystack answers 200 with `status: false` for some refusals, so both are checked.
async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request
        .await
        .map_err(|error| unreachable(PaymentVendor::Paystack, error))?;
    let body: Value = response.json().unwrap_or_default();

    if response.successful() && body["status"].as_bool() == Some(true) {
        Ok(body["data"].clone())
    } else {
        Err(error_message(&response))
    }
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    let data = send(api().post("/transaction/initialize").json(json!({
        "email": checkout.email,
        "amount": checkout.amount,
        "currency": checkout.currency,
        "reference": checkout.reference,
        "callback_url": checkout.callback_url,
        "metadata": {
            "transaction_reference": checkout.reference,
            "cancel_action": checkout.cancel_url,
        },
    })))
    .await?;

    match data["authorization_url"].as_str() {
        Some(url) if !url.is_empty() => Ok(Opened {
            url: url.to_owned(),
            gateway_id: text(&data["reference"]),
        }),
        _ => Err("The payment provider did not return a checkout link.".into()),
    }
}

/// "abandoned" isn't final on Paystack's side, since the customer can come back to the same
/// checkout, so it stays processing until the reconcile sweep decides it has been long enough.
fn status(status: &str) -> TransactionStatus {
    match status {
        "success" => TransactionStatus::Confirmed,
        "failed" | "reversed" => TransactionStatus::Failed,
        _ => TransactionStatus::Processing,
    }
}

pub async fn verify(reference: &str) -> Outcome<Verification> {
    let data = send(
        api()
            .get("/transaction/verify/{reference}")
            .url_parameters([("reference", reference)]),
    )
    .await?;

    Ok(Verification {
        status: status(data["status"].as_str().unwrap_or_default()),
        amount: data["amount"].as_u64(),
        currency: data["currency"].as_str().map(str::to_uppercase),
        payment_id: text(&data["id"]),
        channel: text(&data["channel"]),
        message: text(&data["gateway_response"]),
        raw: data,
    })
}

fn from_refund(data: Value) -> RefundResult {
    RefundResult {
        status: match data["status"].as_str().unwrap_or_default() {
            "processed" => TransactionStatus::Confirmed,
            "failed" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["id"]),
        message: text(&data["status"]),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let data = send(api().post("/refund").json(json!({
        "transaction": refund.payment_reference,
        "amount": refund.amount,
        "merchant_note": refund.reason,
    })))
    .await?;

    Ok(from_refund(data))
}

pub async fn refund_status(refund_id: Option<&str>) -> Outcome<RefundResult> {
    let Some(refund_id) = refund_id else {
        return Err("Paystack never acknowledged this refund.".into());
    };

    let data = send(api().get("/refund/{id}").url_parameters([("id", refund_id)])).await?;

    Ok(from_refund(data))
}

pub fn verify_webhook(body: &[u8], signature: Option<&str>) -> bool {
    let secret = keys().paystack_secret.unwrap_or_default();

    match signature {
        Some(signature) if !signature.is_empty() && !secret.is_empty() => {
            super::sha512_signature_matches(secret.as_bytes(), body, signature)
        }
        _ => false,
    }
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let event = payload["event"].as_str().unwrap_or_default();

    ParsedWebhook {
        event_key: body_key(body),
        event_name: (!event.is_empty()).then(|| event.to_owned()),
        topic: if event.starts_with("charge.") {
            WebhookTopic::Charge
        } else if event.starts_with("refund.") {
            WebhookTopic::Refund
        } else {
            WebhookTopic::Other
        },
        reference: text(&payload["data"]["reference"]).or_else(|| text(&payload["data"]["transaction_reference"])),
    }
}
