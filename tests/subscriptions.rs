use app::actions::ledger;
use app::actions::subscriptions::{self, Catalog};
use app::models::{
    ActivityAction, ActivityLog, GateAccess, PaymentVendor, Role, Subscription, SubscriptionFeature,
    SubscriptionInterval, SubscriptionPlan, SubscriptionPlanFeature, SubscriptionPlanPrice, SubscriptionPlanVendor,
    SubscriptionStatus, Transaction, TransactionGateway, TransactionGroup, TransactionStatus, TransactionWallet, User,
};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

const PAYSTACK_SECRET: &str = "sk_test_secret";

fn with_vendors() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYSTACK_SECRET_KEY", PAYSTACK_SECRET),
            ("STRIPE_SECRET_KEY", "sk_test_stripe"),
            ("STRIPE_WEBHOOK_SECRET", "whsec_test"),
        ])
        .create()
}

fn paystack_signature(body: &str) -> String {
    let mut mac = Hmac::<sha2::Sha512>::new_from_slice(PAYSTACK_SECRET.as_bytes()).unwrap();
    mac.update(body.as_bytes());

    hex::encode(mac.finalize().into_bytes())
}

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn price(
    plan: &SubscriptionPlan,
    interval: SubscriptionInterval,
    amount: u64,
) -> laravel::Result<SubscriptionPlanPrice> {
    create!(SubscriptionPlanPrice {
        subscription_plan_id: plan.id,
        billing_interval: interval,
        amount,
        currency: "NGN",
        is_active: true,
    })
    .await
}

async fn grant(plan: &SubscriptionPlan, feature: SubscriptionFeature, limit: Option<u64>) -> laravel::Result<()> {
    create!(SubscriptionPlanFeature {
        subscription_plan_id: plan.id,
        feature,
        feature_limit: limit,
    })
    .await?;

    Ok(())
}

fn in_days(days: i64) -> Timestamp {
    laravel::now().plus(days.days()).timestamp()
}

async fn paying(member: &User, plan: &SubscriptionPlan, vendor: PaymentVendor) -> laravel::Result<Subscription> {
    create!(Subscription {
        user_id: member.id,
        subscription_plan_id: plan.id,
        vendor: Some(vendor),
        vendor_plan_id: Some("PLN_basic".to_owned()),
        amount: 500_000_u64,
        currency: "NGN",
        billing_interval: Some(SubscriptionInterval::Monthly),
        status: SubscriptionStatus::Active,
        current_period_ends_at: Some(in_days(2)),
    })
    .await
}

#[laravel::test]
async fn a_trial_is_card_less_and_offered_once(app: Application) -> laravel::Result<()> {
    let plan = SubscriptionPlan::factory().trial(14).create().await?;
    price(&plan, SubscriptionInterval::Monthly, 500_000).await?;
    let member = User::factory().create().await?;

    app.post("/app/subscription-trials")
        .acting_as(&member)
        .json(json!({ "plan_id": plan.id }))
        .await
        .assert_valid(&["plan_id"]);

    let trial = subscriptions::access_for(member.id)
        .await?
        .expect("the trial grants access");
    assert_eq!(trial.status, SubscriptionStatus::Trialing);
    assert_eq!(trial.vendor, None);
    assert!(trial.current_period_ends_at.unwrap() > in_days(13));

    app.post("/app/subscription-trials")
        .acting_as(&member)
        .json(json!({ "plan_id": plan.id }))
        .await
        .assert_invalid(&["plan_id"]);
    assert_eq!(Subscription::query().count().await?, 1);

    // A free plan has nothing to try...
    let free = SubscriptionPlan::factory().free().trial(7).create().await?;
    let other = User::factory().create().await?;
    app.post("/app/subscription-trials")
        .acting_as(&other)
        .json(json!({ "plan_id": free.id }))
        .await
        .assert_invalid(&["plan_id"]);

    Ok(())
}

