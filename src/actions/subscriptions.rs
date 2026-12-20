//! Subscriptions. The vendor owns the schedule and the retries; this keeps a `Subscription` row
//! in step with it and writes a ledger row for every payment.
//!
//! - Access is asked of a feature (`allows`, `limit_for`), never of a plan's name. A plan that
//!   includes another grants everything in it, the more generous limit winning.
//! - An account with no subscription is on the free plan, if there is one.
//! - A trial is card-less, has no vendor, and is offered once per account.
//! - The first payment is a normal gateway checkout settled through `payments::verify`; its
//!   confirmation activates the subscription. Renewals arrive by webhook and are verified
//!   with the vendor before a row is written, the same short-or-wrong-currency hold applying.

use std::collections::HashMap;

use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::actions::currencies;
use crate::actions::gateways::{
    self, Checkout, Outcome, PlanSync, SubscriptionEvent, SubscriptionEventKind, SubscriptionLookup, SubscriptionState,
};
use crate::actions::ledger::{self, NewTransaction};
use crate::actions::payments::{self, Started};
use crate::events::{
    PaymentFailed, PaymentNeedsReview, SubscriptionCancelled, SubscriptionEnded, SubscriptionPaymentFailed,
    SubscriptionRenewed, SubscriptionResumed, SubscriptionStarted,
};
use crate::models::{
    PaymentVendor, PaymentWebhook, Subscription, SubscriptionFeature, SubscriptionInterval, SubscriptionPlan,
    SubscriptionPlanFeature, SubscriptionPlanPrice, SubscriptionPlanVendor, SubscriptionStatus, Transaction,
    TransactionGateway, TransactionGroup, TransactionStatus, TransactionType, TransactionVia, TransactionWallet, User,
};

/// The `transactionable_type` of a subscription's payments.
pub const SUBSCRIPTION: &str = "subscription";

/// How deep a chain of included plans is followed, against a loop someone saved by hand.
const MAX_CHAIN: usize = 10;

/// Every plan with its prices and features. The tables are small and read whole, so the
/// included-plan chains resolve in memory.
pub struct Catalog {
    pub plans: Vec<SubscriptionPlan>,
    pub prices: Vec<SubscriptionPlanPrice>,
    pub features: Vec<SubscriptionPlanFeature>,
}

impl Catalog {
    pub async fn load() -> laravel::Result<Self> {
        let mut catalog = Self {
            plans: SubscriptionPlan::query().order_by(SubscriptionPlan::id).get().await?,
            prices: SubscriptionPlanPrice::query().get().await?,
            features: SubscriptionPlanFeature::query().get().await?,
        };

        let order: HashMap<u64, (bool, u64)> = catalog
            .plans
            .iter()
            .map(|plan| {
                let base = catalog.base_price(plan.id).map_or(0, |price| price.amount);
                (plan.id, (!plan.is_free, base))
            })
            .collect();
        // Cheapest first, the free plan ahead of all...
        catalog.plans.sort_by_key(|plan| order[&plan.id]);

        Ok(catalog)
    }

    pub fn plan(&self, id: u64) -> Option<&SubscriptionPlan> {
        self.plans.iter().find(|plan| plan.id == id)
    }

    /// The plans a member may pick from, cheapest first.
    pub fn offered(&self) -> impl Iterator<Item = &SubscriptionPlan> {
        self.plans.iter().filter(|plan| plan.is_active)
    }

    pub fn free_plan(&self) -> Option<&SubscriptionPlan> {
        self.offered().find(|plan| plan.is_free)
    }

    /// Shortest interval first.
    pub fn active_prices(&self, plan_id: u64) -> Vec<&SubscriptionPlanPrice> {
        let mut prices: Vec<_> = self
            .prices
            .iter()
            .filter(|price| price.subscription_plan_id == plan_id && price.is_active)
            .collect();
        prices.sort_by_key(|price| price.billing_interval);

        prices
    }

    pub fn price_for(&self, plan_id: u64, interval: SubscriptionInterval) -> Option<&SubscriptionPlanPrice> {
        self.active_prices(plan_id)
            .into_iter()
            .find(|price| price.billing_interval == interval)
    }

    pub fn base_price(&self, plan_id: u64) -> Option<&SubscriptionPlanPrice> {
        self.active_prices(plan_id).into_iter().next()
    }

    /// Every interval some offered plan is sold at, shortest first.
    pub fn intervals(&self) -> Vec<SubscriptionInterval> {
        let mut intervals: Vec<_> = self
            .offered()
            .filter(|plan| !plan.is_free)
            .flat_map(|plan| self.active_prices(plan.id))
            .map(|price| price.billing_interval)
            .collect();
        intervals.sort();
        intervals.dedup();

        intervals
    }

