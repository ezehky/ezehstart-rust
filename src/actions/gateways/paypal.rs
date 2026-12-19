//! PayPal Orders v2. Calls carry an OAuth token cached until shortly before it lapses. The
//! customer approves an order and the kit captures it when verifying, so the money moves only
//! once the server has asked. Webhook signatures are checked by asking PayPal.

use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, Verification, body_key, cached_token,
    error_message, keys, major_text, minor_from, take, text, unreachable,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

const ZERO_DECIMAL: [&str; 3] = ["HUF", "JPY", "TWD"];

fn base_url() -> &'static str {
    if keys().paypal_sandbox {
        "https://api-m.sandbox.paypal.com"
    } else {
        "https://api-m.paypal.com"
    }
}

async fn token() -> Outcome<String> {
    let keys = keys();
    let client_id = keys.paypal_client_id.unwrap_or_default();
    let secret = keys.paypal_secret.unwrap_or_default();
    let credential = format!("{client_id}:{}", keys.paypal_sandbox);

    cached_token(PaymentVendor::Paypal, &credential, async || {
        let body = send(
            client::base_url(base_url())
                .basic_auth(&client_id, &secret)
                .accept_json()
                .post("/v1/oauth2/token")
                .form([("grant_type", "client_credentials")]),
        )
        .await?;

        match text(&body["access_token"]) {
            Some(token) => Ok((token, body["expires_in"].as_i64().unwrap_or(3600))),
            None => Err("PayPal refused the client id and secret.".into()),
        }
    })
    .await
}

async fn api() -> Outcome<PendingRequest> {
    Ok(client::base_url(base_url()).token(token().await?).accept_json())
}

async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request
        .await
        .map_err(|error| unreachable(PaymentVendor::Paypal, error))?;

    if response.successful() {
        Ok(response.json().unwrap_or_default())
    } else {
        Err(error_message(&response))
    }
}

/// The ledger keeps hundredths for every currency; PayPal refuses decimals on a few.
fn amount(minor: u64, currency: &str) -> String {
    if ZERO_DECIMAL.contains(&currency.to_uppercase().as_str()) {
        (minor / 100).to_string()
    } else {
        major_text(minor)
    }
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    let order = send(
        api()
            .await?
            .post("/v2/checkout/orders")
            // A retried open is the same order, not a second one...
            .header("PayPal-Request-Id", format!("init-{}", checkout.reference))
            .json(json!({
                "intent": "CAPTURE",
                "purchase_units": [{
                    "reference_id": checkout.reference,
                    "custom_id": checkout.reference,
                    "description": take(checkout.description, 120),
                    "amount": {
                        "currency_code": checkout.currency,
                        "value": amount(checkout.amount, checkout.currency),
                    },
                }],
                "payment_source": { "paypal": { "experience_context": {
                    "brand_name": take(&laravel::config().app.name, 120),
                    "user_action": "PAY_NOW",
                    "shipping_preference": "NO_SHIPPING",
                    "return_url": checkout.callback_url,
                    "cancel_url": checkout.cancel_url,
                } } },
            })),
    )
    .await?;

    let url = order["links"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|link| matches!(link["rel"].as_str(), Some("payer-action" | "approve")))
        .and_then(|link| text(&link["href"]));

    match url {
        Some(url) => Ok(Opened {
            url,
            gateway_id: text(&order["id"]),
        }),
        None => Err("PayPal did not return a checkout link.".into()),
    }
}

/// Approved is the customer saying yes; capture is the money moving. The request id makes a
/// second capture of the same order a replay of the first rather than a new charge.
pub async fn verify(order_id: Option<&str>, reference: &str) -> Outcome<Verification> {
    let Some(order_id) = order_id else {
        return Err("PayPal could not be asked about this payment.".into());
    };

    let mut order = send(
        api()
            .await?
            .get("/v2/checkout/orders/{id}")
            .url_parameters([("id", order_id)]),
    )
    .await?;

    if order["status"].as_str() == Some("APPROVED") {
        order = send(
            api()
                .await?
                .post("/v2/checkout/orders/{id}/capture")
                .url_parameters([("id", order_id)])
                .header("PayPal-Request-Id", format!("capture-{reference}"))
                .body("{}", "application/json"),
        )
        .await?;
    }

    Ok(from_order(order))
}

