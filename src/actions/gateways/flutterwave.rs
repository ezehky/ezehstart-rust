//! Flutterwave Standard, v3. Amounts go out in major units and our reference is the `tx_ref`.
//! Webhooks carry no signature: the dashboard's secret hash is echoed in a `verif-hash` header.

use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, Verification, body_key, error_message, keys, major,
    minor_from, same_secret, text, unreachable,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

const BASE_URL: &str = "https://api.flutterwave.com/v3";

fn api() -> PendingRequest {
    client::base_url(BASE_URL)
        .token(keys().flutterwave_secret.unwrap_or_default())
        .accept_json()
}

async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request
        .await
        .map_err(|error| unreachable(PaymentVendor::Flutterwave, error))?;
    let body: Value = response.json().unwrap_or_default();

    if response.successful() && body["status"].as_str() == Some("success") {
        Ok(body["data"].clone())
    } else {
        Err(error_message(&response))
    }
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    let data = send(api().post("/payments").json(json!({
        "tx_ref": checkout.reference,
        "amount": major(checkout.amount),
        "currency": checkout.currency,
        "redirect_url": checkout.callback_url,
        "customer": { "email": checkout.email, "name": checkout.name },
        "customizations": { "title": laravel::config().app.name, "description": checkout.description },
        "meta": { "transaction_reference": checkout.reference },
    })))
    .await?;

    match data["link"].as_str() {
        Some(url) if !url.is_empty() => Ok(Opened {
            url: url.to_owned(),
            gateway_id: None,
        }),
        _ => Err("The payment provider did not return a checkout link.".into()),
    }
}

fn status(status: &str) -> TransactionStatus {
    match status.to_lowercase().as_str() {
        "successful" => TransactionStatus::Confirmed,
        "failed" => TransactionStatus::Failed,
        "cancelled" => TransactionStatus::Cancelled,
        _ => TransactionStatus::Processing,
    }
}

pub async fn verify(reference: &str) -> Outcome<Verification> {
    let response = api()
        .get("/transactions/verify_by_reference")
        .query([("tx_ref", reference)])
        .await
        .map_err(|error| unreachable(PaymentVendor::Flutterwave, error))?;
    let body: Value = response.json().unwrap_or_default();

    // No charge was ever attempted against the reference: the customer opened the checkout and
    // left. Flutterwave answers that with a 4xx and no data...
    if response.client_error() && body["data"].is_null() {
        return Ok(Verification {
            status: TransactionStatus::Processing,
            amount: None,
            currency: None,
            payment_id: None,
            channel: None,
            message: Some(error_message(&response)),
            subscription_id: None,
            customer_id: None,
            raw: body,
        });
    }

    if !response.successful() || body["status"].as_str() != Some("success") {
        return Err(error_message(&response));
    }

    let data = body["data"].clone();

    Ok(Verification {
        status: status(data["status"].as_str().unwrap_or_default()),
        amount: minor_from(&data["amount"]),
        currency: data["currency"].as_str().map(str::to_uppercase),
        payment_id: text(&data["id"]),
        channel: text(&data["payment_type"]),
        message: text(&data["processor_response"]),
        subscription_id: None,
        customer_id: None,
        raw: data,
    })
}

fn from_refund(data: Value) -> RefundResult {
    RefundResult {
        status: match data["status"].as_str().unwrap_or_default().to_lowercase().as_str() {
            "completed" | "successful" => TransactionStatus::Confirmed,
            "failed" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["id"]),
        message: text(&data["status"]),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let Some(payment_id) = refund.payment_id else {
        return Err("This payment was never verified with Flutterwave, so there is no charge to refund.".into());
    };

    let data = send(
        api()
            .post("/transactions/{id}/refund")
            .url_parameters([("id", payment_id)])
            .json(json!({ "amount": major(refund.amount), "comments": refund.reason })),
    )
    .await?;

    Ok(from_refund(data))
}

pub async fn refund_status(refund_id: Option<&str>) -> Outcome<RefundResult> {
    let Some(refund_id) = refund_id else {
        return Err("Flutterwave never acknowledged this refund.".into());
    };

    let data = send(api().get("/refunds/{id}").url_parameters([("id", refund_id)])).await?;

    Ok(from_refund(data))
}

pub fn verify_webhook(hash: Option<&str>) -> bool {
    let expected = keys().flutterwave_webhook_hash.unwrap_or_default();

    match hash {
        Some(hash) if !hash.is_empty() && !expected.is_empty() => same_secret(&expected, hash),
        _ => false,
    }
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let event = text(&payload["event"])
        .or_else(|| text(&payload["event.type"]))
        .unwrap_or_default();

    ParsedWebhook {
        // No event id is sent, but a retry repeats the body exactly...
        event_key: body_key(body),
        event_name: (!event.is_empty()).then(|| event.clone()),
        topic: if event.starts_with("charge.") {
            WebhookTopic::Charge
        } else if event.contains("refund") {
            WebhookTopic::Refund
        } else {
            WebhookTopic::Other
        },
        reference: text(&payload["data"]["tx_ref"]).or_else(|| text(&payload["data"]["txRef"])),
    }
}