    /// The plans this one includes, nearest first.
    pub fn included_chain(&self, plan_id: u64) -> Vec<&SubscriptionPlan> {
        let mut chain = Vec::new();
        let mut seen = vec![plan_id];
        let mut next = self.plan(plan_id).and_then(|plan| plan.includes_plan_id);

        while let Some(id) = next {
            if seen.contains(&id) || chain.len() >= MAX_CHAIN {
                break;
            }
            let Some(plan) = self.plan(id) else { break };
            chain.push(plan);
            seen.push(id);
            next = plan.includes_plan_id;
        }

        chain
    }

    /// Every feature the plan grants, its own and its included plans', with the more generous
    /// limit where two give the same one. A missing limit is unlimited.
    pub fn granted(&self, plan_id: u64) -> HashMap<SubscriptionFeature, Option<u64>> {
        let mut granted = HashMap::new();
        let plans: Vec<u64> = std::iter::once(plan_id)
            .chain(self.included_chain(plan_id).iter().map(|plan| plan.id))
            .collect();

        for id in plans {
            for row in self.features.iter().filter(|row| row.subscription_plan_id == id) {
                granted
                    .entry(row.feature)
                    .and_modify(|limit| *limit = more_generous(*limit, row.feature_limit))
                    .or_insert(row.feature_limit);
            }
        }

        granted
    }

    /// The lines on a pricing card: what this plan adds over the one it includes.
    pub fn feature_lines(&self, plan_id: u64) -> Vec<String> {
        let inherited = self
            .plan(plan_id)
            .and_then(|plan| plan.includes_plan_id)
            .map(|id| self.granted(id))
            .unwrap_or_default();

        SubscriptionFeature::ALL
            .into_iter()
            .filter_map(|feature| {
                let row = self
                    .features
                    .iter()
                    .find(|row| row.subscription_plan_id == plan_id && row.feature == feature)?;
                let already_had = inherited
                    .get(&feature)
                    .is_some_and(|had| !feature.is_limit() || more_generous(*had, row.feature_limit) == *had);

                (!already_had).then(|| feature.display_line(row.feature_limit))
            })
            .collect()
    }
}

fn more_generous(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        _ => None,
    }
}

/// The subscription giving the account access now, if any: a trial counts while it runs.
pub async fn access_for(user_id: u64) -> laravel::Result<Option<Subscription>> {
    Ok(Subscription::query()
        .filter(Subscription::user_id.eq(user_id))
        .filter(Subscription::status.is_in(SubscriptionStatus::CURRENT))
        .order_by(Subscription::id.desc())
        .get()
        .await?
        .into_iter()
        .find(Subscription::grants_access))
}

/// The plan the account is on: its subscription's, or the free plan.
pub async fn plan_for(user_id: u64, catalog: &Catalog) -> laravel::Result<Option<u64>> {
    Ok(match access_for(user_id).await? {
        Some(subscription) => Some(subscription.subscription_plan_id),
        None => catalog.free_plan().map(|plan| plan.id),
    })
}

pub async fn allows(user_id: u64, feature: SubscriptionFeature) -> laravel::Result<bool> {
    let catalog = Catalog::load().await?;

    Ok(plan_for(user_id, &catalog)
        .await?
        .is_some_and(|plan| catalog.granted(plan).contains_key(&feature)))
}

/// How many the account may have. None is unlimited; zero is not granted at all.
pub async fn limit_for(user_id: u64, feature: SubscriptionFeature) -> laravel::Result<Option<u64>> {
    let catalog = Catalog::load().await?;

    Ok(match plan_for(user_id, &catalog).await? {
        Some(plan) => catalog.granted(plan).get(&feature).copied().unwrap_or(Some(0)),
        None => Some(0),
    })
}

/// A trial is the only subscription with no vendor.
pub async fn has_used_trial(user_id: u64) -> laravel::Result<bool> {
    Subscription::query()
        .filter(Subscription::user_id.eq(user_id))
        .filter(Subscription::vendor.is_null())
        .exists()
        .await
}

/// The switched-on vendors whose drivers bill subscriptions.
pub fn vendor_options() -> Vec<PaymentVendor> {
    gateways::available()
        .into_iter()
        .filter(|vendor| vendor.bills_subscriptions())
        .collect()
}

