//! Paystack, over its REST API. Amounts go out in kobo, and our reference is Paystack's
//! reference, so verification and webhooks both find a row by it. Webhooks are signed with
//! an HMAC-SHA512 of the raw body, keyed with the secret key itself.

use laravel::http::client::{self, PendingRequest};
use laravel::time::Timestamp;
use serde_json::{Value, json};

use super::{
    Bank, Checkout, Opened, Outcome, ParsedWebhook, PlanSync, Refund, RefundResult, SubaccountDetails,
    SubscriptionEvent, SubscriptionEventKind, SubscriptionLookup, SubscriptionState, SyncedPlan, VendorSubaccount,
    Verification, bank_list, body_key, error_message, keys, platform_percent, text, unreachable,
};
use crate::models::{PaymentVendor, SubscriptionStatus, TransactionStatus, WebhookTopic};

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
    let mut body = json!({
        "email": checkout.email,
        "amount": checkout.amount,
        "currency": checkout.currency,
        "reference": checkout.reference,
        "callback_url": checkout.callback_url,
        "metadata": {
            "transaction_reference": checkout.reference,
            "cancel_action": checkout.cancel_url,
        },
    });
    // With a plan on it, Paystack starts the subscription itself once the charge succeeds...
    if let Some(plan) = checkout.plan {
        body["plan"] = json!(plan);
    }
    if let Some(subaccount) = checkout.split {
        body["subaccount"] = json!(subaccount.subaccount_code);
    }

    let data = send(api().post("/transaction/initialize").json(body)).await?;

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
        // Paystack starts the subscription after the charge, so there's no id for it yet:
        // the customer is what finds it afterwards...
        subscription_id: None,
        customer_id: text(&data["customer"]["id"]),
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
        } else if event.starts_with("subscription.") || event.starts_with("invoice.") {
            WebhookTopic::Subscription
        } else {
            WebhookTopic::Other
        },
        reference: text(&payload["data"]["reference"]).or_else(|| text(&payload["data"]["transaction_reference"])),
    }
}

pub async fn sync_plan(plan: &PlanSync<'_>) -> Outcome<SyncedPlan> {
    let description: String = plan.description.chars().take(200).collect();
    let data = send(api().post("/plan").json(json!({
        "name": plan.name,
        "amount": plan.amount,
        "interval": plan.interval.key(),
        "currency": plan.currency,
        "description": description,
    })))
    .await?;

    match text(&data["plan_code"]) {
        Some(code) => Ok(SyncedPlan {
            vendor_plan_id: code,
            vendor_product_id: None,
        }),
        None => Err("Paystack did not return a plan code.".into()),
    }
}

fn subscription_status(status: &str) -> SubscriptionStatus {
    match status {
        "active" => SubscriptionStatus::Active,
        "non-renewing" => SubscriptionStatus::Cancelled,
        "attention" => SubscriptionStatus::PastDue,
        "cancelled" | "complete" | "completed" => SubscriptionStatus::Expired,
        _ => SubscriptionStatus::Pending,
    }
}

fn date(value: &Value) -> Option<Timestamp> {
    value.as_str().and_then(|value| value.parse().ok())
}

pub async fn fetch_subscription(lookup: &SubscriptionLookup<'_>) -> Outcome<SubscriptionState> {
    let data = match lookup.vendor_subscription_id {
        Some(code) => send(api().get("/subscription/{code}").url_parameters([("code", code)])).await?,
        None => subscription_for_customer(lookup).await?,
    };
    let status = data["status"].as_str().unwrap_or_default();

    Ok(SubscriptionState {
        status: subscription_status(status),
        vendor_subscription_id: text(&data["subscription_code"]),
        period_ends_at: date(&data["next_payment_date"]),
        cancel_at_period_end: status == "non-renewing",
        token: text(&data["email_token"]),
    })
}

