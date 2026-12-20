//! Flutterwave Standard, v3. Amounts go out in major units and our reference is the `tx_ref`.
//! Webhooks carry no signature: the dashboard's secret hash is echoed in a `verif-hash` header.
//!
//! Subscriptions: a plan is a Flutterwave payment plan, and the first checkout carries its id.
//! Renewals come in as `charge.completed` with a `tx_ref` that isn't ours; they are matched by
//! the customer's email and plan, and checked by Flutterwave's own transaction id. Flutterwave
//! never says when the next charge is due, so the period end is ours, moved on each renewal.

use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use super::{
    Bank, Checkout, Opened, Outcome, ParsedWebhook, PlanSync, Refund, RefundResult, SubaccountDetails,
    SubscriptionEvent, SubscriptionEventKind, SubscriptionLookup, SubscriptionState, SyncedPlan, VendorSubaccount,
    Verification, bank_list, body_key, error_message, keys, major, minor_from, platform_percent, same_secret, text,
    unreachable,
};
use crate::models::{PaymentVendor, SubscriptionInterval, SubscriptionStatus, TransactionStatus, WebhookTopic};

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
    let mut body = json!({
        "tx_ref": checkout.reference,
        "amount": major(checkout.amount),
        "currency": checkout.currency,
        "redirect_url": checkout.callback_url,
        "customer": { "email": checkout.email, "name": checkout.name },
        "customizations": { "title": laravel::config().app.name, "description": checkout.description },
        "meta": { "transaction_reference": checkout.reference },
    });
    if let Some(subaccount) = checkout.split {
        body["subaccounts"] = json!([{ "id": subaccount.subaccount_code }]);
    }
    if let Some(plan) = checkout.plan {
        body["payment_plan"] = json!(plan);
    }

    let data = send(api().post("/payments").json(body)).await?;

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
        // Flutterwave lists subscriptions by the customer's email, so that is the id worth keeping.
        customer_id: text(&data["customer"]["email"]),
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
        } else if event.starts_with("subscription.") {
            WebhookTopic::Subscription
        } else {
            WebhookTopic::Other
        },
        reference: text(&payload["data"]["tx_ref"]).or_else(|| text(&payload["data"]["txRef"])),
    }
}

/// Where the site's payees bank, from the home country on the Payments screen.
async fn country() -> String {
    let country = match crate::models::SiteConfig::load().await {
        Ok(config) => config.payments.home_country.trim().to_uppercase(),
        Err(_) => String::new(),
    };

    if country.len() == 2 { country } else { "NG".to_owned() }
}

pub async fn banks() -> Outcome<Vec<Bank>> {
    let data = send(
        api()
            .get("/banks/{country}")
            .url_parameters([("country", country().await.as_str())]),
    )
    .await?;

    Ok(bank_list(&data, |_| true))
}

/// `split_value` is the site's share as a fraction; Flutterwave settles the rest to the subaccount.
fn subaccount_body(subaccount: &SubaccountDetails) -> Value {
    let mut body = json!({
        "account_bank": subaccount.bank_code,
        "account_number": subaccount.account_number,
        "business_name": subaccount.business_name,
        "split_type": "percentage",
        "split_value": platform_percent(subaccount) / 100.0,
    });
    if let Some(email) = subaccount.contact_email.as_deref().filter(|email| !email.is_empty()) {
        body["business_email"] = json!(email);
    }

    body
}

pub async fn create_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    let mut body = subaccount_body(subaccount);
    body["business_mobile"] = json!(subaccount.contact_phone.clone().unwrap_or_default());
    body["country"] = json!(country().await);

    let data = send(api().post("/subaccounts").json(body)).await?;

    Ok(VendorSubaccount {
        subaccount_code: text(&data["subaccount_id"]).ok_or("Flutterwave did not return a subaccount id.")?,
        vendor_record_id: text(&data["id"]),
        account_name: text(&data["full_name"]),
        bank_name: text(&data["bank_name"]),
    })
}

/// Flutterwave updates by its numeric id, and may answer with only a message; the code a
/// checkout names never changes, so what is on file stands in.
pub async fn update_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    let Some(record_id) = subaccount.vendor_record_id.as_deref() else {
        return Err(
            "Flutterwave never returned a record id for this subaccount, so it cannot be updated there.".into(),
        );
    };

    let data = send(
        api()
            .put("/subaccounts/{id}")
            .url_parameters([("id", record_id)])
            .json(subaccount_body(subaccount)),
    )
    .await?;

    Ok(VendorSubaccount {
        subaccount_code: text(&data["subaccount_id"]).unwrap_or_else(|| subaccount.subaccount_code.clone()),
        vendor_record_id: text(&data["id"]).or_else(|| subaccount.vendor_record_id.clone()),
        account_name: text(&data["full_name"]).or_else(|| subaccount.account_name.clone()),
        bank_name: text(&data["bank_name"]).or_else(|| subaccount.bank_name.clone()),
    })
}

