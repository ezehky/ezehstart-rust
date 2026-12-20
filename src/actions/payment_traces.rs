//! A record of every call made to a payment vendor, for diagnosing an integration.
//!
//! Off unless PAYMENTS_TRACING is on. Whatever is written is redacted first: a trace table full
//! of card numbers and API keys would be the most valuable table in the database to somebody who
//! should not have it. Writing a trace never fails the payment it describes.

use laravel::context;
use laravel::db::Json;
use laravel::model::create;
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::actions::gateways;
use crate::models::{PaymentTrace, PaymentVendor, TraceStep, Transaction};

const SCOPE_KEY: &str = "payment_trace";

/// Keys whose value is replaced wherever they appear, at any depth. Matched whole, ignoring case.
const REDACTED_KEYS: [&str; 25] = [
    "authorization",
    "access_token",
    "accesstoken",
    "refresh_token",
    "client_secret",
    "card",
    "card_number",
    "cardnumber",
    "pan",
    "cvv",
    "cvc",
    "pin",
    "expiry",
    "exp_month",
    "exp_year",
    "expiry_month",
    "expiry_year",
    "otp",
    "bvn",
    "account_number",
    "accountnumber",
    "token",
    "api_key",
    "apikey",
    "sha512",
];

/// Any key containing one of these is redacted too: secret_key, webhook_secret, password.
const REDACTED_FRAGMENTS: [&str; 2] = ["secret", "password"];

/// What the calls in progress are part of, kept in the context so the drivers needn't pass it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Scope {
    step: TraceStep,
    reference: Option<String>,
}

pub fn enabled() -> bool {
    gateways::keys().tracing
}

pub fn retention_days() -> u32 {
    gateways::keys().tracing_retention_days.max(1)
}

/// Run `work` as one step of a payment. The calls inside are traced under that step and tied
/// to the ledger row with that reference; an inner scope with no reference keeps the outer one.
pub async fn traced<T>(step: TraceStep, reference: Option<&str>, work: impl Future<Output = T>) -> T {
    let previous: Option<Scope> = context::get_hidden(SCOPE_KEY);
    let reference = reference
        .map(str::to_owned)
        .or_else(|| previous.as_ref().and_then(|scope| scope.reference.clone()));
    context::add_hidden(SCOPE_KEY, Scope { step, reference });

    // Boxed: the vendor calls inside are deep futures, and one more layer on top of a handler's
    // overflows the stack of a Windows test thread.
    let output = Box::pin(work).await;

    match previous {
        Some(previous) => context::add_hidden(SCOPE_KEY, previous),
        None => context::forget_hidden(SCOPE_KEY),
    }

    output
}

pub struct Call {
    pub vendor: PaymentVendor,
    pub method: String,
    /// Scheme, host and path. The query string goes in the context, redacted like the body.
    pub url: Option<String>,
    pub query: Vec<(String, String)>,
    pub request: Option<Vec<u8>>,
    pub status: Option<u16>,
    pub duration_ms: u32,
    pub succeeded: bool,
    pub message: Option<String>,
    pub response: Option<Vec<u8>>,
}

/// Write a trace row, if tracing is on. Never errs: a failure is logged and forgotten.
pub async fn record(call: Call) {
    if !enabled() {
        return;
    }

    if let Err(error) = write(call).await {
        tracing::warn!(%error, "payment trace could not be written");
    }
}

