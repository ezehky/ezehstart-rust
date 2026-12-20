use app::models::{
    Subscription, SubscriptionInterval, SubscriptionPlan, SubscriptionPlanPrice, SubscriptionStatus, Transaction,
    TransactionGroup, TransactionStatus, User,
};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

fn with_vendors() -> Application {
    app::testing::configure()
        .with_envs([
            ("FLUTTERWAVE_SECRET_KEY", "FLWSECK_TEST"),
            ("FLUTTERWAVE_WEBHOOK_HASH", "flw-hash"),
            ("PAYPAL_CLIENT_ID", "paypal-client"),
            ("PAYPAL_SECRET", "paypal-secret"),
            ("PAYPAL_WEBHOOK_ID", "WH-1"),
        ])
        .create()
}

async fn monthly(plan: &SubscriptionPlan) -> laravel::Result<SubscriptionPlanPrice> {
    create!(SubscriptionPlanPrice {
        subscription_plan_id: plan.id,
        billing_interval: SubscriptionInterval::Monthly,
        amount: 500_000_u64,
        currency: "NGN",
        is_active: true,
    })
    .await
}

async fn subscription_payments() -> laravel::Result<Vec<Transaction>> {
    Transaction::query()
        .filter(Transaction::transaction_group.eq(TransactionGroup::Subscription))
        .order_by(Transaction::id)
        .get()
        .await
}

