//! The bell entries payments and subscriptions raise. Telling somebody is never part of the
//! money moving, so each listener reports its own failure instead of failing the dispatch: a
//! verified payment must not come back as an error because a notice couldn't be written.

use laravel::event::{Event, listener};

use crate::actions::account_deletion::format_date;
use crate::actions::{currencies, ledger, notifications};
use crate::events::{
    PaymentFailed, PaymentNeedsReview, PaymentSucceeded, RefundProcessed, SubscriptionEnded, SubscriptionPaymentFailed,
    SubscriptionStarted,
};
use crate::models::{NotificationTopic, Subscription, SubscriptionPlan, Transaction, User};

const STATEMENT: &str = "/app/transactions";
const SUBSCRIPTION: &str = "/app/subscriptions";

#[listener]
pub async fn payment_succeeded(event: Event<PaymentSucceeded>) {
    let notice = async {
        let (transaction, user) = transaction(event.transaction_id).await?;
        let amount = amount(&transaction).await?;
        let message = format!(
            "Your payment of {amount} ({}) has been received.",
            transaction.reference
        );

        notifications::notify(&user, NotificationTopic::PaymentConfirmed, message, Some(STATEMENT)).await
    };

    report(notice.await);
}

#[listener]
pub async fn payment_failed(event: Event<PaymentFailed>) {
    let notice = async {
        let (transaction, user) = transaction(event.transaction_id).await?;
        let message = format!(
            "Your payment {} didn't go through. Nothing was taken.",
            transaction.reference
        );

        notifications::notify(&user, NotificationTopic::PaymentFailed, message, Some(STATEMENT)).await
    };

    report(notice.await);
}

#[listener]
pub async fn refund_processed(event: Event<RefundProcessed>) {
    let notice = async {
        let (refund, user) = transaction(event.transaction_id).await?;
        let amount = amount(&refund).await?;
        let message = format!("{amount} has been sent back to you ({}).", refund.reference);

        notifications::notify(&user, NotificationTopic::PaymentRefunded, message, Some(STATEMENT)).await
    };

    report(notice.await);
}

#[listener]
pub async fn payment_needs_review(event: Event<PaymentNeedsReview>) {
    let notice = async {
        let transaction = Transaction::find_or_fail(event.transaction_id).await?;
        let message = format!("{}: {}", transaction.reference, event.reason);

        notifications::notify_team(
            "finance.transactions",
            NotificationTopic::PaymentReview,
            &message,
            Some("/app-splash/transactions"),
        )
        .await
    };

    report(notice.await);
}

#[listener]
pub async fn subscription_started(event: Event<SubscriptionStarted>) {
    let notice = async {
        let (subscription, plan, user) = subscription(event.subscription_id).await?;
        let message = match (subscription.is_trial(), subscription.current_period_ends_at) {
            (true, Some(ends_at)) => format!(
                "Your free trial of {} has started. It ends on {}.",
                plan.name,
                format_date(ends_at)
            ),
            _ => format!("Your {} subscription is active.", plan.name),
        };

        notifications::notify(
            &user,
            NotificationTopic::SubscriptionStarted,
            message,
            Some(SUBSCRIPTION),
        )
        .await
    };

    report(notice.await);
}

#[listener]
pub async fn subscription_payment_failed(event: Event<SubscriptionPaymentFailed>) {
    let notice = async {
        let (subscription, plan, user) = subscription(event.subscription_id).await?;
        let retry = subscription
            .vendor
            .map(|vendor| format!(" {} will try again, so check your card is still valid.", vendor.label()))
            .unwrap_or_default();
        let message = format!(
            "We couldn't take the payment for your {} subscription.{retry}",
            plan.name
        );

        notifications::notify(
            &user,
            NotificationTopic::SubscriptionPaymentFailed,
            message,
            Some(SUBSCRIPTION),
        )
        .await
    };

    report(notice.await);
}

#[listener]
pub async fn subscription_ended(event: Event<SubscriptionEnded>) {
    let notice = async {
        let (subscription, plan, user) = subscription(event.subscription_id).await?;
        let message = match subscription.vendor {
            None => format!(
                "Your free trial of {} has ended. Subscribe to keep what it gave you.",
                plan.name
            ),
            Some(_) => format!("Your {} subscription has ended.", plan.name),
        };

        notifications::notify(&user, NotificationTopic::SubscriptionEnded, message, Some(SUBSCRIPTION)).await
    };

    report(notice.await);
}

async fn transaction(id: u64) -> laravel::Result<(Transaction, User)> {
    let transaction = Transaction::find_or_fail(id).await?;
    let user = User::find_or_fail(transaction.user_id).await?;

    Ok((transaction, user))
}

async fn subscription(id: u64) -> laravel::Result<(Subscription, SubscriptionPlan, User)> {
    let subscription = Subscription::find_or_fail(id).await?;
    let plan = SubscriptionPlan::find_or_fail(subscription.subscription_plan_id).await?;
    let user = User::find_or_fail(subscription.user_id).await?;

    Ok((subscription, plan, user))
}

/// In the ledger's default currency, which is what every row is kept in.
async fn amount(transaction: &Transaction) -> laravel::Result<String> {
    let code = currencies::default_code().await?;

    Ok(format!("{code} {}", ledger::money(transaction.amount as i64)))
}

fn report<T>(result: laravel::Result<T>) {
    if let Err(error) = result {
        laravel::report(error);
    }
}