fn interval(interval: SubscriptionInterval) -> &'static str {
    match interval {
        SubscriptionInterval::Daily => "daily",
        SubscriptionInterval::Weekly => "weekly",
        SubscriptionInterval::Monthly => "monthly",
        SubscriptionInterval::Quarterly => "quarterly",
        SubscriptionInterval::Biannually => "bi-anually",
        SubscriptionInterval::Annually => "yearly",
    }
}

pub async fn sync_plan(plan: &PlanSync<'_>) -> Outcome<SyncedPlan> {
    let data = send(api().post("/payment-plans").json(json!({
        "name": plan.name,
        "amount": major(plan.amount),
        "interval": interval(plan.interval),
        "currency": plan.currency,
    })))
    .await?;

    match text(&data["id"]) {
        Some(id) => Ok(SyncedPlan {
            vendor_plan_id: id,
            vendor_product_id: None,
        }),
        None => Err("Flutterwave did not return a payment plan id.".into()),
    }
}

/// Listed by the customer's email: the row with our id once we know it, else the one on the plan.
pub async fn fetch_subscription(lookup: &SubscriptionLookup<'_>) -> Outcome<SubscriptionState> {
    let Some(email) = lookup.customer_id else {
        return Err("Flutterwave has no subscription for this customer and plan yet.".into());
    };
    let mut query = vec![("email", email)];
    if let Some(plan) = lookup.vendor_plan_id {
        query.push(("plan", plan));
    }

    let data = send(api().get("/subscriptions").query(query)).await?;
    let row = data
        .as_array()
        .into_iter()
        .flatten()
        .find(|row| match lookup.vendor_subscription_id {
            Some(id) => text(&row["id"]).as_deref() == Some(id),
            None => text(&row["plan"]).as_deref() == lookup.vendor_plan_id,
        })
        .ok_or("Flutterwave has no subscription for this customer and plan yet.")?;
    let status = row["status"].as_str().unwrap_or_default();

    Ok(SubscriptionState {
        status: match status {
            "active" => SubscriptionStatus::Active,
            "cancelled" => SubscriptionStatus::Cancelled,
            _ => SubscriptionStatus::Pending,
        },
        vendor_subscription_id: text(&row["id"]),
        period_ends_at: None,
        cancel_at_period_end: status == "cancelled",
        token: None,
    })
}

pub async fn toggle_subscription(id: &str, enable: bool) -> Outcome<()> {
    let path = if enable {
        "/subscriptions/{id}/activate"
    } else {
        "/subscriptions/{id}/cancel"
    };

    send(api().put(path).url_parameters([("id", id)])).await.map(|_| ())
}

pub fn parse_subscription_event(event_name: &str, payload: &Value) -> Option<SubscriptionEvent> {
    let data = &payload["data"];
    let event = |kind, vendor_subscription_id, vendor_plan_id| SubscriptionEvent {
        kind,
        vendor_subscription_id,
        customer_email: text(&data["customer"]["email"]),
        vendor_plan_id,
        payment_id: None,
        period_ends_at: None,
        token: None,
    };

    match event_name {
        // A paid charge on a plan whose tx_ref isn't ours is a renewal. One with no plan was
        // never a subscription of ours, and isn't guessed at...
        "charge.completed"
            if data["status"]
                .as_str()
                .is_some_and(|status| status.eq_ignore_ascii_case("successful")) =>
        {
            let plan = text(&data["payment_plan"]).or_else(|| text(&data["plan"]["id"]))?;

            Some(SubscriptionEvent {
                payment_id: text(&data["id"]),
                ..event(SubscriptionEventKind::Renewed, None, Some(plan))
            })
        }
        "subscription.cancelled" => Some(event(
            SubscriptionEventKind::Changed,
            text(&data["id"]),
            text(&data["plan"]["id"]),
        )),
        _ => None,
    }
}

/// A renewal charge, by Flutterwave's own transaction id.
pub async fn verify_charge(id: &str) -> Outcome<Verification> {
    let data = send(api().get("/transactions/{id}/verify").url_parameters([("id", id)])).await?;

    Ok(Verification {
        status: status(data["status"].as_str().unwrap_or_default()),
        amount: minor_from(&data["amount"]),
        currency: data["currency"].as_str().map(str::to_uppercase),
        payment_id: text(&data["id"]),
        channel: text(&data["payment_type"]),
        message: text(&data["processor_response"]),
        subscription_id: None,
        customer_id: text(&data["customer"]["email"]),
        raw: data,
    })
}