pub async fn subscribe_blocked_reason(
    user: &User,
    plan: &SubscriptionPlan,
    price: &SubscriptionPlanPrice,
    vendor: PaymentVendor,
) -> laravel::Result<Option<&'static str>> {
    let access = access_for(user.id).await?;

    Ok(if !plan.is_active || !price.is_active {
        Some("That plan is not available.")
    } else if plan.is_free {
        Some("That plan is free, so there is nothing to subscribe to.")
    } else if !vendor_options().contains(&vendor) {
        Some("That payment method cannot take subscriptions.")
    } else if access.is_some_and(|access| !access.is_trial()) {
        Some("You already have an active subscription. Cancel it before starting another.")
    } else {
        None
    })
}

pub async fn trial_blocked_reason(user: &User, plan: &SubscriptionPlan) -> laravel::Result<Option<&'static str>> {
    Ok(if !plan.is_active {
        Some("That plan is not available.")
    } else if !plan.has_trial() {
        Some("That plan has no free trial.")
    } else if has_used_trial(user.id).await? {
        Some("You have already had a free trial.")
    } else if access_for(user.id).await?.is_some() {
        Some("You already have an active subscription.")
    } else {
        None
    })
}

pub async fn start_trial(user: &User, plan: &SubscriptionPlan) -> laravel::Result<Outcome<Subscription>> {
    if let Some(blocked) = trial_blocked_reason(user, plan).await? {
        return Ok(Err(blocked.into()));
    }

    let subscription = create!(Subscription {
        user_id: user.id,
        subscription_plan_id: plan.id,
        amount: 0_u64,
        currency: currencies::default_code().await?,
        status: SubscriptionStatus::Trialing,
        current_period_ends_at: Some(laravel::now().plus(i64::from(plan.trial_days).days()).timestamp()),
    })
    .await?;

    SubscriptionStarted {
        subscription_id: subscription.id,
    }
    .dispatch()
    .await?;

    Ok(Ok(subscription))
}

/// The price's copy on the vendor, made on first use. A changed price had its copy emptied, so
/// it's made again; Stripe hangs the new price off the product it already has.
async fn vendor_plan(
    plan: &SubscriptionPlan,
    price: &SubscriptionPlanPrice,
    vendor: PaymentVendor,
) -> laravel::Result<Outcome<SubscriptionPlanVendor>> {
    let existing = SubscriptionPlanVendor::query()
        .filter(SubscriptionPlanVendor::subscription_plan_price_id.eq(price.id))
        .filter(SubscriptionPlanVendor::vendor.eq(vendor))
        .first()
        .await?;

    if let Some(existing) = &existing
        && !existing.vendor_plan_id.is_empty()
    {
        return Ok(Ok(existing.clone()));
    }

    let product = match existing.as_ref().and_then(|row| row.vendor_product_id.clone()) {
        Some(product) => Some(product),
        None => SubscriptionPlanVendor::query()
            .filter(SubscriptionPlanVendor::subscription_plan_id.eq(plan.id))
            .filter(SubscriptionPlanVendor::vendor.eq(vendor))
            .filter(SubscriptionPlanVendor::vendor_product_id.is_not_null())
            .first()
            .await?
            .and_then(|row| row.vendor_product_id),
    };

    let name = format!("{} ({})", plan.name, price.billing_interval.label().to_lowercase());
    let synced = gateways::sync_plan(
        vendor,
        &PlanSync {
            name: &name,
            description: plan.description.as_deref().unwrap_or_default(),
            amount: price.amount,
            currency: &price.currency,
            interval: price.billing_interval,
            plan_id: plan.id,
            price_id: price.id,
            product_id: product.as_deref(),
        },
    )
    .await;

    let synced = match synced {
        Ok(synced) => synced,
        Err(reason) => return Ok(Err(reason)),
    };

    let row = match existing {
        Some(mut row) => {
            update!(row {
                vendor_plan_id: synced.vendor_plan_id,
                vendor_product_id: synced.vendor_product_id,
            })
            .await?;
            row
        }
        None => {
            create!(SubscriptionPlanVendor {
                subscription_plan_id: plan.id,
                subscription_plan_price_id: price.id,
                vendor,
                vendor_plan_id: synced.vendor_plan_id,
                vendor_product_id: synced.vendor_product_id,
            })
            .await?
        }
    };

    Ok(Ok(row))
}

/// A vendor's plan has its amount fixed, so a changed price is copied afresh on next use.
pub async fn price_changed(price_id: u64) -> laravel::Result<()> {
    update!(SubscriptionPlanVendor::query().filter(SubscriptionPlanVendor::subscription_plan_price_id.eq(price_id)) {
        vendor_plan_id: "",
    })
    .await?;

    Ok(())
}

