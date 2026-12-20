//! PayPal Orders v2. Calls carry an OAuth token cached until shortly before it lapses. The
//! customer approves an order and the kit captures it when verifying, so the money moves only
//! once the server has asked. Webhook signatures are checked by asking PayPal.
//!
//! Subscriptions: a plan is a catalog product with a billing plan, and the customer approves a
//! subscription rather than an order. There is no capture: every payment, the first included,
//! is a sale, reported as PAYMENT.SALE.COMPLETED and checked by fetching the sale back.

use laravel::http::client::{self, PendingRequest};
use laravel::prelude::*;
use serde_json::{Value, json};

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, PlanSync, Refund, RefundResult, SubscriptionEvent, SubscriptionEventKind,
    SubscriptionState, SyncedPlan, Verification, body_key, cached_token, error_message, keys, major_text, minor_from,
    take, text, unreachable,
};
use crate::models::{PaymentVendor, SubscriptionInterval, SubscriptionStatus, TransactionStatus, WebhookTopic};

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
    if let Some(plan) = checkout.plan {
        return subscribe(checkout, plan).await;
    }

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
        } else if kind.starts_with("BILLING.SUBSCRIPTION.") || kind.starts_with("PAYMENT.SALE.") {
            WebhookTopic::Subscription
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

/// The approval link for a subscription. The id that comes back is the subscription's, kept as
/// the checkout id: it is what the callback asks about.
async fn subscribe(checkout: &Checkout<'_>, plan: &str) -> Outcome<Opened> {
    let subscription = send(
        api()
            .await?
            .post("/v1/billing/subscriptions")
            .header("PayPal-Request-Id", format!("subscribe-{}", checkout.reference))
            .json(json!({
                "plan_id": plan,
                "custom_id": checkout.reference,
                "subscriber": { "email_address": checkout.email },
                "application_context": {
                    "brand_name": take(&laravel::config().app.name, 120),
                    "user_action": "SUBSCRIBE_NOW",
                    "shipping_preference": "NO_SHIPPING",
                    "return_url": checkout.callback_url,
                    "cancel_url": checkout.cancel_url,
                },
            })),
    )
    .await?;

    let url = subscription["links"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|link| link["rel"].as_str() == Some("approve"))
        .and_then(|link| text(&link["href"]));

    match url {
        Some(url) => Ok(Opened {
            url,
            gateway_id: text(&subscription["id"]),
        }),
        None => Err("PayPal did not return an approval link.".into()),
    }
}

fn unit_and_count(interval: SubscriptionInterval) -> (&'static str, u8) {
    match interval {
        SubscriptionInterval::Daily => ("DAY", 1),
        SubscriptionInterval::Weekly => ("WEEK", 1),
        SubscriptionInterval::Monthly => ("MONTH", 1),
        SubscriptionInterval::Quarterly => ("MONTH", 3),
        SubscriptionInterval::Biannually => ("MONTH", 6),
        SubscriptionInterval::Annually => ("YEAR", 1),
    }
}

/// A billing plan hangs off a catalog product, made once per plan and reused for its prices.
pub async fn sync_plan(plan: &PlanSync<'_>) -> Outcome<SyncedPlan> {
    let product_id = match plan.product_id {
        Some(product_id) => product_id.to_owned(),
        None => {
            let product = send(
                api()
                    .await?
                    .post("/v1/catalogs/products")
                    .header("PayPal-Request-Id", format!("product-{}", plan.plan_id))
                    .json(json!({ "name": take(plan.name, 120), "type": "SERVICE" })),
            )
            .await?;

            text(&product["id"]).ok_or("PayPal did not return a product id.")?
        }
    };
    let (unit, count) = unit_and_count(plan.interval);

    let billing_plan = send(
        api()
            .await?
            .post("/v1/billing/plans")
            .header("PayPal-Request-Id", format!("plan-{}-{}", plan.price_id, plan.amount))
            .json(json!({
                "product_id": product_id,
                "name": take(plan.name, 120),
                "status": "ACTIVE",
                "billing_cycles": [{
                    "frequency": { "interval_unit": unit, "interval_count": count },
                    "tenure_type": "REGULAR",
                    "sequence": 1,
                    "total_cycles": 0,
                    "pricing_scheme": { "fixed_price": {
                        "value": amount(plan.amount, plan.currency),
                        "currency_code": plan.currency,
                    } },
                }],
                "payment_preferences": { "auto_bill_outstanding": true, "payment_failure_threshold": 3 },
            })),
    )
    .await?;

    match text(&billing_plan["id"]) {
        Some(id) => Ok(SyncedPlan {
            vendor_plan_id: id,
            vendor_product_id: Some(product_id),
        }),
        None => Err("PayPal did not return a plan id.".into()),
    }
}

async fn subscription_details(id: &str) -> Outcome<Value> {
    send(
        api()
            .await?
            .get("/v1/billing/subscriptions/{id}")
            .url_parameters([("id", id)]),
    )
    .await
}

fn date(value: &Value) -> Option<laravel::time::Timestamp> {
    value.as_str().and_then(|value| value.parse().ok())
}

/// Active with a last payment is a paid first cycle. The sale behind it is looked up, so the
/// PAYMENT.SALE.COMPLETED that follows is known as the same money rather than a renewal.
pub async fn verify_subscription_checkout(id: Option<&str>) -> Outcome<Verification> {
    let Some(id) = id else {
        return Err("PayPal could not be asked about this subscription.".into());
    };
    let data = subscription_details(id).await?;
    let last_payment = &data["billing_info"]["last_payment"];

    let status = match data["status"].as_str().unwrap_or_default() {
        "ACTIVE" if last_payment.is_object() => TransactionStatus::Confirmed,
        "CANCELLED" | "EXPIRED" => TransactionStatus::Cancelled,
        _ => TransactionStatus::Processing,
    };

    let mut sale_id = None;
    if status == TransactionStatus::Confirmed {
        let window = |at: laravel::time::Timestamp| at.format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let sales = send(
            api()
                .await?
                .get("/v1/billing/subscriptions/{id}/transactions")
                .url_parameters([("id", id)])
                .query([
                    ("start_time", window(laravel::now().minus(2.days()).timestamp())),
                    ("end_time", window(laravel::now().plus(1.days()).timestamp())),
                ]),
        )
        .await?;
        sale_id = sales["transactions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|sale| sale["status"].as_str() == Some("COMPLETED"))
            .and_then(|sale| text(&sale["id"]));
    }

    Ok(Verification {
        status,
        amount: minor_from(&last_payment["amount"]["value"]),
        currency: last_payment["amount"]["currency_code"].as_str().map(str::to_uppercase),
        payment_id: sale_id,
        channel: Some("paypal".to_owned()),
        message: text(&data["status"]),
        subscription_id: text(&data["id"]).or_else(|| Some(id.to_owned())),
        customer_id: text(&data["subscriber"]["payer_id"]),
        raw: data,
    })
}

pub async fn fetch_subscription(id: Option<&str>) -> Outcome<SubscriptionState> {
    let Some(id) = id else {
        return Err("PayPal has not reported a subscription id for this yet.".into());
    };
    let data = subscription_details(id).await?;
    let status = data["status"].as_str().unwrap_or_default();

    Ok(SubscriptionState {
        status: match status {
            "ACTIVE" => SubscriptionStatus::Active,
            "SUSPENDED" => SubscriptionStatus::PastDue,
            "CANCELLED" => SubscriptionStatus::Cancelled,
            "EXPIRED" => SubscriptionStatus::Expired,
            _ => SubscriptionStatus::Pending,
        },
        vendor_subscription_id: text(&data["id"]),
        period_ends_at: date(&data["billing_info"]["next_billing_time"]),
        cancel_at_period_end: status == "CANCELLED",
        token: None,
    })
}

/// PayPal has no "at period end": a cancelled subscription stops billing at once, and the time
/// already paid for runs out on our own clock.
pub async fn cancel_subscription(id: &str) -> Outcome<()> {
    send(
        api()
            .await?
            .post("/v1/billing/subscriptions/{id}/cancel")
            .url_parameters([("id", id)])
            .json(json!({ "reason": "Cancelled by the subscriber." })),
    )
    .await
    .map(|_| ())
}

pub fn parse_subscription_event(event_name: &str, payload: &Value) -> Option<SubscriptionEvent> {
    let resource = &payload["resource"];
    let event = |kind, vendor_subscription_id| SubscriptionEvent {
        kind,
        vendor_subscription_id,
        customer_email: None,
        vendor_plan_id: None,
        payment_id: None,
        period_ends_at: None,
        token: None,
    };

    match event_name {
        "PAYMENT.SALE.COMPLETED" => Some(SubscriptionEvent {
            payment_id: text(&resource["id"]),
            ..event(SubscriptionEventKind::Renewed, text(&resource["billing_agreement_id"]))
        }),
        "BILLING.SUBSCRIPTION.PAYMENT.FAILED" => {
            Some(event(SubscriptionEventKind::PaymentFailed, text(&resource["id"])))
        }
        name if name.starts_with("BILLING.SUBSCRIPTION.") => {
            Some(event(SubscriptionEventKind::Changed, text(&resource["id"])))
        }
        _ => None,
    }
}

/// A sale, the first payment or a renewal, by PayPal's id for it.
pub async fn verify_sale(id: &str) -> Outcome<Verification> {
    let data = send(api().await?.get("/v1/payments/sale/{id}").url_parameters([("id", id)])).await?;

    Ok(Verification {
        status: match data["state"].as_str().unwrap_or_default() {
            "completed" => TransactionStatus::Confirmed,
            "denied" | "refunded" | "reversed" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        amount: minor_from(&data["amount"]["total"]),
        currency: data["amount"]["currency"].as_str().map(str::to_uppercase),
        payment_id: text(&data["id"]),
        channel: Some("paypal".to_owned()),
        message: text(&data["state"]),
        subscription_id: text(&data["billing_agreement_id"]),
        customer_id: None,
        raw: data,
    })
}
