//! The vendor drivers. They only translate: each says what the vendor answered, in our terms,
//! and `actions::payments` decides what that means for the ledger.

mod bachs;
mod flutterwave;
mod korapay;
mod monnify;
mod opay;
mod paypal;
mod paystack;
mod stripe;

use laravel::http::client;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

use crate::actions::payment_traces;
use crate::config::services::PaymentKeys;
use crate::models::{
    PaymentSubaccount, PaymentVendor, SubscriptionInterval, SubscriptionStatus, TraceStep, TransactionStatus,
    WebhookTopic,
};

/// A vendor's refusal or an unreachable vendor, worded for the person who'll read it.
pub type Outcome<T> = Result<T, String>;

pub const UNREACHABLE: &str = "The payment provider could not be reached. Please try again.";

pub struct Checkout<'a> {
    pub reference: &'a str,
    pub description: &'a str,
    pub email: &'a str,
    pub name: &'a str,
    pub amount: u64,
    pub currency: &'a str,
    pub callback_url: String,
    pub cancel_url: String,
    pub expires_in_minutes: u32,
    /// The vendor's plan or price id when the checkout starts a subscription.
    pub plan: Option<&'a str>,
    /// The payee the vendor settles its share to; `payments::checkout` has already checked it
    /// belongs to this vendor.
    pub split: Option<&'a SubaccountDetails>,
}

/// A subaccount as the drivers send it. `subaccount_code` is empty until the vendor has made
/// one; everything else is what the vendor is told.
#[derive(Clone, Debug, Default)]
pub struct SubaccountDetails {
    pub vendor: PaymentVendor,
    pub business_name: String,
    pub description: Option<String>,
    pub subaccount_code: String,
    pub vendor_record_id: Option<String>,
    pub bank_code: String,
    pub bank_name: Option<String>,
    pub account_number: String,
    pub account_name: Option<String>,
    pub contact_email: Option<String>,
    pub contact_phone: Option<String>,
    pub currency: String,
    pub platform_bps: u32,
    pub is_active: bool,
}