/// Write a pending subscription and the processing row for its first payment, and open the
/// vendor's checkout for it. No processing fee: that goes on one-off purchases only.
pub async fn subscribe(
    user: &User,
    price: &SubscriptionPlanPrice,
    vendor: PaymentVendor,
) -> laravel::Result<Outcome<Started>> {
    let plan = SubscriptionPlan::find_or_fail(price.subscription_plan_id).await?;

    if let Some(blocked) = subscribe_blocked_reason(user, &plan, price, vendor).await? {
        return Ok(Err(blocked.into()));
    }

    let vendor_plan = match vendor_plan(&plan, price, vendor).await? {
        Ok(vendor_plan) => vendor_plan,
        Err(reason) => return Ok(Err(reason)),
    };

    let expires_in_minutes = gateways::keys().checkout_expiry_minutes.max(5);
    let description = format!(
        "{} subscription ({})",
        plan.name,
        price.billing_interval.label().to_lowercase()
    );

    let (subscription, transaction, mut gateway) = laravel::db::transaction(async |_| {
        let subscription = create!(Subscription {
            user_id: user.id,
            subscription_plan_id: plan.id,
            subscription_plan_price_id: Some(price.id),
            vendor: Some(vendor),
            vendor_plan_id: Some(vendor_plan.vendor_plan_id.clone()),
            amount: price.amount,
            currency: price.currency.clone(),
            billing_interval: Some(price.billing_interval),
            status: SubscriptionStatus::Pending,
        })
        .await?;

        let transaction = ledger::record(&payment_entry(
            &subscription,
            price.amount,
            &description,
            TransactionStatus::Processing,
        ))
        .await?;
        let gateway = create!(TransactionGateway {
            transaction_id: transaction.id,
            vendor,
            currency: Some(price.currency.clone()),
            expires_at: Some(laravel::now().plus(i64::from(expires_in_minutes).minutes()).timestamp()),
        })
        .await?;

        Ok((subscription, transaction, gateway))
    })
    .await?;

    let opened = gateways::initialize(
        vendor,
        &Checkout {
            reference: &transaction.reference,
            description: &transaction.description,
            email: &user.email,
            name: &user.name,
            amount: price.amount,
            currency: &price.currency,
            callback_url: payments::callback_url(vendor, &transaction.reference, false),
            cancel_url: payments::callback_url(vendor, &transaction.reference, true),
            expires_in_minutes,
            plan: Some(&vendor_plan.vendor_plan_id),
            split: None,
        },
    )
    .await;

    match opened {
        Ok(opened) => {
            // PayPal's checkout is the subscription itself, so its id is known before the first
            // sale's webhook arrives, which names nothing else to find it by.
            if vendor == PaymentVendor::Paypal
                && let Some(id) = &opened.gateway_id
            {
                update!(Subscription::query().filter(Subscription::id.eq(subscription.id)) {
                    vendor_subscription_id: Some(id.clone()),
                })
                .await?;
            }

            update!(gateway {
                gateway_url: Some(opened.url.clone()),
                gateway_id: opened.gateway_id.or(gateway.gateway_id.clone()),
            })
            .await?;

            Ok(Ok(Started {
                transaction,
                url: opened.url,
            }))
        }
        Err(reason) => {
            update!(gateway {
                failure_reason: Some(reason.chars().take(250).collect::<String>()),
            })
            .await?;

            if ledger::claim(transaction.id, TransactionStatus::Failed)
                .await?
                .is_some()
            {
                PaymentFailed {
                    transaction_id: transaction.id,
                    reason: Some(reason.clone()),
                }
                .dispatch()
                .await?;
            }
            checkout_closed(subscription.id).await?;

            Ok(Err(reason))
        }
    }
}

/// A subscription payment: paid straight through, never touching a wallet.
fn payment_entry(
    subscription: &Subscription,
    amount: u64,
    description: &str,
    status: TransactionStatus,
) -> NewTransaction {
    NewTransaction {
        transaction_type: TransactionType::Direct,
        wallet: TransactionWallet::None,
        via: TransactionVia::PaymentGateway,
        status,
        transactionable: Some((SUBSCRIPTION.to_owned(), subscription.id)),
        ..NewTransaction::credit(
            subscription.user_id,
            TransactionGroup::Subscription,
            amount,
            description,
        )
    }
}

