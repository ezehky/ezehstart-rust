use app::actions::ledger::{self, NewTransaction};
use app::actions::payments;
use app::models::{
    ActivityAction, ActivityLog, FeeTerms, GateAccess, PaymentVendor, PaymentWebhook, Role, SiteConfig, Transaction,
    TransactionCharge, TransactionGateway, TransactionGroup, TransactionStatus, TransactionVia, TransactionWallet,
    User, WebhookStatus,
};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

const PAYSTACK_SECRET: &str = "sk_test_secret";
const STRIPE_WEBHOOK_SECRET: &str = "whsec_test";

fn with_vendors() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYSTACK_SECRET_KEY", PAYSTACK_SECRET),
            ("STRIPE_SECRET_KEY", "sk_test_stripe"),
            ("STRIPE_WEBHOOK_SECRET", STRIPE_WEBHOOK_SECRET),
        ])
        .create()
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

fn paystack_signature(body: &str) -> String {
    let mut mac = Hmac::<sha2::Sha512>::new_from_slice(PAYSTACK_SECRET.as_bytes()).unwrap();
    mac.update(body.as_bytes());

    hex::encode(mac.finalize().into_bytes())
}

fn paystack_verified(status: &str, amount: u64) -> serde_json::Value {
    json!({
        "status": true,
        "data": { "status": status, "amount": amount, "currency": "NGN", "id": 991, "channel": "card",
                  "authorization": { "authorization_code": "AUTH_secret" } },
    })
}

async fn processing_deposit(member: &User, amount: u64) -> laravel::Result<Transaction> {
    let transaction = ledger::record(&NewTransaction {
        status: TransactionStatus::Processing,
        via: TransactionVia::PaymentGateway,
        ..NewTransaction::credit(member.id, TransactionGroup::Deposit, amount, "Wallet top-up")
    })
    .await?;
    create!(TransactionGateway {
        transaction_id: transaction.id,
        vendor: PaymentVendor::Paystack,
        currency: Some("NGN".to_owned()),
    })
    .await?;

    Ok(transaction)
}