#[laravel::test]
async fn features_come_through_included_plans(_app: Application) -> laravel::Result<()> {
    let free = SubscriptionPlan::factory().free().create().await?;
    grant(&free, SubscriptionFeature::Projects, Some(1)).await?;
    let basic = SubscriptionPlan::factory().create().await?;
    grant(&basic, SubscriptionFeature::Projects, Some(3)).await?;
    grant(&basic, SubscriptionFeature::ApiAccess, None).await?;
    let pro = SubscriptionPlan::factory()
        .including(basic.id)
        .trial(7)
        .create()
        .await?;
    price(&pro, SubscriptionInterval::Monthly, 900_000).await?;
    grant(&pro, SubscriptionFeature::Projects, Some(10)).await?;
    grant(&pro, SubscriptionFeature::PrioritySupport, None).await?;
    let member = User::factory().create().await?;

    // No subscription: the free plan...
    assert_eq!(
        subscriptions::limit_for(member.id, SubscriptionFeature::Projects).await?,
        Some(1)
    );
    assert!(!subscriptions::allows(member.id, SubscriptionFeature::ApiAccess).await?);

    subscriptions::start_trial(&member, &pro)
        .await?
        .expect("the trial starts");

    assert_eq!(
        subscriptions::limit_for(member.id, SubscriptionFeature::Projects).await?,
        Some(10)
    );
    assert_eq!(
        subscriptions::limit_for(member.id, SubscriptionFeature::TeamMembers).await?,
        Some(0)
    );
    assert!(subscriptions::allows(member.id, SubscriptionFeature::ApiAccess).await?);
    assert!(subscriptions::allows(member.id, SubscriptionFeature::PrioritySupport).await?);

    let catalog = Catalog::load().await?;
    assert_eq!(catalog.feature_lines(pro.id), ["Priority support", "Up to 10 projects"]);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_subscription_starts_only_once_paystack_confirms_the_first_payment(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("api.paystack.co/plan", json!({ "status": true, "data": { "plan_code": "PLN_basic" } }))
        .with(
            "api.paystack.co/transaction/initialize",
            json!({ "status": true, "data": { "authorization_url": "https://checkout.paystack.com/sub", "reference": "x" } }),
        )
        .with(
            "api.paystack.co/transaction/verify/*",
            json!({ "status": true, "data": { "status": "success", "amount": 500_000, "currency": "NGN", "id": 42,
                    "channel": "card", "customer": { "id": 77 } } }),
        )
        .prevent_stray_requests();
    let plan = SubscriptionPlan::factory().trial(14).create().await?;
    let monthly = price(&plan, SubscriptionInterval::Monthly, 500_000).await?;
    let member = User::factory().create().await?;
    subscriptions::start_trial(&member, &plan)
        .await?
        .expect("the trial starts");

    app.post("/app/subscription-checkouts")
        .acting_as(&member)
        .json(json!({ "price_id": monthly.id, "vendor": "paystack" }))
        .await
        .assert_valid(&["price_id", "vendor"]);

    let subscription = Subscription::first_where(Subscription::vendor.eq(PaymentVendor::Paystack))
        .await?
        .expect("the subscription was written");
    assert_eq!(subscription.status, SubscriptionStatus::Pending);
    http.assert_sent(|request| {
        request.url().contains("/transaction/initialize") && request.data()["plan"] == "PLN_basic"
    });
    let copy = SubscriptionPlanVendor::query()
        .first()
        .await?
        .expect("the vendor copy was made");
    assert_eq!(copy.vendor_plan_id, "PLN_basic");

    let payment = Transaction::first_where(Transaction::transaction_group.eq(TransactionGroup::Subscription))
        .await?
        .unwrap();
    assert_eq!(payment.transaction_wallet, TransactionWallet::None);

    app.get(format!("/payments/paystack/callback/{}", payment.reference))
        .acting_as(&member)
        .await
        .assert_redirect_to("/app/transactions");

    let subscription = subscription.fresh().await?.unwrap();
    assert_eq!(subscription.status, SubscriptionStatus::Active);
    assert_eq!(subscription.vendor_customer_id.as_deref(), Some("77"));
    assert!(subscription.current_period_ends_at.unwrap() > in_days(27));
    assert_eq!(payment.fresh().await?.unwrap().status, TransactionStatus::Confirmed);
    // Paying ends the trial, and a subscription never touches the wallet...
    assert_eq!(
        Subscription::query()
            .filter(Subscription::status.eq(SubscriptionStatus::Trialing))
            .count()
            .await?,
        0
    );
    assert_eq!(ledger::balance_for(member.id).await?, 0);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_refused_checkout_never_starts_the_subscription(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            "api.paystack.co/plan",
            json!({ "status": true, "data": { "plan_code": "PLN_basic" } }),
        )
        .with(
            "api.paystack.co/transaction/initialize",
            client::response()
                .status(400)
                .json(json!({ "status": false, "message": "Invalid plan" })),
        );
    let plan = SubscriptionPlan::factory().create().await?;
    let monthly = price(&plan, SubscriptionInterval::Monthly, 500_000).await?;
    let member = User::factory().create().await?;

    app.post("/app/subscription-checkouts")
        .acting_as(&member)
        .json(json!({ "price_id": monthly.id, "vendor": "paystack" }))
        .await
        .assert_invalid(&["price_id"]);

    let subscription = Subscription::query().first().await?.unwrap();
    assert_eq!(subscription.status, SubscriptionStatus::Expired);
    assert!(subscriptions::access_for(member.id).await?.is_none());

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_paystack_renewal_is_verified_and_recorded_once(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.paystack.co/transaction/verify/*",
        json!({ "status": true, "data": { "status": "success", "amount": 500_000, "currency": "NGN", "id": 43, "channel": "card" } }),
    );
    let plan = SubscriptionPlan::factory().create().await?;
    let member = User::factory().create().await?;
    let subscription = paying(&member, &plan, PaymentVendor::Paystack).await?;
    let period_end = subscription.current_period_ends_at.unwrap();

    for delivery in 1..=2 {
        // Two different bodies, so the webhook store doesn't dedupe them before the ledger can...
        let body = json!({
            "event": "charge.success",
            "delivery": delivery,
            "data": { "reference": "RNW_1", "plan": { "plan_code": "PLN_basic" }, "customer": { "email": member.email } },
        })
        .to_string();

        app.post("/webhooks/payments/paystack")
            .header("content-type", "application/json")
            .header("x-paystack-signature", paystack_signature(&body))
            .body(body)
            .await
            .assert_ok();
    }

    let renewals = Transaction::query()
        .filter(Transaction::transaction_group.eq(TransactionGroup::Subscription))
        .get()
        .await?;
    assert_eq!(renewals.len(), 1);
    assert_eq!(renewals[0].status, TransactionStatus::Confirmed);
    let gateway = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(renewals[0].id))
        .await?
        .unwrap();
    assert_eq!(gateway.gateway_request_id.as_deref(), Some("RNW_1"));
    // The period moves on from where it would have ended...
    assert!(subscription.fresh().await?.unwrap().current_period_ends_at.unwrap() > period_end.plus(27.days()));

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_cancelled_subscription_keeps_access_and_can_be_resumed(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.paystack.co/subscription/SUB_1",
            json!({ "status": true, "data": { "status": "active", "subscription_code": "SUB_1", "email_token": "tok_1" } }),
        )
        .with("api.paystack.co/subscription/disable", json!({ "status": true, "data": null }))
        .with("api.paystack.co/subscription/enable", json!({ "status": true, "data": null }));
    let plan = SubscriptionPlan::factory().create().await?;
    let member = User::factory().create().await?;
    let subscription = paying(&member, &plan, PaymentVendor::Paystack).await?;
    let mut subscription = subscription;
    laravel::model::update!(subscription {
        vendor_subscription_id: Some("SUB_1".to_owned())
    })
    .await?;

    app.post("/app/subscription/cancellation")
        .acting_as(&member)
        .await
        .assert_valid(&["subscription"]);

    let cancelled = subscription.fresh().await?.unwrap();
    assert_eq!(cancelled.status, SubscriptionStatus::Cancelled);
    assert!(cancelled.cancel_at_period_end);
    assert!(cancelled.grants_access());
    http.assert_sent(|request| request.url().contains("/subscription/disable") && request.data()["token"] == "tok_1");

    app.delete("/app/subscription/cancellation")
        .acting_as(&member)
        .await
        .assert_valid(&["subscription"]);

    let resumed = subscription.fresh().await?.unwrap();
    assert_eq!(resumed.status, SubscriptionStatus::Active);
    assert!(!resumed.cancel_at_period_end);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn the_sync_ends_finished_trials_and_cancellations(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.stripe.com/v1/subscriptions/sub_1",
        json!({ "id": "sub_1", "status": "active", "cancel_at_period_end": true,
                "current_period_end": laravel::now().minus(1.hours()).timestamp().as_second() }),
    );
    let plan = SubscriptionPlan::factory().trial(7).create().await?;
    let trial_member = User::factory().create().await?;
    let trial = subscriptions::start_trial(&trial_member, &plan).await?.unwrap();
    let member = User::factory().create().await?;
    let mut cancelled = paying(&member, &plan, PaymentVendor::Stripe).await?;
    laravel::model::update!(cancelled {
        vendor_subscription_id: Some("sub_1".to_owned()),
        status: SubscriptionStatus::Cancelled,
        cancel_at_period_end: true,
    })
    .await?;

    app.travel(8.days());
    app.command("subscriptions:sync").await.assert_successful();

    assert_eq!(trial.fresh().await?.unwrap().status, SubscriptionStatus::Expired);
    let ended = cancelled.fresh().await?.unwrap();
    assert_eq!(ended.status, SubscriptionStatus::Expired);
    assert!(ended.ended_at.is_some());

    Ok(())
}

#[laravel::test]
async fn plans_need_the_subscriptions_gate(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(&[("finance.subscriptions", GateAccess::View)]).await?;
    let manager = admin_with(&[("finance.subscriptions", GateAccess::Full)]).await?;
    let form = json!({
        "name": "Pro",
        "is_active": true,
        "trial_days": 14,
        "prices": { "monthly": "5000", "annually": "50000.00", "weekly": "" },
        "features": [{ "feature": "projects", "limit": 10 }, { "feature": "api-access", "limit": null }],
    });

    app.get("/app-splash/subscription-plans")
        .acting_as(&viewer)
        .await
        .assert_ok();
    app.post("/app-splash/subscription-plans")
        .acting_as(&viewer)
        .json(form.clone())
        .await
        .assert_forbidden();

    app.post("/app-splash/subscription-plans")
        .acting_as(&manager)
        .json(form)
        .await
        .assert_valid(&["name", "prices", "features", "trial_days"]);

    let plan = SubscriptionPlan::first_where(SubscriptionPlan::name.eq("Pro"))
        .await?
        .expect("created");
    assert_eq!(plan.slug, "pro");
    let catalog = Catalog::load().await?;
    assert_eq!(catalog.active_prices(plan.id).len(), 2);
    assert_eq!(
        catalog
            .price_for(plan.id, SubscriptionInterval::Monthly)
            .unwrap()
            .amount,
        500_000
    );
    assert!(
        ActivityLog::query()
            .filter(ActivityLog::action.eq(ActivityAction::SubscriptionPlanCreate))
            .exists()
            .await?
    );

    // Somebody on it keeps it on file...
    let member = User::factory().create().await?;
    paying(&member, &plan, PaymentVendor::Paystack).await?;
    app.delete(format!("/app-splash/subscription-plans/{}", plan.id))
        .acting_as(&manager)
        .await
        .assert_invalid(&["plan"]);
    assert!(SubscriptionPlan::find(plan.id).await?.is_some());

    Ok(())
}