#[laravel::test(app = with_vendors)]
async fn flutterwave_bills_a_payment_plan_and_its_renewals(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("api.flutterwave.com/v3/payment-plans", json!({ "status": "success", "data": { "id": 3807 } }))
        .with(
            "api.flutterwave.com/v3/payments",
            json!({ "status": "success", "data": { "link": "https://checkout.flutterwave.com/v3/hosted/pay/abc" } }),
        )
        .with(
            "api.flutterwave.com/v3/transactions/verify_by_reference*",
            json!({ "status": "success", "data": { "status": "successful", "amount": 5000, "currency": "NGN", "id": 501,
                    "customer": { "email": "member@example.com" } } }),
        )
        .with(
            "api.flutterwave.com/v3/transactions/502/verify",
            json!({ "status": "success", "data": { "status": "successful", "amount": 5000, "currency": "NGN", "id": 502 } }),
        )
        .prevent_stray_requests();
    let plan = SubscriptionPlan::factory().create().await?;
    let price = monthly(&plan).await?;
    let member = User::factory().create().await?;

    app.post("/app/subscription-checkouts")
        .acting_as(&member)
        .json(json!({ "price_id": price.id, "vendor": "flutterwave" }))
        .await
        .assert_valid(&["price_id", "vendor"]);
    http.assert_sent(|request| request.url().ends_with("/payment-plans") && request.data()["interval"] == "monthly");
    http.assert_sent(|request| request.url().ends_with("/payments") && request.data()["payment_plan"] == "3807");

    let first = subscription_payments().await?.remove(0);
    app.get(format!("/payments/flutterwave/callback/{}", first.reference))
        .acting_as(&member)
        .await
        .assert_redirect();
    let subscription = Subscription::query().first().await?.unwrap();
    assert_eq!(subscription.status, SubscriptionStatus::Active);
    assert_eq!(subscription.vendor_customer_id.as_deref(), Some("member@example.com"));

    // A renewal carries Flutterwave's own tx_ref, and is matched by email and plan...
    for delivery in 1..=2 {
        let body = json!({
            "event": "charge.completed",
            "delivery": delivery,
            "data": { "id": 502, "tx_ref": "rave-renewal-1", "status": "successful", "payment_plan": 3807,
                      "customer": { "email": member.email } },
        })
        .to_string();
        app.post("/webhooks/payments/flutterwave")
            .header("content-type", "application/json")
            .header("verif-hash", "flw-hash")
            .body(body)
            .await
            .assert_ok();
    }

    let payments = subscription_payments().await?;
    assert_eq!(payments.len(), 2);
    assert_eq!(payments[1].status, TransactionStatus::Confirmed);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn paypal_subscribes_through_a_billing_plan_and_counts_each_sale_once(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api-m.sandbox.paypal.com/v1/oauth2/token",
            json!({ "access_token": "A21", "expires_in": 32400 }),
        )
        .with("api-m.sandbox.paypal.com/v1/catalogs/products", json!({ "id": "PROD-1" }))
        .with("api-m.sandbox.paypal.com/v1/billing/plans", json!({ "id": "P-PLAN1" }))
        .with(
            "api-m.sandbox.paypal.com/v1/billing/subscriptions/I-SUB1/transactions*",
            json!({ "transactions": [{ "id": "SALE-1", "status": "COMPLETED" }] }),
        )
        .with(
            "api-m.sandbox.paypal.com/v1/billing/subscriptions/I-SUB1",
            json!({ "id": "I-SUB1", "status": "ACTIVE", "subscriber": { "payer_id": "PAYER-1" },
                    "billing_info": { "last_payment": { "amount": { "value": "5000.00", "currency_code": "NGN" } },
                                      "next_billing_time": "2027-01-20T10:00:00Z" } }),
        )
        .with(
            "api-m.sandbox.paypal.com/v1/billing/subscriptions",
            json!({ "id": "I-SUB1", "status": "APPROVAL_PENDING",
                    "links": [{ "rel": "approve", "href": "https://www.sandbox.paypal.com/webapps/billing/subscriptions?ba_token=BA-1" }] }),
        )
        .with(
            "api-m.sandbox.paypal.com/v1/notifications/verify-webhook-signature",
            json!({ "verification_status": "SUCCESS" }),
        )
        .with(
            "api-m.sandbox.paypal.com/v1/payments/sale/SALE-2",
            json!({ "id": "SALE-2", "state": "completed", "amount": { "total": "5000.00", "currency": "NGN" },
                    "billing_agreement_id": "I-SUB1" }),
        )
        .prevent_stray_requests();
    let plan = SubscriptionPlan::factory().create().await?;
    let price = monthly(&plan).await?;
    let member = User::factory().create().await?;

    app.post("/app/subscription-checkouts")
        .acting_as(&member)
        .json(json!({ "price_id": price.id, "vendor": "paypal" }))
        .await
        .assert_valid(&["price_id", "vendor"]);
    http.assert_sent(|request| {
        request.url().ends_with("/v1/billing/plans")
            && request.data()["product_id"] == "PROD-1"
            && request.data()["billing_cycles"][0]["pricing_scheme"]["fixed_price"]["value"] == "5000.00"
    });
    let subscription = Subscription::query().first().await?.unwrap();
    assert_eq!(subscription.vendor_subscription_id.as_deref(), Some("I-SUB1"));

    let first = subscription_payments().await?.remove(0);
    app.get(format!("/payments/paypal/callback/{}", first.reference))
        .acting_as(&member)
        .await
        .assert_redirect();
    let subscription = subscription.fresh().await?.unwrap();
    assert_eq!(subscription.status, SubscriptionStatus::Active);
    assert_eq!(subscription.vendor_customer_id.as_deref(), Some("PAYER-1"));

    // The first sale's webhook is the payment already counted; the next one is a renewal...
    for (event, sale) in [("WH-A", "SALE-1"), ("WH-B", "SALE-2")] {
        let body = json!({
            "id": event,
            "event_type": "PAYMENT.SALE.COMPLETED",
            "resource": { "id": sale, "billing_agreement_id": "I-SUB1", "state": "completed" },
        })
        .to_string();
        app.post("/webhooks/payments/paypal")
            .header("content-type", "application/json")
            .header("paypal-auth-algo", "SHA256withRSA")
            .header("paypal-cert-url", "https://api.sandbox.paypal.com/cert.pem")
            .header("paypal-transmission-id", event)
            .header("paypal-transmission-sig", "sig")
            .header("paypal-transmission-time", "2026-12-20T10:00:00Z")
            .body(body)
            .await
            .assert_ok();
    }

    let payments = subscription_payments().await?;
    assert_eq!(payments.len(), 2);
    assert!(
        payments
            .iter()
            .all(|payment| payment.status == TransactionStatus::Confirmed)
    );

    Ok(())
}