/// The first payment was confirmed. Claimed from pending with a conditional update, so a
/// callback and a webhook arriving together start it once. Any trial the account had ends
/// here, since paying starts the first period straight away.
pub async fn activate(
    subscription_id: u64,
    vendor_subscription_id: Option<String>,
    customer_id: Option<String>,
) -> laravel::Result<()> {
    let Some(subscription) = Subscription::find(subscription_id).await? else {
        return Ok(());
    };
    let now = laravel::now().timestamp();
    let period_ends_at = subscription.billing_interval.map(|interval| interval.add_to(now));

    let claimed = update!(Subscription::query()
        .filter(Subscription::id.eq(subscription.id))
        .filter(Subscription::status.eq(SubscriptionStatus::Pending)) {
        status: SubscriptionStatus::Active,
        vendor_subscription_id: subscription.vendor_subscription_id.clone().or(vendor_subscription_id),
        vendor_customer_id: subscription.vendor_customer_id.clone().or(customer_id),
        current_period_ends_at: period_ends_at,
    })
    .await?;

    if claimed == 0 {
        return Ok(());
    }

    update!(Subscription::query()
        .filter(Subscription::user_id.eq(subscription.user_id))
        .filter(Subscription::status.eq(SubscriptionStatus::Trialing)) {
        status: SubscriptionStatus::Expired,
        ended_at: Some(now),
    })
    .await?;

    SubscriptionStarted {
        subscription_id: subscription.id,
    }
    .dispatch()
    .await
}

/// The first payment failed or was abandoned: the subscription never started.
pub async fn checkout_closed(subscription_id: u64) -> laravel::Result<()> {
    update!(Subscription::query()
        .filter(Subscription::id.eq(subscription_id))
        .filter(Subscription::status.eq(SubscriptionStatus::Pending)) {
        status: SubscriptionStatus::Expired,
        ended_at: Some(laravel::now().timestamp()),
    })
    .await?;

    Ok(())
}

/// The subscription a ledger row pays for, if it pays for one.
pub fn subscription_of(transaction: &Transaction) -> Option<u64> {
    (transaction.transactionable_type.as_deref() == Some(SUBSCRIPTION))
        .then_some(transaction.transactionable_id)
        .flatten()
}

fn lookup(subscription: &Subscription) -> SubscriptionLookup<'_> {
    SubscriptionLookup {
        vendor_subscription_id: subscription.vendor_subscription_id.as_deref(),
        customer_id: subscription.vendor_customer_id.as_deref(),
        vendor_plan_id: subscription.vendor_plan_id.as_deref(),
    }
}

const TRIAL_HAS_NO_VENDOR: &str = "A trial has no payment provider to ask.";

/// Ask the vendor where the subscription stands and bring the row into step.
pub async fn refresh(mut subscription: Subscription) -> laravel::Result<Outcome<Subscription>> {
    let Some(vendor) = subscription.vendor else {
        return Ok(Err(TRIAL_HAS_NO_VENDOR.into()));
    };

    match gateways::fetch_subscription(vendor, &lookup(&subscription)).await {
        Ok(state) => {
            apply_state(&mut subscription, state).await?;
            Ok(Ok(subscription))
        }
        Err(reason) => Ok(Err(reason)),
    }
}

/// The vendor's id and Paystack's email token, fetched first when the row doesn't have them yet.
async fn vendor_handle(
    subscription: &mut Subscription,
) -> laravel::Result<Outcome<(PaymentVendor, String, Option<String>)>> {
    let Some(vendor) = subscription.vendor else {
        return Ok(Err(TRIAL_HAS_NO_VENDOR.into()));
    };

    let needs_token = vendor == PaymentVendor::Paystack && subscription.vendor_token.is_none();

    if subscription.vendor_subscription_id.is_none() || needs_token {
        match gateways::fetch_subscription(vendor, &lookup(subscription)).await {
            Ok(state) => {
                let vendor_subscription_id = subscription
                    .vendor_subscription_id
                    .clone()
                    .or(state.vendor_subscription_id);
                update!(subscription {
                    vendor_subscription_id: vendor_subscription_id
                })
                .await?;
                if let Some(token) = state.token {
                    update!(subscription { vendor_token: token }).await?;
                }
            }
            Err(reason) => return Ok(Err(reason)),
        }
    }

    let Some(id) = subscription.vendor_subscription_id.clone() else {
        return Ok(Err(format!(
            "{} has not reported this subscription yet.",
            vendor.label()
        )));
    };
    let token = subscription.vendor_token.as_ref().map(|token| token.to_string());

    Ok(Ok((vendor, id, token)))
}

