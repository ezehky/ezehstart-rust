use laravel::event::Event;

#[derive(Event)]
pub struct ExampleEvent {
    pub id: u64,
}

/// Domain events a project listens for to fulfil what was paid for, without the kit knowing
/// what an order is. Each carries the transaction's id; load it for the rest.
#[derive(Event)]
pub struct PaymentSucceeded {
    pub transaction_id: u64,
}

#[derive(Event)]
pub struct PaymentFailed {
    pub transaction_id: u64,
    pub reason: Option<String>,
}

/// Money landed that the kit wouldn't credit on its own: short, in the wrong currency, or
/// after the checkout had closed. A person decides.
#[derive(Event)]
pub struct PaymentNeedsReview {
    pub transaction_id: u64,
    pub reason: String,
}

#[derive(Event)]
pub struct RefundProcessed {
    pub transaction_id: u64,
}

#[derive(Event)]
pub struct RefundFailed {
    pub transaction_id: u64,
    pub reason: Option<String>,
}

/// Subscription lifecycle events, each carrying the subscription's id. A project listens to
/// these to grant or take away what a plan gives, beyond the feature checks.
#[derive(Event)]
pub struct SubscriptionStarted {
    pub subscription_id: u64,
}

#[derive(Event)]
pub struct SubscriptionRenewed {
    pub subscription_id: u64,
    pub transaction_id: u64,
}

#[derive(Event)]
pub struct SubscriptionPaymentFailed {
    pub subscription_id: u64,
}

#[derive(Event)]
pub struct SubscriptionCancelled {
    pub subscription_id: u64,
}

#[derive(Event)]
pub struct SubscriptionResumed {
    pub subscription_id: u64,
}

#[derive(Event)]
pub struct SubscriptionEnded {
    pub subscription_id: u64,
}
