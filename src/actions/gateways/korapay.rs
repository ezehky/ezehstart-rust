//! Korapay checkout. Amounts go out in major units and our reference is Korapay's reference.
//! A webhook is signed with an HMAC-SHA256 of its `data` object alone, keyed with the secret key.

use laravel::http::client::{self, PendingRequest};
use serde_json::{Value, json};

use super::{
    Checkout, Opened, Outcome, ParsedWebhook, Refund, RefundResult, Verification, body_key, error_message, keys, major,
    minor_from, take, text, unreachable, webhook_url,
};
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

const BASE_URL: &str = "https://api.korapay.com/merchant/api/v1";

fn api() -> PendingRequest {
    client::base_url(BASE_URL)
        .token(keys().korapay_secret.unwrap_or_default())
        .accept_json()
}

async fn send(request: PendingRequest) -> Outcome<Value> {
    let response = request
        .await
        .map_err(|error| unreachable(PaymentVendor::Korapay, error))?;
    let body: Value = response.json().unwrap_or_default();

    if response.successful() && body["status"].as_bool() == Some(true) {
        Ok(body["data"].clone())
    } else {
        Err(error_message(&response))
    }
}

pub async fn initialize(checkout: &Checkout<'_>) -> Outcome<Opened> {
    let data = send(api().post("/charges/initialize").json(json!({
        "reference": checkout.reference,
        "amount": major(checkout.amount),
        "currency": checkout.currency,
        "redirect_url": checkout.callback_url,
        "notification_url": webhook_url(PaymentVendor::Korapay),
        "narration": take(checkout.description, 200),
        "customer": { "name": checkout.name, "email": checkout.email },
    })))
    .await?;

    match data["checkout_url"].as_str() {
        Some(url) if !url.is_empty() => Ok(Opened {
            url: url.to_owned(),
            gateway_id: text(&data["reference"]),
        }),
        _ => Err("The payment provider did not return a checkout link.".into()),
    }
}

pub async fn verify(reference: &str) -> Outcome<Verification> {
    let data = send(
        api()
            .get("/charges/{reference}")
            .url_parameters([("reference", reference)]),
    )
    .await?;

    Ok(Verification {
        status: match data["status"].as_str().unwrap_or_default() {
            "success" => TransactionStatus::Confirmed,
            "failed" => TransactionStatus::Failed,
            "expired" => TransactionStatus::Cancelled,
            _ => TransactionStatus::Processing,
        },
        amount: minor_from(&data["amount"]),
        currency: data["currency"].as_str().map(str::to_uppercase),
        payment_id: text(&data["payment_reference"]).or_else(|| text(&data["reference"])),
        channel: text(&data["payment_method"]),
        message: text(&data["message"]),
        subscription_id: None,
        customer_id: None,
        raw: data,
    })
}

fn from_refund(data: Value, reference: &str) -> RefundResult {
    RefundResult {
        status: match data["status"].as_str().unwrap_or_default() {
            "success" => TransactionStatus::Confirmed,
            "failed" => TransactionStatus::Failed,
            _ => TransactionStatus::Processing,
        },
        refund_id: text(&data["refund_reference"])
            .or_else(|| text(&data["reference"]))
            .or_else(|| Some(reference.to_owned())),
        message: text(&data["status"]),
        raw: data,
    }
}

pub async fn refund(refund: &Refund<'_>) -> Outcome<RefundResult> {
    let data = send(api().post("/refunds/initiate").json(json!({
        "payment_reference": refund.payment_reference,
        "reference": refund.refund_reference,
        "amount": major(refund.amount),
        "reason": take(refund.reason, 195),
        "webhook_url": webhook_url(PaymentVendor::Korapay),
    })))
    .await?;

    Ok(from_refund(data, refund.refund_reference))
}

pub async fn refund_status(reference: &str) -> Outcome<RefundResult> {
    let data = send(
        api()
            .get("/refunds/{reference}")
            .url_parameters([("reference", reference)]),
    )
    .await?;

    Ok(from_refund(data, reference))
}

/// Korapay signs the `data` object as it serialised it, so the raw bytes are tried first and
/// then the two encodings a re-serialisation could produce.
pub fn verify_webhook(body: &[u8], signature: Option<&str>) -> bool {
    let secret = keys().korapay_secret.unwrap_or_default();
    let Some(signature) = signature.filter(|signature| !signature.is_empty() && !secret.is_empty()) else {
        return false;
    };
    let payload: Value = serde_json::from_slice(body).unwrap_or_default();
    if !payload["data"].is_object() {
        return false;
    }

    let compact = serde_json::to_string(&payload["data"]).unwrap_or_default();
    let candidates = [
        raw_member(body, "data").map(<[u8]>::to_vec),
        Some(compact.clone().into_bytes()),
        Some(php_escaped(&compact).into_bytes()),
    ];

    candidates
        .into_iter()
        .flatten()
        .any(|candidate| super::sha256_signature_matches(secret.as_bytes(), &candidate, signature))
}

/// The bytes of a top-level object member exactly as sent, found by matching braces outside
/// strings.
fn raw_member<'a>(json: &'a [u8], member: &str) -> Option<&'a [u8]> {
    let key = format!("\"{member}\"");
    let mut index = json.windows(key.len()).position(|window| window == key.as_bytes())? + key.len();

    while json
        .get(index)
        .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b':')
    {
        index += 1;
    }
    if json.get(index) != Some(&b'{') {
        return None;
    }

    let start = index;
    let (mut depth, mut in_string, mut escaped) = (0usize, false, false);

    for (offset, byte) in json[start..].iter().enumerate() {
        if in_string {
            match (escaped, byte) {
                (true, _) => escaped = false,
                (false, b'\\') => escaped = true,
                (false, b'"') => in_string = false,
                _ => {}
            }
            continue;
        }

        match byte {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&json[start..=start + offset]);
                }
            }
            _ => {}
        }
    }

    None
}

/// PHP's default `json_encode`: slashes escaped and everything past ASCII as `\uXXXX`.
fn php_escaped(compact: &str) -> String {
    let mut escaped = String::with_capacity(compact.len());

    for character in compact.chars() {
        match character {
            '/' => escaped.push_str("\\/"),
            character if character.is_ascii() => escaped.push(character),
            character => {
                let mut units = [0u16; 2];
                for unit in character.encode_utf16(&mut units) {
                    escaped.push_str(&format!("\\u{unit:04x}"));
                }
            }
        }
    }

    escaped
}

pub fn parse_webhook(body: &[u8], payload: &Value) -> ParsedWebhook {
    let event = payload["event"].as_str().unwrap_or_default();
    let data = &payload["data"];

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
        // A refund event's reference is the refund's own; the payment is payment_reference...
        reference: if event.starts_with("refund.") {
            text(&data["payment_reference"]).or_else(|| text(&data["reference"]))
        } else {
            text(&data["reference"])
        },
    }
}

#[cfg(test)]
mod tests {
    use super::raw_member;

    #[test]
    fn the_data_member_is_cut_out_byte_for_byte() {
        let body = br#"{"event":"charge.success", "data" : {"a":"}{","b":{"c":1}},"x":2}"#;

        assert_eq!(raw_member(body, "data"), Some(&br#"{"a":"}{","b":{"c":1}}"#[..]));
        assert_eq!(raw_member(br#"{"data":[1]}"#, "data"), None);
    }
}