#[laravel::test(app = with_vendors)]
async fn a_deposit_is_credited_only_once_paystack_confirms_it(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.paystack.co/transaction/initialize",
            json!({ "status": true, "data": { "authorization_url": "https://checkout.paystack.com/abc", "reference": "x" } }),
        )
        .with("api.paystack.co/transaction/verify/*", paystack_verified("success", 5_000))
        .prevent_stray_requests();
    let member = User::factory().create().await?;

    app.post("/app/deposits")
        .acting_as(&member)
        .json(json!({ "amount": "50", "vendor": "paystack" }))
        .await
        .assert_valid(&["amount", "vendor"]);

    let deposit = Transaction::first_where(Transaction::user_id.eq(member.id))
        .await?
        .expect("the deposit was written");
    assert_eq!(deposit.status, TransactionStatus::Processing);
    assert_eq!(deposit.amount, 5_000);
    assert_eq!(ledger::balance_for(member.id).await?, 0);
    http.assert_sent(|request| request.url().contains("/transaction/initialize") && request.data()["amount"] == 5_000);

    // The callback asks Paystack rather than believing the browser...
    app.get(format!("/payments/paystack/callback/{}", deposit.reference))
        .acting_as(&member)
        .await
        .assert_redirect_to("/app/transactions");

    assert_eq!(deposit.fresh().await?.unwrap().status, TransactionStatus::Confirmed);
    assert_eq!(ledger::balance_for(member.id).await?, 5_000);

    // A second return changes nothing...
    app.get(format!("/payments/paystack/callback/{}", deposit.reference))
        .acting_as(&member)
        .await
        .assert_redirect_to("/app/transactions");
    assert_eq!(ledger::balance_for(member.id).await?, 5_000);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_short_payment_is_held_for_review(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.paystack.co/transaction/verify/*",
        paystack_verified("success", 4_000),
    );
    let member = User::factory().create().await?;
    let deposit = processing_deposit(&member, 5_000).await?;

    let current = payments::verify(&deposit).await?.expect("the vendor was asked");

    assert_eq!(current.status, TransactionStatus::Processing);
    assert_eq!(ledger::balance_for(member.id).await?, 0);
    let gateway = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(deposit.id))
        .await?
        .unwrap();
    assert!(gateway.failure_reason.unwrap().contains("against"));

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_signed_webhook_settles_the_payment_once(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.paystack.co/transaction/verify/*",
        paystack_verified("success", 5_000),
    );
    let member = User::factory().create().await?;
    let deposit = processing_deposit(&member, 5_000).await?;
    let body = json!({ "event": "charge.success", "data": { "reference": deposit.reference } }).to_string();

    app.post("/webhooks/payments/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", "0000")
        .body(body.clone())
        .await
        .assert_status(401);
    assert_eq!(PaymentWebhook::query().count().await?, 0);

    app.post("/webhooks/payments/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", paystack_signature(&body))
        .body(body.clone())
        .await
        .assert_ok()
        .assert_see("queued");

    let webhook = PaymentWebhook::query().first().await?.expect("stored");
    assert_eq!(webhook.status, WebhookStatus::Processed);
    assert_eq!(deposit.fresh().await?.unwrap().status, TransactionStatus::Confirmed);
    assert_eq!(ledger::balance_for(member.id).await?, 5_000);
    // Card details never reach the stored payload or the meta row...
    assert!(!webhook.payload.0.to_string().contains("AUTH_secret"));

    app.post("/webhooks/payments/paystack")
        .header("content-type", "application/json")
        .header("x-paystack-signature", paystack_signature(&body))
        .body(body)
        .await
        .assert_ok()
        .assert_see("duplicate");
    assert_eq!(PaymentWebhook::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_vendor_without_keys_has_no_webhook(app: Application) -> laravel::Result<()> {
    app.post("/webhooks/payments/paystack")
        .header("content-type", "application/json")
        .body("{}")
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_stale_stripe_signature_is_refused(app: Application) -> laravel::Result<()> {
    let body = r#"{"id":"evt_1","type":"checkout.session.completed","data":{"object":{}}}"#;
    let stale = laravel::now().timestamp().as_second() - 600;
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(STRIPE_WEBHOOK_SECRET.as_bytes()).unwrap();
    mac.update(format!("{stale}.{body}").as_bytes());
    let signature = hex::encode(mac.finalize().into_bytes());

    app.post("/webhooks/payments/stripe")
        .header("content-type", "application/json")
        .header("stripe-signature", format!("t={stale},v1={signature}"))
        .body(body)
        .await
        .assert_status(401);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_refund_goes_back_through_the_vendor_and_comes_off_the_balance(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            "api.paystack.co/transaction/verify/*",
            paystack_verified("success", 5_000),
        )
        .with(
            "api.paystack.co/refund",
            json!({ "status": true, "data": { "id": 77, "status": "processed" } }),
        );
    let finance = admin_with(&[("finance.transactions", GateAccess::Create)]).await?;
    let reviewer = admin_with(&[("finance.transactions", GateAccess::Modify)]).await?;
    let member = User::factory().create().await?;
    let deposit = processing_deposit(&member, 5_000).await?;
    payments::verify(&deposit).await?.expect("confirmed");
    let path = format!("/app-splash/transactions/{}/refunds", deposit.id);

    app.post(&path)
        .acting_as(&reviewer)
        .json(json!({ "amount": "10", "reason": "Asked to cancel" }))
        .await
        .assert_forbidden();

    app.post(&path)
        .acting_as(&finance)
        .json(json!({ "amount": "60", "reason": "Too much" }))
        .await
        .assert_invalid(&["amount"]);

    app.post(&path)
        .acting_as(&finance)
        .json(json!({ "amount": "20", "reason": "Asked to cancel" }))
        .await
        .assert_redirect();

    let refund = Transaction::first_where(Transaction::transaction_group.eq(TransactionGroup::Refund))
        .await?
        .expect("written");
    assert_eq!(refund.status, TransactionStatus::Confirmed);
    assert_eq!(refund.amount, 2_000);
    assert_eq!(ledger::balance_for(member.id).await?, 3_000);
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::TransactionRefund))
            .await?
            .is_some()
    );

    // Only what is left can still go back...
    app.post(&path)
        .acting_as(&finance)
        .json(json!({ "amount": "31", "reason": "Again" }))
        .await
        .assert_invalid(&["amount"]);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn the_sweep_gives_up_on_a_checkout_never_completed(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.paystack.co/transaction/verify/*",
        paystack_verified("abandoned", 5_000),
    );
    let member = User::factory().create().await?;
    let deposit = processing_deposit(&member, 5_000).await?;

    app.travel(2.days());
    app.command("payments:reconcile").await.assert_successful();

    assert_eq!(deposit.fresh().await?.unwrap().status, TransactionStatus::Cancelled);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_purchase_carries_the_vendor_fee_as_its_own_charge(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.paystack.co/transaction/initialize",
        json!({ "status": true, "data": { "authorization_url": "https://checkout.paystack.com/abc" } }),
    );
    let mut config = SiteConfig::load().await?;
    config.payments.fees.insert(
        "paystack".into(),
        FeeTerms {
            percent_bps: 150,
            flat: 10_000,
            cap: 200_000,
        },
    );
    config.save().await?;
    let member = User::factory().create().await?;

    let started = payments::checkout(
        &member,
        PaymentVendor::Paystack,
        NewTransaction {
            wallet: TransactionWallet::None,
            ..NewTransaction::debit(member.id, TransactionGroup::Purchase, 100_000, "Order #1")
        },
        None,
    )
    .await?
    .expect("opened");

    // 1.5% of 1,000.00 plus 100.00...
    assert_eq!(started.transaction.amount, 100_000 + 1_500 + 10_000);
    let charge = TransactionCharge::first_where(TransactionCharge::transaction_id.eq(started.transaction.id))
        .await?
        .unwrap();
    assert_eq!(charge.amount, 11_500);

    // A deposit is never charged a fee: its amount is what lands in the wallet...
    let deposit = payments::checkout(
        &member,
        PaymentVendor::Paystack,
        NewTransaction::credit(member.id, TransactionGroup::Deposit, 100_000, "Top-up"),
        None,
    )
    .await?
    .expect("opened");
    assert_eq!(deposit.transaction.amount, 100_000);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn fees_need_modify_access_and_are_logged(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(&[("finance.payments", GateAccess::View)]).await?;
    let owner = admin_with(&[("finance.payments", GateAccess::Modify)]).await?;

    app.get("/app-splash/payments")
        .acting_as(&viewer)
        .await
        .assert_ok()
        .assert_inertia()
        .component("admin/Payments")
        .has_count("vendors", 8);

    app.put("/app-splash/payment-fees/paystack")
        .acting_as(&viewer)
        .json(json!({ "percent": "1.5" }))
        .await
        .assert_forbidden();

    app.put("/app-splash/payment-fees/paystack")
        .acting_as(&owner)
        .json(json!({ "percent": "1.5", "flat": "100", "cap": "2000" }))
        .await
        .assert_redirect();

    let fee = SiteConfig::load().await?.payments.fees["paystack"];
    assert_eq!(
        fee,
        FeeTerms {
            percent_bps: 150,
            flat: 10_000,
            cap: 200_000
        }
    );
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::PaymentFeeUpdate))
            .await?
            .is_some()
    );

    Ok(())
}