/// Stop renewals. Access carries on to the end of the paid period.
pub async fn cancel(subscription: &mut Subscription) -> laravel::Result<Outcome<()>> {
    if !subscription.can_be_cancelled() {
        return Ok(Err("This subscription is not active.".into()));
    }

    let (vendor, id, token) = match vendor_handle(subscription).await? {
        Ok(handle) => handle,
        Err(reason) => return Ok(Err(reason)),
    };

    if let Err(reason) = gateways::cancel_subscription(vendor, &id, token.as_deref()).await {
        return Ok(Err(reason));
    }

    update!(subscription {
        status: SubscriptionStatus::Cancelled,
        cancel_at_period_end: true,
        cancelled_at: Some(laravel::now().timestamp()),
    })
    .await?;

    SubscriptionCancelled {
        subscription_id: subscription.id,
    }
    .dispatch()
    .await?;

    Ok(Ok(()))
}

/// Switch renewal back on while the paid time still runs. Nothing is charged now; the vendor
/// bills the card on the renewal date.
pub async fn resume(subscription: &mut Subscription) -> laravel::Result<Outcome<()>> {
    if !subscription.can_be_resumed() {
        return Ok(Err("This subscription cannot be resumed.".into()));
    }

    let (vendor, id, token) = match vendor_handle(subscription).await? {
        Ok(handle) => handle,
        Err(reason) => return Ok(Err(reason)),
    };

    if let Err(reason) = gateways::resume_subscription(vendor, &id, token.as_deref()).await {
        return Ok(Err(reason));
    }

    update!(subscription {
        status: SubscriptionStatus::Active,
        cancel_at_period_end: false,
        cancelled_at: None::<Timestamp>,
    })
    .await?;

    SubscriptionResumed {
        subscription_id: subscription.id,
    }
    .dispatch()
    .await?;

    Ok(Ok(()))
}

/// None when the webhook was acted on; otherwise why not. Errs when the vendor couldn't be
/// asked, so the queue retries it.
pub async fn handle_webhook(webhook: &PaymentWebhook) -> laravel::Result<Option<String>> {
    let Some(event) = gateways::parse_subscription_event(
        webhook.vendor,
        webhook.event_name.as_deref().unwrap_or_default(),
        &webhook.payload.0,
    ) else {
        return Ok(Some("Not a subscription event this application acts on.".into()));
    };

    let Some(mut subscription) = find_for_event(webhook.vendor, &event).await? else {
        return Ok(Some("No subscription matches this webhook.".into()));
    };

    let vendor_subscription_id = subscription
        .vendor_subscription_id
        .clone()
        .or(event.vendor_subscription_id.clone());
    update!(subscription {
        vendor_subscription_id: vendor_subscription_id
    })
    .await?;

    match event.kind {
        SubscriptionEventKind::Renewed => {
            record_renewal(
                subscription,
                event.payment_id.as_deref().unwrap_or_default(),
                event.period_ends_at,
            )
            .await
        }
        SubscriptionEventKind::PaymentFailed => {
            let claimed = update!(Subscription::query()
                .filter(Subscription::id.eq(subscription.id))
                .filter(Subscription::status.is_in([SubscriptionStatus::Active, SubscriptionStatus::Cancelled])) {
                status: SubscriptionStatus::PastDue,
            })
            .await?;

            if claimed > 0 {
                SubscriptionPaymentFailed {
                    subscription_id: subscription.id,
                }
                .dispatch()
                .await?;
            }

            Ok(None)
        }
        SubscriptionEventKind::Changed => match refresh(subscription).await? {
            Ok(_) => Ok(None),
            Err(reason) => Err(laravel::Error::msg(reason)),
        },
    }
}

/// By the vendor's id where the event carries it; otherwise by the customer's email, narrowed
/// by plan. Never a guess: two candidates and no plan to tell them apart is no match.
async fn find_for_event(vendor: PaymentVendor, event: &SubscriptionEvent) -> laravel::Result<Option<Subscription>> {
    if let Some(id) = &event.vendor_subscription_id
        && let Some(found) = Subscription::query()
            .filter(Subscription::vendor.eq(vendor))
            .filter(Subscription::vendor_subscription_id.eq(id))
            .first()
            .await?
    {
        return Ok(Some(found));
    }

    let Some(email) = event.customer_email.as_deref().map(|email| email.trim().to_lowercase()) else {
        return Ok(None);
    };
    let Some(user) = User::first_where(User::email.eq(&email)).await? else {
        return Ok(None);
    };

    let mut candidates = Subscription::query()
        .filter(Subscription::user_id.eq(user.id))
        .filter(Subscription::vendor.eq(vendor))
        .filter(Subscription::status.is_in([
            SubscriptionStatus::Pending,
            SubscriptionStatus::Active,
            SubscriptionStatus::PastDue,
            SubscriptionStatus::Cancelled,
        ]));

    if let Some(plan) = &event.vendor_plan_id {
        candidates = candidates.filter(Subscription::vendor_plan_id.eq(plan));
    }

    if event.vendor_subscription_id.is_some() {
        candidates = candidates.filter(Subscription::vendor_subscription_id.is_null());
    }

    let candidates = candidates.order_by(Subscription::id.desc()).get().await?;

    if event.vendor_plan_id.is_none() && candidates.len() > 1 {
        return Ok(None);
    }

    Ok(candidates.into_iter().next())
}