impl From<&PaymentSubaccount> for SubaccountDetails {
    fn from(subaccount: &PaymentSubaccount) -> Self {
        SubaccountDetails {
            vendor: subaccount.vendor,
            business_name: subaccount.business_name.clone(),
            description: subaccount.description.clone(),
            subaccount_code: subaccount.subaccount_code.clone(),
            vendor_record_id: subaccount.vendor_record_id.clone(),
            bank_code: subaccount.bank_code.clone(),
            bank_name: subaccount.bank_name.clone(),
            account_number: subaccount.account_number.clone(),
            account_name: subaccount.account_name.clone(),
            contact_email: subaccount.contact_email.clone(),
            contact_phone: subaccount.contact_phone.clone(),
            currency: subaccount.currency.clone(),
            platform_bps: subaccount.platform_bps,
            is_active: subaccount.is_active,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bank {
    pub code: String,
    pub name: String,
}

/// What the vendor answered for a subaccount it created or changed.
pub struct VendorSubaccount {
    pub subaccount_code: String,
    pub vendor_record_id: Option<String>,
    pub account_name: Option<String>,
    pub bank_name: Option<String>,
}

/// The site's share as a percentage, as the vendors write it: 1250 becomes 12.5.
fn platform_percent(subaccount: &SubaccountDetails) -> f64 {
    f64::from(subaccount.platform_bps.min(10_000)) / 100.0
}

/// What the payee keeps, for the vendors that count the split from the payee's side.
fn payee_percent(subaccount: &SubaccountDetails) -> f64 {
    f64::from(10_000 - subaccount.platform_bps.min(10_000)) / 100.0
}

/// The banks a subaccount on this vendor can be settled to, in the currency given.
pub async fn banks(vendor: PaymentVendor, currency: &str) -> Outcome<Vec<Bank>> {
    payment_traces::traced(TraceStep::Subaccount, None, async {
        match vendor {
            PaymentVendor::Paystack => paystack::banks(currency).await,
            PaymentVendor::Flutterwave => flutterwave::banks().await,
            PaymentVendor::Monnify => monnify::banks().await,
            _ => Err(no_subaccounts(vendor)),
        }
    })
    .await
}

pub async fn create_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    payment_traces::traced(TraceStep::Subaccount, None, async {
        match subaccount.vendor {
            PaymentVendor::Paystack => paystack::create_subaccount(subaccount).await,
            PaymentVendor::Flutterwave => flutterwave::create_subaccount(subaccount).await,
            PaymentVendor::Monnify => monnify::create_subaccount(subaccount).await,
            vendor => Err(no_subaccounts(vendor)),
        }
    })
    .await
}

pub async fn update_subaccount(subaccount: &SubaccountDetails) -> Outcome<VendorSubaccount> {
    payment_traces::traced(TraceStep::Subaccount, None, async {
        match subaccount.vendor {
            PaymentVendor::Paystack => paystack::update_subaccount(subaccount).await,
            PaymentVendor::Flutterwave => flutterwave::update_subaccount(subaccount).await,
            PaymentVendor::Monnify => monnify::update_subaccount(subaccount).await,
            vendor => Err(no_subaccounts(vendor)),
        }
    })
    .await
}

fn no_subaccounts(vendor: PaymentVendor) -> String {
    format!("{} has no subaccounts.", vendor.label())
}

/// The vendor's bank list as `Bank`s, leaving out entries with no code.
fn bank_list(items: &Value, active: impl Fn(&Value) -> bool) -> Vec<Bank> {
    items
        .as_array()
        .into_iter()
        .flatten()
        .filter(|bank| active(bank))
        .filter_map(|bank| {
            Some(Bank {
                code: text(&bank["code"])?,
                name: text(&bank["name"]).unwrap_or_default(),
            })
        })
        .collect()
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
    /// What a subscription checkout started, where the vendor already knows.
    pub subscription_id: Option<String>,
    pub customer_id: Option<String>,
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
    /// The vendor's checkout id for the payment, Monnify's fallback when no payment id came back.
    pub checkout_id: Option<&'a str>,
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

/// One of a plan's prices, to be created on the vendor.
pub struct PlanSync<'a> {
    pub name: &'a str,
    pub description: &'a str,
    pub amount: u64,
    pub currency: &'a str,
    pub interval: SubscriptionInterval,
    pub plan_id: u64,
    pub price_id: u64,
    /// A product an earlier price already made, which Stripe hangs a new price off.
    pub product_id: Option<&'a str>,
}

pub struct SyncedPlan {
    pub vendor_plan_id: String,
    pub vendor_product_id: Option<String>,
}

/// What finds a subscription on the vendor. Paystack starts one after the first charge with
/// no id of ours on it, so before the id is known it's found by customer and plan.
pub struct SubscriptionLookup<'a> {
    pub vendor_subscription_id: Option<&'a str>,
    pub customer_id: Option<&'a str>,
    pub vendor_plan_id: Option<&'a str>,
}

pub struct SubscriptionState {
    pub status: SubscriptionStatus,
    pub vendor_subscription_id: Option<String>,
    pub period_ends_at: Option<Timestamp>,
    pub cancel_at_period_end: bool,
    pub token: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubscriptionEventKind {
    Renewed,
    PaymentFailed,
    Changed,
}

pub struct SubscriptionEvent {
    pub kind: SubscriptionEventKind,
    pub vendor_subscription_id: Option<String>,
    pub customer_email: Option<String>,
    pub vendor_plan_id: Option<String>,
    /// The vendor's id for a renewal charge: what `verify_renewal` asks about.
    pub payment_id: Option<String>,
    pub period_ends_at: Option<Timestamp>,
    pub token: Option<String>,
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
        PaymentVendor::Flutterwave => filled(&keys.flutterwave_secret) && filled(&keys.flutterwave_webhook_hash),
        PaymentVendor::Paypal => {
            filled(&keys.paypal_client_id) && filled(&keys.paypal_secret) && filled(&keys.paypal_webhook_id)
        }
        PaymentVendor::Opay => filled(&keys.opay_merchant_id) && filled(&keys.opay_public) && filled(&keys.opay_secret),
        PaymentVendor::Monnify => {
            filled(&keys.monnify_api_key) && filled(&keys.monnify_secret) && filled(&keys.monnify_contract_code)
        }
        PaymentVendor::Korapay => filled(&keys.korapay_secret),
        // A webhook secret only exists once an endpoint is registered, which a local site can't
        // have; there the callback and the sweep confirm payments on their own...
        PaymentVendor::Bachs => filled(&keys.bachs_secret) && (is_local() || filled(&keys.bachs_webhook_secret)),
    }
}

fn is_local() -> bool {
    use laravel::config::app::Environment;

    matches!(laravel::config().app.env, Environment::Local | Environment::Testing)
}

/// Configured and switched on: what a checkout may offer.
pub fn is_available(vendor: PaymentVendor) -> bool {
    let keys = keys();
    let enabled = match vendor {
        PaymentVendor::Manual => false,
        PaymentVendor::Paystack => keys.paystack_enabled,
        PaymentVendor::Stripe => keys.stripe_enabled,
        PaymentVendor::Flutterwave => keys.flutterwave_enabled,
        PaymentVendor::Paypal => keys.paypal_enabled,
        PaymentVendor::Opay => keys.opay_enabled,
        PaymentVendor::Monnify => keys.monnify_enabled,
        PaymentVendor::Korapay => keys.korapay_enabled,
        PaymentVendor::Bachs => keys.bachs_enabled,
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
    payment_traces::traced(TraceStep::Initialize, Some(checkout.reference), async {
        if checkout.plan.is_some() && !vendor.bills_subscriptions() {
            return Err(format!("{} doesn't bill subscriptions.", vendor.label()));
        }

        if checkout
            .split
            .is_some_and(|subaccount| subaccount.vendor != vendor || !vendor.splits_payments())
        {
            return Err(format!("{} cannot split this payment.", vendor.label()));
        }

        match vendor {
            PaymentVendor::Paystack => paystack::initialize(checkout).await,
            PaymentVendor::Stripe => stripe::initialize(checkout).await,
            PaymentVendor::Flutterwave => flutterwave::initialize(checkout).await,
            PaymentVendor::Paypal => paypal::initialize(checkout).await,
            PaymentVendor::Opay => opay::initialize(checkout).await,
            PaymentVendor::Monnify => monnify::initialize(checkout).await,
            PaymentVendor::Korapay => korapay::initialize(checkout).await,
            PaymentVendor::Bachs => bachs::initialize(checkout).await,
            PaymentVendor::Manual => Err("A bank transfer has no checkout.".into()),
        }
    })
    .await
}

/// `gateway_id` is the vendor's checkout id, which Stripe, PayPal and Bachs go by; the rest
/// find the payment by our reference. `subscription` says the checkout started one, which
/// PayPal answers as a subscription to approve rather than an order to capture.
pub async fn verify(
    vendor: PaymentVendor,
    reference: &str,
    gateway_id: Option<&str>,
    subscription: bool,
) -> Outcome<Verification> {
    payment_traces::traced(TraceStep::Verify, Some(reference), async {
        match vendor {
            PaymentVendor::Paystack => paystack::verify(reference).await,
            PaymentVendor::Stripe => stripe::verify(gateway_id).await,
            PaymentVendor::Flutterwave => flutterwave::verify(reference).await,
            PaymentVendor::Paypal if subscription => paypal::verify_subscription_checkout(gateway_id).await,
            PaymentVendor::Paypal => paypal::verify(gateway_id, reference).await,
            PaymentVendor::Opay => opay::verify(reference).await,
            PaymentVendor::Monnify => monnify::verify(reference).await,
            PaymentVendor::Korapay => korapay::verify(reference).await,
            PaymentVendor::Bachs => bachs::verify(gateway_id).await,
            PaymentVendor::Manual => Err("This is not a gateway payment.".into()),
        }
    })
    .await
}

pub async fn refund(vendor: PaymentVendor, refund: &Refund<'_>) -> Outcome<RefundResult> {
    payment_traces::traced(TraceStep::Refund, Some(refund.refund_reference), async {
        match vendor {
            PaymentVendor::Paystack => paystack::refund(refund).await,
            PaymentVendor::Stripe => stripe::refund(refund).await,
            PaymentVendor::Flutterwave => flutterwave::refund(refund).await,
            PaymentVendor::Paypal => paypal::refund(refund).await,
            PaymentVendor::Opay => opay::refund(refund).await,
            PaymentVendor::Monnify => monnify::refund(refund).await,
            PaymentVendor::Korapay => korapay::refund(refund).await,
            PaymentVendor::Bachs => bachs::refund(refund).await,
            PaymentVendor::Manual => Err("A bank transfer is paid back by hand.".into()),
        }
    })
    .await
}

/// `refund_id` is the vendor's id for the refund; Korapay, Monnify and OPay look it up by our
/// refund's reference instead.
pub async fn refund_status(vendor: PaymentVendor, refund_id: Option<&str>, reference: &str) -> Outcome<RefundResult> {
    payment_traces::traced(TraceStep::Refund, Some(reference), async {
        match vendor {
            PaymentVendor::Paystack => paystack::refund_status(refund_id).await,
            PaymentVendor::Stripe => stripe::refund_status(refund_id).await,
            PaymentVendor::Flutterwave => flutterwave::refund_status(refund_id).await,
            PaymentVendor::Paypal => paypal::refund_status(refund_id).await,
            PaymentVendor::Opay => opay::refund_status(reference).await,
            PaymentVendor::Monnify => monnify::refund_status(reference).await,
            PaymentVendor::Korapay => korapay::refund_status(reference).await,
            PaymentVendor::Bachs => bachs::refund_status(refund_id).await,
            PaymentVendor::Manual => Err("A bank transfer is paid back by hand.".into()),
        }
    })
    .await
}

pub async fn sync_plan(vendor: PaymentVendor, plan: &PlanSync<'_>) -> Outcome<SyncedPlan> {
    payment_traces::traced(TraceStep::Subscription, None, async {
        match vendor {
            PaymentVendor::Paystack => paystack::sync_plan(plan).await,
            PaymentVendor::Stripe => stripe::sync_plan(plan).await,
            PaymentVendor::Flutterwave => flutterwave::sync_plan(plan).await,
            PaymentVendor::Paypal => paypal::sync_plan(plan).await,
            _ => Err(no_subscriptions(vendor)),
        }
    })
    .await
}

pub async fn fetch_subscription(vendor: PaymentVendor, lookup: &SubscriptionLookup<'_>) -> Outcome<SubscriptionState> {
    payment_traces::traced(TraceStep::Subscription, None, async {
        match vendor {
            PaymentVendor::Paystack => paystack::fetch_subscription(lookup).await,
            PaymentVendor::Stripe => stripe::fetch_subscription(lookup.vendor_subscription_id).await,
            PaymentVendor::Flutterwave => flutterwave::fetch_subscription(lookup).await,
            PaymentVendor::Paypal => paypal::fetch_subscription(lookup.vendor_subscription_id).await,
            _ => Err(no_subscriptions(vendor)),
        }
    })
    .await
}

/// Stop the renewals. The paid time runs out on our own clock: no vendor refunds a period.
/// `token` is Paystack's email token; the others go by the id alone.
pub async fn cancel_subscription(vendor: PaymentVendor, id: &str, token: Option<&str>) -> Outcome<()> {
    payment_traces::traced(TraceStep::Subscription, None, async {
        match vendor {
            PaymentVendor::Paystack => paystack::toggle_subscription(id, token, false).await,
            PaymentVendor::Stripe => stripe::set_cancel_at_period_end(id, true).await,
            PaymentVendor::Flutterwave => flutterwave::toggle_subscription(id, false).await,
            PaymentVendor::Paypal => paypal::cancel_subscription(id).await,
            _ => Err(no_subscriptions(vendor)),
        }
    })
    .await
}

pub async fn resume_subscription(vendor: PaymentVendor, id: &str, token: Option<&str>) -> Outcome<()> {
    payment_traces::traced(TraceStep::Subscription, None, async {
        match vendor {
            PaymentVendor::Paystack => paystack::toggle_subscription(id, token, true).await,
            PaymentVendor::Stripe => stripe::set_cancel_at_period_end(id, false).await,
            PaymentVendor::Flutterwave => flutterwave::toggle_subscription(id, true).await,
            PaymentVendor::Paypal => Err(
                "PayPal cannot switch a cancelled subscription back on. Subscribe again once the current period ends."
                    .into(),
            ),
            _ => Err(no_subscriptions(vendor)),
        }
    })
    .await
}

pub fn parse_subscription_event(vendor: PaymentVendor, event_name: &str, payload: &Value) -> Option<SubscriptionEvent> {
    match vendor {
        PaymentVendor::Paystack => paystack::parse_subscription_event(event_name, payload),
        PaymentVendor::Stripe => stripe::parse_subscription_event(event_name, payload),
        PaymentVendor::Flutterwave => flutterwave::parse_subscription_event(event_name, payload),
        PaymentVendor::Paypal => paypal::parse_subscription_event(event_name, payload),
        _ => None,
    }
}

/// Ask the vendor about one renewal charge by its own id: the webhook said it was paid, and
/// this is where that is checked.
pub async fn verify_renewal(vendor: PaymentVendor, payment_id: &str) -> Outcome<Verification> {
    payment_traces::traced(TraceStep::Verify, None, async {
        match vendor {
            PaymentVendor::Paystack => paystack::verify(payment_id).await,
            PaymentVendor::Stripe => stripe::verify_invoice(payment_id).await,
            PaymentVendor::Flutterwave => flutterwave::verify_charge(payment_id).await,
            PaymentVendor::Paypal => paypal::verify_sale(payment_id).await,
            _ => Err(no_subscriptions(vendor)),
        }
    })
    .await
}

fn no_subscriptions(vendor: PaymentVendor) -> String {
    format!("{} doesn't bill subscriptions.", vendor.label())
}

/// Async because PayPal checks a signature by asking PayPal.
pub async fn verify_webhook(vendor: PaymentVendor, body: &[u8], request: &Request) -> bool {
    payment_traces::traced(TraceStep::Webhook, None, async {
        match vendor {
            PaymentVendor::Paystack => paystack::verify_webhook(body, request.header("x-paystack-signature")),
            PaymentVendor::Stripe => stripe::verify_webhook(body, request.header("stripe-signature")),
            PaymentVendor::Flutterwave => flutterwave::verify_webhook(request.header("verif-hash")),
            PaymentVendor::Paypal => paypal::verify_webhook(body, request).await,
            PaymentVendor::Opay => opay::verify_webhook(body),
            PaymentVendor::Monnify => monnify::verify_webhook(body, request.header("monnify-signature")),
            PaymentVendor::Korapay => korapay::verify_webhook(body, request.header("x-korapay-signature")),
            PaymentVendor::Bachs => bachs::verify_webhook(body, request),
            PaymentVendor::Manual => false,
        }
    })
    .await
}

pub fn parse_webhook(vendor: PaymentVendor, body: &[u8], payload: &Value) -> ParsedWebhook {
    match vendor {
        PaymentVendor::Stripe => stripe::parse_webhook(body, payload),
        PaymentVendor::Flutterwave => flutterwave::parse_webhook(body, payload),
        PaymentVendor::Paypal => paypal::parse_webhook(body, payload),
        PaymentVendor::Opay => opay::parse_webhook(body, payload),
        PaymentVendor::Monnify => monnify::parse_webhook(body, payload),
        PaymentVendor::Korapay => korapay::parse_webhook(body, payload),
        PaymentVendor::Bachs => bachs::parse_webhook(body, payload),
        PaymentVendor::Paystack | PaymentVendor::Manual => paystack::parse_webhook(body, payload),
    }
}

/// Where a vendor posts its webhooks, for the vendors told it per checkout.
fn webhook_url(vendor: PaymentVendor) -> String {
    laravel::url::to(&format!("/webhooks/payments/{}", vendor.key()))
}

/// Minor units as the major-unit number most vendors take: 5000 becomes 50.0.
fn major(minor: u64) -> Value {
    serde_json::Number::from_f64(minor as f64 / 100.0).map_or(Value::Null, Value::Number)
}

/// Minor units as a decimal string, for the vendors that refuse floats: 5000 becomes "50.00".
fn major_text(minor: u64) -> String {
    format!("{}.{:02}", minor / 100, minor % 100)
}

/// A major-unit amount a vendor reported, as a number or a string, back in minor units.
fn minor_from(value: &Value) -> Option<u64> {
    let major = match value {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse::<f64>().ok()?,
        _ => return None,
    };

    (major >= 0.0).then(|| (major * 100.0).round() as u64)
}

/// A vendor's OAuth-style access token, cached until a minute before it lapses. Keyed by a hash
/// of the credential, so swapping sandbox keys for live ones never reuses the old token.
async fn cached_token(
    vendor: PaymentVendor,
    credential: &str,
    fetch: impl AsyncFnOnce() -> Outcome<(String, i64)>,
) -> Outcome<String> {
    let key = format!(
        "payments:{}:token:{}",
        vendor.key(),
        &body_key(credential.as_bytes())[..16]
    );

    if let Ok(Some(token)) = laravel::cache::get::<String>(&key).await {
        return Ok(token);
    }

    let (token, expires_in) = payment_traces::traced(TraceStep::Authenticate, None, fetch()).await?;
    if let Err(error) = laravel::cache::put(&key, &token, (expires_in - 60).max(60).seconds()).await {
        tracing::warn!(vendor = vendor.key(), %error, "payment token could not be cached");
    }

    Ok(token)
}

fn take(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// What a vendor's error body says, or a plain fallback.
fn error_message(response: &client::Response) -> String {
    let body: Value = response.json().unwrap_or_default();

    [
        &body["detail"],
        &body["responseMessage"],
        &body["details"][0]["description"],
        &body["message"],
        &body["error"]["message"],
        &body["error_description"],
    ]
    .into_iter()
    .find_map(|value| value.as_str().filter(|message| !message.is_empty()))
    .unwrap_or(UNREACHABLE)
    .to_owned()
}

/// Send one request to a vendor, traced. Every driver's calls come through here, so a vendor
/// that couldn't be reached reads the same everywhere.
async fn call(vendor: PaymentVendor, request: client::PendingRequest) -> Outcome<client::Response> {
    let method = request.method().to_string();
    let url = request.url().ok();
    let body = request.body_bytes().map(|bytes| bytes.to_vec());
    let started = std::time::Instant::now();

    let result = request.await;
    let duration_ms = u32::try_from(started.elapsed().as_millis()).unwrap_or(u32::MAX);
    let (status, succeeded, message, response) = match &result {
        Ok(response) => (
            Some(response.status().as_u16()),
            response.successful(),
            (!response.successful()).then(|| error_message(response)),
            Some(response.bytes().to_vec()),
        ),
        Err(error) => (None, false, Some(error.to_string()), None),
    };

    payment_traces::record(payment_traces::Call {
        vendor,
        method,
        url: url
            .as_ref()
            .map(|url| format!("{}{}", url.origin().ascii_serialization(), url.path())),
        query: url
            .as_ref()
            .map(|url| {
                url.query_pairs()
                    .map(|(key, value)| (key.into_owned(), value.into_owned()))
                    .collect()
            })
            .unwrap_or_default(),
        request: body,
        status,
        duration_ms,
        succeeded,
        message,
        response,
    })
    .await;

    result.map_err(|error| unreachable(vendor, error))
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

/// Compares two secrets in constant time, so a forger learns nothing from the timing.
fn same_secret(expected: &str, given: &str) -> bool {
    let (expected, given) = (expected.as_bytes(), given.as_bytes());

    expected.len() == given.len() && expected.iter().zip(given).fold(0u8, |diff, (a, b)| diff | (a ^ b)) == 0
}

/// HMAC-SHA512 in hex, for the vendors that sign requests rather than check them.
fn sha512_hex(key: &[u8], message: &[u8]) -> String {
    use hmac::{Hmac, KeyInit, Mac};

    let mut mac = Hmac::<sha2::Sha512>::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(message);

    hex::encode(mac.finalize().into_bytes())
}

/// OPay's callback scheme: SHA3-512, not SHA-512.
fn sha3_512_signature_matches(key: &[u8], message: &[u8], signature_hex: &str) -> bool {
    use hmac::{Hmac, KeyInit, Mac};

    let (Ok(signature), Ok(mut mac)) = (
        hex::decode(signature_hex.trim()),
        Hmac::<sha3::Sha3_512>::new_from_slice(key),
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