async fn write(call: Call) -> laravel::Result<()> {
    let scope: Option<Scope> = context::get_hidden(SCOPE_KEY);
    let transaction_id = match scope.as_ref().and_then(|scope| scope.reference.as_deref()) {
        Some(reference) => Transaction::first_where(Transaction::reference.eq(reference))
            .await?
            .map(|transaction| transaction.id),
        None => None,
    };

    let mut context = Map::new();
    if !call.query.is_empty() {
        let query: Map<String, Value> = call
            .query
            .into_iter()
            .map(|(key, value)| (key, Value::String(value)))
            .collect();
        context.insert("query".into(), redact(Value::Object(query)));
    }
    if let Some(body) = call.request.as_deref().and_then(decode) {
        context.insert("request".into(), redact(body));
    }
    if let Some(body) = call.response.as_deref().and_then(decode) {
        context.insert("response".into(), redact(body));
    }

    create!(PaymentTrace {
        transaction_id: transaction_id,
        vendor: call.vendor,
        step: scope.map_or(TraceStep::Other, |scope| scope.step),
        method: Some(call.method.to_uppercase()),
        endpoint: call.url.map(|url| limit(&url, 495)),
        http_status: call.status,
        duration_ms: Some(call.duration_ms),
        succeeded: call.succeeded,
        message: call.message.map(|message| limit(&message, 495)),
        context: (!context.is_empty()).then(|| Json(Value::Object(context))),
    })
    .await?;

    Ok(())
}

/// A body as JSON, or as a form (Stripe and the token calls send forms).
fn decode(body: &[u8]) -> Option<Value> {
    if body.is_empty() {
        return None;
    }

    if let Ok(json) = serde_json::from_slice::<Value>(body) {
        return Some(json);
    }

    std::str::from_utf8(body).ok()?;
    let form: Map<String, Value> = url::form_urlencoded::parse(body)
        .map(|(key, value)| (key.into_owned(), Value::String(value.into_owned())))
        .collect();

    (!form.is_empty()).then_some(Value::Object(form))
}

/// Every sensitive value replaced, at any depth.
pub fn redact(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| {
                    if is_sensitive(&key) {
                        (key, Value::String("[redacted]".into()))
                    } else {
                        (key, redact(value))
                    }
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.into_iter().map(redact).collect()),
        other => other,
    }
}

fn is_sensitive(key: &str) -> bool {
    let key = key.to_lowercase();
    // A form key like card[number] is judged by its first part...
    let base = key.split('[').next().unwrap_or(&key);

    REDACTED_KEYS.contains(&base) || REDACTED_FRAGMENTS.iter().any(|fragment| key.contains(fragment))
}

/// Delete traces older than the window, in bounded passes, and say how many went.
pub async fn prune(days: u32, chunk: u64, dry_run: bool) -> laravel::Result<u64> {
    let cutoff = laravel::now().minus(i64::from(days).days()).timestamp();
    let expired = || PaymentTrace::query().filter(PaymentTrace::created_at.lt(cutoff));

    if dry_run {
        return expired().count().await;
    }

    let mut deleted = 0;
    loop {
        let passed = expired().oldest(PaymentTrace::created_at).limit(chunk).delete().await?;
        deleted += passed;
        if passed < chunk {
            return Ok(deleted);
        }
    }
}

fn limit(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn credentials_and_card_fields_are_redacted_at_any_depth() {
        let redacted = redact(json!({
            "email": "ada@example.com",
            "authorization": { "authorization_code": "AUTH_x" },
            "data": [{ "account_number": "0123456789", "bank": "058" }],
            "webhook_secret": "whsec",
            "card[number]": "4242",
        }));

        assert_eq!(redacted["email"], "ada@example.com");
        assert_eq!(redacted["authorization"], "[redacted]");
        assert_eq!(redacted["data"][0]["account_number"], "[redacted]");
        assert_eq!(redacted["data"][0]["bank"], "058");
        assert_eq!(redacted["webhook_secret"], "[redacted]");
        assert_eq!(redacted["card[number]"], "[redacted]");
    }

    #[test]
    fn form_bodies_decode() {
        let decoded = decode(b"grant_type=client_credentials&line_items%5B0%5D%5Bquantity%5D=1").unwrap();

        assert_eq!(decoded["grant_type"], "client_credentials");
        assert_eq!(decoded["line_items[0][quantity]"], "1");
    }
}