/// A paid renewal: verified with the vendor, then written as its own ledger row, once. The
/// period moves on from the later of now and the current end, unless the vendor said when.
async fn record_renewal(
    subscription: Subscription,
    payment_id: &str,
    period_ends_at: Option<Timestamp>,
) -> laravel::Result<Option<String>> {
    if payment_id.is_empty() {
        return Ok(Some("The renewal carried no payment id to check.".into()));
    }

    let Some(vendor) = subscription.vendor else {
        return Ok(Some(TRIAL_HAS_NO_VENDOR.into()));
    };

    // A renewal can outrun the first payment's confirmation; it waits for it...
    if let Some(first) = payments_of(subscription.id).order_by(Transaction::id).first().await?
        && first.status == TransactionStatus::Processing
    {
        let _ = payments::verify(&first).await?;

        if Transaction::find_or_fail(first.id).await?.status == TransactionStatus::Processing {
            return Err(laravel::Error::msg(
                "Waiting for the first payment of this subscription to be confirmed.",
            ));
        }
    }

    if has_payment(&subscription, vendor, payment_id).await? {
        return Ok(None);
    }

    let result = gateways::verify_renewal(vendor, payment_id)
        .await
        .map_err(laravel::Error::msg)?;

    if result.status != TransactionStatus::Confirmed {
        return Ok(Some("The vendor does not report this renewal as paid.".into()));
    }

    let expected = subscription.amount;
    let reason = match (result.amount, result.currency.as_deref()) {
        (None, _) => Some("The provider confirmed the renewal without an amount.".to_owned()),
        (Some(received), _) if received < expected => Some(format!(
            "Renewal paid {} against {}.",
            ledger::money(received as i64),
            ledger::money(expected as i64)
        )),
        (_, Some(currency)) if !currency.eq_ignore_ascii_case(&subscription.currency) => {
            Some(format!("Renewal paid in {currency} against {}.", subscription.currency))
        }
        _ => None,
    };

    let plan_name = SubscriptionPlan::find(subscription.subscription_plan_id)
        .await?
        .map_or_else(|| "Subscription".to_owned(), |plan| plan.name);
    let status = if reason.is_some() {
        TransactionStatus::Processing
    } else {
        TransactionStatus::Confirmed
    };
    let now = laravel::now().timestamp();

    let written = laravel::db::transaction(async |_| {
        // Re-checked inside the write lock, so two deliveries of one renewal write one row...
        if has_payment(&subscription, vendor, payment_id).await? {
            return Ok(None);
        }

        let transaction = ledger::record(&payment_entry(
            &subscription,
            result.amount.unwrap_or(expected),
            &format!("{plan_name} renewal"),
            status,
        ))
        .await?;
        create!(TransactionGateway {
            transaction_id: transaction.id,
            vendor,
            currency: Some(subscription.currency.clone()),
            gateway_request_id: Some(payment_id.to_owned()),
            channel: result.channel.clone(),
            paid_at: Some(now),
            verified_at: Some(now),
            failure_reason: reason.clone(),
        })
        .await?;

        if reason.is_none() {
            let from = subscription
                .current_period_ends_at
                .filter(|ends_at| *ends_at > now)
                .unwrap_or(now);
            let next = period_ends_at.or_else(|| subscription.billing_interval.map(|interval| interval.add_to(from)));

            update!(Subscription::query().filter(Subscription::id.eq(subscription.id)) {
                status: if subscription.cancel_at_period_end {
                    SubscriptionStatus::Cancelled
                } else {
                    SubscriptionStatus::Active
                },
                current_period_ends_at: next.or(subscription.current_period_ends_at),
            })
            .await?;
        }

        Ok(Some(transaction))
    })
    .await?;

    let Some(transaction) = written else {
        return Ok(None);
    };

    payments::remember(transaction.id, "gateway", payments::redact(result.raw.clone())).await?;

    match reason {
        Some(reason) => {
            PaymentNeedsReview {
                transaction_id: transaction.id,
                reason,
            }
            .dispatch()
            .await?
        }
        None => {
            SubscriptionRenewed {
                subscription_id: subscription.id,
                transaction_id: transaction.id,
            }
            .dispatch()
            .await?
        }
    }

    Ok(None)
}

