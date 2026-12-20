//! Monnify, by Moniepoint. Calls carry a bearer token from /auth/login, cached until shortly
//! before it lapses. Amounts go out in major units and our reference is the paymentReference.
//! Webhooks are signed with an HMAC-SHA512 of the raw body under the secret key.

use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use super::{
    Bank, Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, SubaccountDetails, VendorSubaccount,
    Verification, bank_list, body_key, cached_token, error_message, keys, major, minor_from, payee_percent, take, text,
    unreachable,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

fn base_url() -> &'static str {
    if keys().monnify_sandbox {
        "https://sandbox.monnify.com"
    } else {
        "https://api.monnify.com"
    }
}

async fn token() -> Outcome<String> {
    let keys = keys();
    let api_key = keys.monnify_api_key.unwrap_or_default();
    let secret = keys.monnify_secret.unwrap_or_default();
    let credential = format!("{api_key}:{}", keys.monnify_sandbox);

    cached_token(PaymentVendor::Monnify, &credential, async || {
        let body = send(
            client::base_url(base_url())
                .basic_auth(&api_key, &secret)
                .accept_json()
                .post("/api/v1/auth/login"),
        )
        .await?;

        match text(&body["accessToken"]) {
            Some(token) => Ok((token, body["expiresIn"].as_i64().unwrap_or(3600))),
            None => Err("Monnify refused the API key and secret.".into()),
        }
    })
    .await
}

async fn api() -> Outcome<PendingRequest> {
    Ok(client::base_url(base_url()).token(token().await?).accept_json())
}

/// Monnify answers inside `responseBody`, with `requestSuccessful` saying whether it worked.
async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request
        .await
        .map_err(|error| unreachable(PaymentVendor::Monnify, error))?;
    let body: Value = response.json().unwrap_or_default();

    if response.successful() && body["requestSuccessful"].as_bool() == Some(true) {
        Ok(body["responseBody"].clone())
    } else {
        Err(error_message(&response))
    }
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    let mut body = json!({
                "amount": major(checkout.amount),
                "customerName": checkout.name,
                "customerEmail": checkout.email,
                "paymentReference": checkout.reference,
                "paymentDescription": take(checkout.description, 200),
                "currencyCode": checkout.currency,
                "contractCode": keys().monnify_contract_code.unwrap_or_default(),
                "redirectUrl": checkout.callback_url,
                "paymentMethods": ["CARD", "ACCOUNT_TRANSFER", "USSD"],
    });
    // Monnify counts the split from the payee's side: splitPercentage is what the payee gets.
    if let Some(subaccount) = checkout.split {
        body["incomeSplitConfig"] = json!([{
            "subAccountCode": subaccount.subaccount_code,
            "feePercentage": 0,
            "splitPercentage": payee_percent(subaccount),
            "feeBearer": false,
        }]);
    }

    let data = send(
        api()
            .await?
            .post("/api/v1/merchant/transactions/init-transaction")
            .json(body),
    )
    .await?;

    match data["checkoutUrl"].as_str() {
        Some(url) if !url.is_empty() => Ok(Opened {
            url: url.to_owned(),
            gateway_id: text(&data["transactionReference"]),
        }),
        _ => Err("The payment provider did not return a checkout link.".into()),
    }
}

pub async fn verify(reference: &str) -> Outcome<Verification> {
    let data = send(
        api()
            .await?
            .get("/api/v2/merchant/transactions/query")
            .query([("paymentReference", reference)]),
    )
    .await?;

    Ok(Verification {
        // Partly paid still comes back confirmed, with the amount that did arrive, and is held
        // as short rather than credited in full...
        status: match data["paymentStatus"].as_str().unwrap_or_default() {
            "PAID" | "OVERPAID" | "PARTIALLY_PAID" => TransactionStatus::Confirmed,
            "FAILED" | "REVERSED" => TransactionStatus::Failed,
            "CANCELLED" | "EXPIRED" => TransactionStatus::Cancelled,
            _ => TransactionStatus::Processing,
        },
        amount: minor_from(&data["amountPaid"]),
        currency: text(&data["currency"])
            .or_else(|| text(&data["currencyCode"]))
            .map(|currency| currency.to_uppercase()),
        payment_id: text(&data["transactionReference"]),
        channel: text(&data["paymentMethod"]),
        message: text(&data["paymentStatus"]),
        subscription_id: None,
        customer_id: None,
        raw: data,
    })
}

