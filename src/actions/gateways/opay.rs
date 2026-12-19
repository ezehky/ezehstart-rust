//! OPay Cashier. Three credentials for three kinds of call:
//!
//! - Opening a cashier is authorised with the public key as a bearer token.
//! - Every other call is authorised with an HMAC-SHA512 of the exact JSON body under the secret
//!   key, so the body is encoded once and that one string is both signed and sent.
//! - A callback is signed with an HMAC-SHA3-512 over a fixed template of eight payload fields.
//!
//! Amounts are in the smallest unit, and OPay answers code 00000 inside a 200 for success.

use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, Verification, body_key, error_message, keys,
    sha512_hex, take, text, unreachable, webhook_url,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

const SUCCESS: &str = "00000";

fn base_url() -> String {
    let keys = keys();

    match keys.opay_base_url.filter(|url| !url.trim().is_empty()) {
        Some(url) => url.trim_end_matches('/').to_owned(),
        None if keys.opay_sandbox => "https://testapi.opaycheckout.com".to_owned(),
        None => "https://liveapi.opaycheckout.com".to_owned(),
    }
}

fn request() -> PendingRequest {
    client::base_url(base_url())
        .header("MerchantId", keys().opay_merchant_id.unwrap_or_default())
        .accept_json()
}

async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request.await.map_err(|error| unreachable(PaymentVendor::Opay, error))?;
    let body: Value = response.json().unwrap_or_default();

    if response.successful() && body["code"].as_str() == Some(SUCCESS) {
        Ok(body["data"].clone())
    } else {
        Err(error_message(&response))
    }
}

async fn signed_post(path: &str, data: Value) -> Outcome<Value> {
    let body = serde_json::to_string(&data).unwrap_or_default();
    let signature = sha512_hex(keys().opay_secret.unwrap_or_default().as_bytes(), body.as_bytes());

    send(request().token(signature).post(path).body(body, "application/json")).await
}

fn country() -> String {
    keys().opay_country
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    let data = send(
        request()
            .token(keys().opay_public.unwrap_or_default())
            .post("/api/v1/international/cashier/create")
            .json(json!({
                "country": country(),
                "reference": checkout.reference,
                "amount": { "total": checkout.amount, "currency": checkout.currency },
                "returnUrl": checkout.callback_url,
                "cancelUrl": checkout.cancel_url,
                "callbackUrl": webhook_url(PaymentVendor::Opay),
                "expireAt": checkout.expires_in_minutes,
                "userInfo": { "userEmail": checkout.email, "userName": checkout.name },
                "product": {
                    "name": take(checkout.description, 100),
                    "description": take(checkout.description, 200),
                },
            })),
    )
    .await?;

    match data["cashierUrl"].as_str() {
        Some(url) if !url.is_empty() => Ok(Opened {
            url: url.to_owned(),
            gateway_id: text(&data["orderNo"]),
        }),
        _ => Err("The payment provider did not return a checkout link.".into()),
    }
}

pub async fn verify(reference: &str) -> Outcome<Verification> {
    let data = signed_post(
        "/api/v1/international/cashier/status",
        json!({ "country": country(), "reference": reference }),
    )
    .await?;

    Ok(Verification {
        status: match data["status"].as_str().unwrap_or_default() {
            "SUCCESS" => TransactionStatus::Confirmed,
            "FAIL" => TransactionStatus::Failed,
            "CLOSE" => TransactionStatus::Cancelled,
            _ => TransactionStatus::Processing,
        },
        amount: data["amount"]["total"]
            .as_u64()
            .or_else(|| data["amount"]["total"].as_str().and_then(|total| total.parse().ok())),
        currency: data["amount"]["currency"].as_str().map(str::to_uppercase),
        payment_id: text(&data["orderNo"]),
        channel: text(&data["instrumentType"]),
        message: text(&data["failureReason"]),
        subscription_id: None,
        customer_id: None,
        raw: data,
    })
}

fn from_refund(data: Value) -> RefundResult {
    RefundResult {
        status: match data["orderStatus"].as_str().unwrap_or_default() {
            "SUCCESS" => TransactionStatus::Confirmed,
            "FAIL" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["orderNo"]),
        message: text(&data["errorMsg"]).or_else(|| text(&data["orderStatus"])),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let data = signed_post(
        "/api/v1/international/payment/refund/create",
        json!({
            "amount": { "currency": refund.currency, "total": refund.amount },
            "callbackUrl": webhook_url(PaymentVendor::Opay),
            "country": country(),
            "originalReference": refund.payment_reference,
            "reference": refund.refund_reference,
            "refundReason": take(refund.reason, 200),
        }),
    )
    .await?;

    Ok(from_refund(data))
}

pub async fn refund_status(reference: &str) -> Outcome<RefundResult> {
    let data = signed_post(
        "/api/v1/international/payment/refund/query",
        json!({ "country": country(), "reference": reference }),
    )
    .await?;

    Ok(from_refund(data))
}

/// The signature sits in the body beside the payload it signs, over OPay's fixed template.
pub fn verify_webhook(body: &[u8]) -> bool {
    let secret = keys().opay_secret.unwrap_or_default();
    let callback: Value = serde_json::from_slice(body).unwrap_or_default();
    let signature = callback["sha512"].as_str().unwrap_or_default();
    let payload = &callback["payload"];

    if signature.is_empty() || secret.is_empty() || !payload.is_object() {
        return false;
    }

    let field = |key: &str| text(&payload[key]).unwrap_or_default();
    let signed = format!(
        r#"{{Amount:"{}",Currency:"{}",Reference:"{}",Refunded:{},Status:"{}",Timestamp:"{}",Token:"{}",TransactionID:"{}"}}"#,
        field("amount"),
        field("currency"),
        field("reference"),
        if payload["refunded"].as_bool().unwrap_or(false) {
            "t"
        } else {
            "f"
        },
        field("status"),
        field("timestamp"),
        field("token"),
        field("transactionId"),
    );

    super::sha3_512_signature_matches(secret.as_bytes(), signed.as_bytes(), &signature.to_lowercase())
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let name = format!(
        "{} {}",
        payload["type"].as_str().unwrap_or_default(),
        payload["payload"]["status"].as_str().unwrap_or_default()
    );
    let name = name.trim();

    ParsedWebhook {
        event_key: body_key(body),
        event_name: (!name.is_empty()).then(|| name.to_owned()),
        topic: if payload["payload"]["refunded"].as_bool().unwrap_or(false) {
            WebhookTopic::Refund
        } else {
            WebhookTopic::Charge
        },
        reference: text(&payload["payload"]["reference"]),
    }
}