fn payments_of(subscription_id: u64) -> laravel::db::Builder<Transaction> {
    Transaction::query()
        .filter(Transaction::transactionable_type.eq(SUBSCRIPTION))
        .filter(Transaction::transactionable_id.eq(subscription_id))
}

async fn has_payment(subscription: &Subscription, vendor: PaymentVendor, payment_id: &str) -> laravel::Result<bool> {
    payments_of(subscription.id)
        .filter(Transaction::gateway.exists_where(
            TransactionGateway::vendor.eq(vendor) & TransactionGateway::gateway_request_id.eq(payment_id),
        ))
        .exists()
        .await
}

/// A pending row keeps its status until the first payment settles it, unless the vendor says
/// it's over.
async fn apply_state(subscription: &mut Subscription, state: SubscriptionState) -> laravel::Result<()> {
    let before = subscription.status;
    let status = if before == SubscriptionStatus::Pending && state.status != SubscriptionStatus::Expired {
        before
    } else {
        state.status
    };
    let now = laravel::now().timestamp();
    let is_cancelled = status == SubscriptionStatus::Cancelled;
    let is_expired = status == SubscriptionStatus::Expired;

    update!(subscription {
        status,
        vendor_subscription_id: subscription
            .vendor_subscription_id
            .clone()
            .or(state.vendor_subscription_id),
        cancel_at_period_end: state.cancel_at_period_end || is_cancelled,
        current_period_ends_at: state.period_ends_at.or(subscription.current_period_ends_at),
        cancelled_at: if is_cancelled {
            subscription.cancelled_at.or(Some(now))
        } else {
            subscription.cancelled_at
        },
        ended_at: if is_expired {
            subscription.ended_at.or(Some(now))
        } else {
            subscription.ended_at
        },
    })
    .await?;

    if let Some(token) = state.token {
        update!(subscription { vendor_token: token }).await?;
    }

    if is_cancelled && before != SubscriptionStatus::Cancelled {
        SubscriptionCancelled {
            subscription_id: subscription.id,
        }
        .dispatch()
        .await?;
    }

    if is_expired && before != SubscriptionStatus::Expired {
        SubscriptionEnded {
            subscription_id: subscription.id,
        }
        .dispatch()
        .await?;
    }

    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Synced {
    pub checked: u32,
    pub ended: u32,
    pub errors: u32,
}

/// End the trials that ran out, then ask the vendor about every live subscription and end the
/// cancelled ones whose paid time is over. The safety net for a webhook that never came.
pub async fn sync(dry_run: bool) -> laravel::Result<Synced> {
    let now = laravel::now().timestamp();
    let mut counts = Synced::default();

    let trials = Subscription::query()
        .filter(Subscription::status.eq(SubscriptionStatus::Trialing))
        .filter(Subscription::current_period_ends_at.le(now))
        .get()
        .await?;

    for trial in trials {
        if dry_run || end(&trial, SubscriptionStatus::Trialing).await? {
            counts.ended += 1;
        }
    }

    let live = Subscription::query()
        .filter(Subscription::status.is_in(SubscriptionStatus::LIVE))
        .order_by(Subscription::id)
        .get()
        .await?;

    for subscription in live {
        counts.checked += 1;

        if dry_run {
            continue;
        }

        let id = subscription.id;
        let current = match refresh(subscription).await? {
            Ok(current) => current,
            Err(reason) => {
                counts.errors += 1;
                tracing::warn!(subscription = id, %reason, "subscription sync could not refresh a subscription");
                Subscription::find_or_fail(id).await?
            }
        };

        if current.is_over() && end(&current, SubscriptionStatus::Cancelled).await? {
            counts.ended += 1;
        }
    }

    Ok(counts)
}

/// Claimed from `from`, so a sync overlapping a webhook ends it once.
async fn end(subscription: &Subscription, from: SubscriptionStatus) -> laravel::Result<bool> {
    let claimed = update!(Subscription::query()
        .filter(Subscription::id.eq(subscription.id))
        .filter(Subscription::status.eq(from)) {
        status: SubscriptionStatus::Expired,
        ended_at: Some(laravel::now().timestamp()),
    })
    .await?;

    if claimed > 0 {
        SubscriptionEnded {
            subscription_id: subscription.id,
        }
        .dispatch()
        .await?;
    }

    Ok(claimed > 0)
}