/// The newest subscription the customer holds on the plan they signed up to.
async fn subscription_for_customer(lookup: &SubscriptionLookup<'_>) -> Outcome<Value> {
    let (Some(customer), Some(plan)) = (lookup.customer_id, lookup.vendor_plan_id) else {
        return Err("Paystack has no subscription for this customer and plan yet.".into());
    };

    let data = send(
        api()
            .get("/subscription")
            .query([("customer", customer), ("perPage", "50")]),
    )
    .await?;

    data.as_array()
        .into_iter()
        .flatten()
        .filter(|row| row["plan"]["plan_code"].as_str() == Some(plan))
        .max_by_key(|row| row["createdAt"].as_str().unwrap_or_default().to_owned())
        .cloned()
        .ok_or_else(|| "Paystack has no subscription for this customer and plan yet.".into())
}

/// Disable stops the renewals and enable switches them back on; both take the subscription
/// code and the email token.
pub async fn toggle_subscription(code: &str, token: Option<&str>, enable: bool) -> Outcome<()> {
    let Some(token) = token else {
        return Err("Paystack has not given this subscription's token yet. Refresh it and try again.".into());
    };
    let path = if enable {
        "/subscription/enable"
    } else {
        "/subscription/disable"
    };

    send(api().post(path).json(json!({ "code": code, "token": token })))
        .await
        .map(|_| ())
}

pub fn parse_subscription_event(event_name: &str, payload: &Value) -> Option<SubscriptionEvent> {
    let data = &payload["data"];
    let event = |kind, vendor_subscription_id| SubscriptionEvent {
        kind,
        vendor_subscription_id,
        customer_email: text(&data["customer"]["email"]),
        vendor_plan_id: text(&data["plan"]["plan_code"]),
        payment_id: None,
        period_ends_at: None,
        token: None,
    };

    match event_name {
        // A charge with a plan on it and a reference of Paystack's own is a renewal. The first
        // charge carries our reference and is settled as a payment before it gets here...
        "charge.success" if text(&data["plan"]["plan_code"]).is_some() => Some(SubscriptionEvent {
            payment_id: text(&data["reference"]),
            ..event(SubscriptionEventKind::Renewed, None)
        }),
        "invoice.payment_failed" => Some(event(
            SubscriptionEventKind::PaymentFailed,
            text(&data["subscription"]["subscription_code"]),
        )),
        "subscription.create" | "subscription.not_renew" | "subscription.disable" => Some(SubscriptionEvent {
            period_ends_at: date(&data["next_payment_date"]),
            token: text(&data["email_token"]),
            ..event(SubscriptionEventKind::Changed, text(&data["subscription_code"]))
        }),
        _ => None,
    }
}

pub async fn banks(currency: &str) -> Outcome<Vec<Bank>> {
    let data = send(api().get("/bank").query([("currency", currency), ("perPage", "100")])).await?;

    Ok(bank_list(&data, |bank| bank["active"].as_bool() != Some(false)))
}

/// `percentage_charge` is the site's share; Paystack settles the rest to the subaccount.
fn subaccount_body(subaccount: &SubaccountDetails) -> Value {
    json!({
        "business_name": subaccount.business_name,
        "settlement_bank": subaccount.bank_code,
        "account_number": subaccount.account_number,
        "percentage_charge": platform_percent(subaccount),
        "description": subaccount.description,
        "primary_contact_email": subaccount.contact_email,
        "primary_contact_phone": subaccount.contact_phone,
    })
}

pub async fn create_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    from_subaccount(send(api().post("/subaccount").json(subaccount_body(subaccount))).await?)
}

pub async fn update_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    let mut body = subaccount_body(subaccount);
    body["active"] = json!(subaccount.is_active);

    from_subaccount(
        send(
            api()
                .put("/subaccount/{code}")
                .url_parameters([("code", subaccount.subaccount_code.as_str())])
                .json(body),
        )
        .await?,
    )
}

fn from_subaccount(data: Value) -> Outcome<VendorSubaccount> {
    Ok(VendorSubaccount {
        subaccount_code: text(&data["subaccount_code"]).ok_or("Paystack did not return a subaccount code.")?,
        vendor_record_id: text(&data["id"]),
        account_name: text(&data["account_name"]),
        bank_name: text(&data["settlement_bank"]),
    })
}
