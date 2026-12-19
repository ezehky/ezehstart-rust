//! The vendor drivers. They only translate: each says what the vendor answered, in our terms,
//! and `actions::payments` decides what that means for the ledger.

mod paystack;
mod stripe;

use laravel::http::client;
use laravel::prelude::*;
use serde_json::Value;

use crate::config::services::PaymentKeys;
use crate::models::{PaymentVendor, TransactionStatus, WebhookTopic};

/// A vendor's refusal or an unreachable vendor, worded for the person who'll read it.
pub type Outcome<T> = Result<T, String>;

pub const UNREACHABLE: &str = "The payment provider could not be reached. Please try again.";

pub struct Checkout<'a> {
    pub reference: &'a str,
    pub description: &'a str,
    pub email: &'a str,
    pub amount: u64,
    pub currency: &'a str,
    pub callback_url: String,
    pub cancel_url: String,
    pub expires_in_minutes: u32,
}

pub struct Opened {
    pub url: String,
    pub gateway_id: Option<String>,
}

pub struct Verification {
    pub status: TransactionStatus,
    /// Minor units, as the vendor reported them.
    pub amount: Option<u64>,
    pub currency: Option<String>,
    /// What a refund is issued against.
    pub payment_id: Option<String>,
    pub channel: Option<String>,
    pub message: Option<String>,
    pub raw: Value,
}

pub struct RefundResult {
    pub status: TransactionStatus,
    pub refund_id: Option<String>,
    pub message: Option<String>,
    pub raw: Value,
}

pub struct Refund<'a> {
    pub payment_reference: &'a str,
    pub payment_id: Option<&'a str>,
    pub refund_reference: &'a str,
    pub amount: u64,
    pub currency: &'a str,
    pub reason: &'a str,
}

pub struct ParsedWebhook {
    pub event_key: String,
    pub event_name: Option<String>,
    pub topic: WebhookTopic,
    pub reference: Option<String>,
}

pub fn keys() -> PaymentKeys {
    let config = laravel::config();

    config.section::<PaymentKeys>().clone()
}

fn filled(value: &Option<String>) -> bool {
    value.as_deref().is_some_and(|value| !value.trim().is_empty())
}

/// Every key the vendor needs is set.
pub fn is_configured(vendor: PaymentVendor) -> bool {
    let keys = keys();

    match vendor {
        PaymentVendor::Manual => true,
        PaymentVendor::Paystack => filled(&keys.paystack_secret),
        PaymentVendor::Stripe => filled(&keys.stripe_secret) && filled(&keys.stripe_webhook_secret),
    }
}

/// Configured and switched on: what a checkout may offer.
pub fn is_available(vendor: PaymentVendor) -> bool {
    let keys = keys();
    let enabled = match vendor {
        PaymentVendor::Manual => false,
        PaymentVendor::Paystack => keys.paystack_enabled,
        PaymentVendor::Stripe => keys.stripe_enabled,
    };

    enabled && is_configured(vendor)
}

/// The vendors a checkout can go through, the configured default first.
pub fn available() -> Vec<PaymentVendor> {
    let default = PaymentVendor::from_key(&keys().default_vendor);
    let mut vendors: Vec<_> = PaymentVendor::GATEWAYS
        .into_iter()
        .filter(|vendor| is_available(*vendor))
        .collect();
    vendors.sort_by_key(|vendor| Some(*vendor) != default);

    vendors
}

pub async fn initialize(vendor: PaymentVendor, checkout: &Checkout<'_>) -> Outcome<Opened> {
    match vendor {
        PaymentVendor::Paystack => paystack::initialize(checkout).await,
        PaymentVendor::Stripe => stripe::initialize(checkout).await,
        PaymentVendor::Manual => Err("A bank transfer has no checkout.".into()),
    }
}

/// `gateway_id` is the vendor's checkout id, which Stripe needs; Paystack goes by our reference.
pub async fn verify(vendor: PaymentVendor, reference: &str, gateway_id: Option<&str>) -> Outcome<Verification> {
    match vendor {
        PaymentVendor::Paystack => paystack::verify(reference).await,
        PaymentVendor::Stripe => stripe::verify(gateway_id).await,
        PaymentVendor::Manual => Err("This is not a gateway payment.".into()),
    }
}

pub async fn refund(vendor: PaymentVendor, refund: &Refund<'_>) -> Outcome<RefundResult> {
    match vendor {
        PaymentVendor::Paystack => paystack::refund(refund).await,
        PaymentVendor::Stripe => stripe::refund(refund).await,
        PaymentVendor::Manual => Err("A bank transfer is paid back by hand.".into()),
    }
}

pub async fn refund_status(vendor: PaymentVendor, refund_id: Option<&str>) -> Outcome<RefundResult> {
    match vendor {
        PaymentVendor::Paystack => paystack::refund_status(refund_id).await,
        PaymentVendor::Stripe => stripe::refund_status(refund_id).await,
        PaymentVendor::Manual => Err("A bank transfer is paid back by hand.".into()),
    }
}

pub fn verify_webhook(vendor: PaymentVendor, body: &[u8], request: &Request) -> bool {
    match vendor {
        PaymentVendor::Paystack => paystack::verify_webhook(body, request.header("x-paystack-signature")),
        PaymentVendor::Stripe => stripe::verify_webhook(body, request.header("stripe-signature")),
        PaymentVendor::Manual => false,
    }
}

pub fn parse_webhook(vendor: PaymentVendor, body: &[u8], payload: &Value) -> ParsedWebhook {
    match vendor {
        PaymentVendor::Stripe => stripe::parse_webhook(body, payload),
        _ => paystack::parse_webhook(body, payload),
    }
}

/// What a vendor's error body says, or a plain fallback.
fn error_message(response: &client::Response) -> String {
    let body: Value = response.json().unwrap_or_default();

    [&body["message"], &body["error"]["message"], &body["error_description"]]
        .into_iter()
        .find_map(|value| value.as_str().filter(|message| !message.is_empty()))
        .unwrap_or(UNREACHABLE)
        .to_owned()
}

fn unreachable(vendor: PaymentVendor, error: impl std::fmt::Display) -> String {
    tracing::warn!(vendor = vendor.key(), %error, "payment vendor could not be reached");

    UNREACHABLE.to_owned()
}

/// A retried delivery is byte-for-byte the same, so the body's hash dedupes vendors that send
/// no event id of their own.
fn body_key(body: &[u8]) -> String {
    use sha2::{Digest, Sha256};

    hex::encode(Sha256::digest(body))
}

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// Paystack's scheme. Compares in constant time, so a forger learns nothing from how long a
/// refusal took.
fn sha512_signature_matches(key: &[u8], message: &[u8], signature_hex: &str) -> bool {
    use hmac::{Hmac, KeyInit, Mac};

    let (Ok(signature), Ok(mut mac)) = (
        hex::decode(signature_hex.trim()),
        Hmac::<sha2::Sha512>::new_from_slice(key),
    ) else {
        return false;
    };
    mac.update(message);

    mac.verify_slice(&signature).is_ok()
}

/// Stripe's scheme, in constant time likewise.
fn sha256_signature_matches(key: &[u8], message: &[u8], signature_hex: &str) -> bool {
    use hmac::{Hmac, KeyInit, Mac};

    let (Ok(signature), Ok(mut mac)) = (
        hex::decode(signature_hex.trim()),
        Hmac::<sha2::Sha256>::new_from_slice(key),
    ) else {
        return false;
    };
    mac.update(message);

    mac.verify_slice(&signature).is_ok()
}