fn from_refund(data: Value, reference: &str) -> RefundResult {
    RefundResult {
        status: match data["refundStatus"].as_str().unwrap_or_default() {
            "COMPLETED" => TransactionStatus::Confirmed,
            "FAILED" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["refundReference"]).or_else(|| Some(reference.to_owned())),
        message: text(&data["refundStatus"]),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let Some(transaction_reference) = refund.payment_id.or(refund.checkout_id) else {
        return Err("Monnify never returned a transaction reference for this payment.".into());
    };
    let reason = if refund.reason.is_empty() {
        "Refund"
    } else {
        refund.reason
    };

    let data = send(api().await?.post("/api/v1/refunds/initiate-refund").json(json!({
        "transactionReference": transaction_reference,
        "refundReference": refund.refund_reference,
        "refundAmount": major(refund.amount),
        "refundReason": take(reason, 60),
        "customerNote": take(reason, 16),
    })))
    .await?;

    Ok(from_refund(data, refund.refund_reference))
}

pub async fn refund_status(reference: &str) -> Outcome<RefundResult> {
    let data = send(
        api()
            .await?
            .get("/api/v1/refunds/{reference}")
            .url_parameters([("reference", reference)]),
    )
    .await?;

    Ok(from_refund(data, reference))
}

pub fn verify_webhook(body: &[u8], signature: Option<&str>) -> bool {
    let secret = keys().monnify_secret.unwrap_or_default();

    match signature {
        Some(signature) if !signature.is_empty() && !secret.is_empty() => {
            super::sha512_signature_matches(secret.as_bytes(), body, signature)
        }
        _ => false,
    }
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let kind = payload["eventType"].as_str().unwrap_or_default();
    let data = &payload["eventData"];

    ParsedWebhook {
        event_key: body_key(body),
        event_name: (!kind.is_empty()).then(|| kind.to_owned()),
        topic: if kind.contains("REFUND") {
            WebhookTopic::Refund
        } else if kind.contains("TRANSACTION") {
            WebhookTopic::Charge
        } else {
            WebhookTopic::Other
        },
        // A refund event names our refund's reference, which finds the refund row itself...
        reference: text(&data["refundReference"])
            .or_else(|| text(&data["paymentReference"]))
            .or_else(|| text(&data["transactionReference"])),
    }
}

pub async fn banks() -> Outcome<Vec<Bank>> {
    let data = send(api().await?.get("/api/v1/banks")).await?;

    Ok(bank_list(&data, |_| true))
}

fn subaccount_body(subaccount: &SubaccountDetails) -> Value {
    json!({
        "currencyCode": subaccount.currency.to_uppercase(),
        "bankCode": subaccount.bank_code,
        "accountNumber": subaccount.account_number,
        "email": subaccount.contact_email.clone().unwrap_or_default(),
        "defaultSplitPercentage": payee_percent(subaccount),
    })
}

/// Monnify creates sub-accounts in a batch, so one goes out as a list of one and comes back so.
pub async fn create_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    let data = send(
        api()
            .await?
            .post("/api/v1/sub-accounts")
            .json(json!([subaccount_body(subaccount)])),
    )
    .await?;

    from_subaccount(&data[0])
}

pub async fn update_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    let mut body = subaccount_body(subaccount);
    body["subAccountCode"] = json!(subaccount.subaccount_code);

    from_subaccount(&send(api().await?.put("/api/v1/sub-accounts").json(body)).await?)
}

fn from_subaccount(data: &Value) -> Outcome<VendorSubaccount> {
    Ok(VendorSubaccount {
        subaccount_code: text(&data["subAccountCode"]).ok_or("Monnify did not return a sub-account code.")?,
        vendor_record_id: None,
        account_name: text(&data["accountName"]),
        bank_name: text(&data["bankName"]),
    })
}