fn from_order(order: Value) -> Verification {
    let unit = &order["purchase_units"][0];
    let capture = &unit["payments"]["captures"][0];
    let status = match order["status"].as_str() {
        Some("COMPLETED") => match capture["status"].as_str().unwrap_or("COMPLETED") {
            "COMPLETED" => TransactionStatus::Confirmed,
            "DECLINED" | "FAILED" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        Some("VOIDED") => TransactionStatus::Cancelled,
        _ => TransactionStatus::Processing,
    };
    let paid = if capture["amount"].is_object() {
        &capture["amount"]
    } else {
        &unit["amount"]
    };

    Verification {
        status,
        amount: minor_from(&paid["value"]),
        currency: paid["currency_code"].as_str().map(str::to_uppercase),
        payment_id: text(&capture["id"]),
        channel: Some("paypal".to_owned()),
        message: text(&capture["status_details"]["reason"]),
        subscription_id: None,
        customer_id: None,
        raw: order,
    }
}

fn from_refund(data: Value) -> RefundResult {
    RefundResult {
        status: match data["status"].as_str().unwrap_or_default() {
            "COMPLETED" => TransactionStatus::Confirmed,
            "FAILED" | "CANCELLED" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["id"]),
        message: text(&data["status_details"]["reason"]).or_else(|| text(&data["status"])),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let Some(capture_id) = refund.payment_id else {
        return Err("This payment was never captured through the kit, so there is no capture to refund.".into());
    };

    let data = send(
        api()
            .await?
            .post("/v2/payments/captures/{id}/refund")
            .url_parameters([("id", capture_id)])
            .header("PayPal-Request-Id", format!("refund-{}", refund.refund_reference))
            .json(json!({
                "amount": { "value": amount(refund.amount, refund.currency), "currency_code": refund.currency },
                "invoice_id": refund.refund_reference,
                "note_to_payer": take(refund.reason, 250),
            })),
    )
    .await?;

    Ok(from_refund(data))
}

pub async fn refund_status(refund_id: Option<&str>) -> Outcome<RefundResult> {
    let Some(refund_id) = refund_id else {
        return Err("PayPal could not be asked about this refund.".into());
    };

    let data = send(
        api()
            .await?
            .get("/v2/payments/refunds/{id}")
            .url_parameters([("id", refund_id)]),
    )
    .await?;

    Ok(from_refund(data))
}

pub async fn verify_webhook(body: &[u8], request: &Request) -> bool {
    let headers = [
        ("auth_algo", "paypal-auth-algo"),
        ("cert_url", "paypal-cert-url"),
        ("transmission_id", "paypal-transmission-id"),
        ("transmission_sig", "paypal-transmission-sig"),
        ("transmission_time", "paypal-transmission-time"),
    ];
    let mut check = serde_json::Map::new();

    for (field, header) in headers {
        let Some(value) = request.header(header).filter(|value| !value.is_empty()) else {
            return false;
        };
        check.insert(field.to_owned(), json!(value));
    }

    let Ok(event) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    check.insert(
        "webhook_id".to_owned(),
        json!(keys().paypal_webhook_id.unwrap_or_default()),
    );
    check.insert("webhook_event".to_owned(), event);

    let Ok(api) = api().await else {
        return false;
    };

    send(
        api.post("/v1/notifications/verify-webhook-signature")
            .json(Value::Object(check)),
    )
    .await
    .is_ok_and(|answer| answer["verification_status"].as_str() == Some("SUCCESS"))
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let kind = payload["event_type"].as_str().unwrap_or_default();
    let resource = &payload["resource"];

    ParsedWebhook {
        event_key: text(&payload["id"]).unwrap_or_else(|| body_key(body)),
        event_name: (!kind.is_empty()).then(|| kind.to_owned()),
        topic: if matches!(kind, "PAYMENT.CAPTURE.REFUNDED" | "PAYMENT.CAPTURE.REVERSED") {
            WebhookTopic::Refund
        } else if kind.starts_with("CHECKOUT.ORDER.") || kind.starts_with("PAYMENT.CAPTURE.") {
            WebhookTopic::Charge
        } else {
            WebhookTopic::Other
        },
        reference: text(&resource["custom_id"])
            .or_else(|| text(&resource["purchase_units"][0]["custom_id"]))
            .or_else(|| text(&resource["purchase_units"][0]["reference_id"]))
            .or_else(|| capture_from_links(&resource["links"])),
    }
}

/// A refund's "up" link points at the capture it returns.
fn capture_from_links(links: &Value) -> Option<String> {
    let href = links
        .as_array()?
        .iter()
        .find(|link| link["rel"].as_str() == Some("up"))?["href"]
        .as_str()?;

    href.contains("/captures/")
        .then(|| href.trim_end_matches('/').rsplit('/').next().map(str::to_owned))
        .flatten()
}
