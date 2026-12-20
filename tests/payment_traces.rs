use app::actions::ledger::NewTransaction;
use app::actions::payments;
use app::models::{
    GateAccess, PaymentTrace, PaymentVendor, Role, TraceStep, TransactionGroup, TransactionWallet, User,
};
use laravel::http::client;
use laravel::testing::prelude::*;
use serde_json::json;

fn tracing_paystack() -> Application {
    app::testing::configure()
        .with_envs([("PAYSTACK_SECRET_KEY", "sk_test_secret"), ("PAYMENTS_TRACING", "true")])
        .create()
}

fn untraced_paystack() -> Application {
    app::testing::configure()
        .with_envs([("PAYSTACK_SECRET_KEY", "sk_test_secret")])
        .create()
}

fn fake_paystack() -> client::HttpFake {
    client::fake()
        .with(
            "api.paystack.co/transaction/initialize",
            json!({ "status": true, "data": { "authorization_url": "https://checkout.paystack.com/abc", "reference": "x" } }),
        )
        .with(
            "api.paystack.co/transaction/verify/*",
            json!({ "status": true, "data": { "status": "success", "amount": 100_000, "currency": "NGN", "id": 9,
                    "authorization": { "authorization_code": "AUTH_secret", "last4": "4081" } } }),
        )
        .prevent_stray_requests()
}

fn purchase(member: &User) -> NewTransaction {
    NewTransaction {
        wallet: TransactionWallet::None,
        ..NewTransaction::debit(member.id, TransactionGroup::Purchase, 100_000, "Order #1")
    }
}

#[laravel::test(app = tracing_paystack)]
async fn each_vendor_call_is_traced_against_its_payment_with_secrets_removed(_app: Application) -> laravel::Result<()> {
    let _http = fake_paystack();
    let member = User::factory().create().await?;

    let started = payments::checkout(&member, PaymentVendor::Paystack, purchase(&member), None)
        .await?
        .expect("opened");
    payments::verify(&started.transaction).await?.expect("verified");

    let traces = PaymentTrace::query().order_by(PaymentTrace::id).get().await?;
    assert_eq!(traces.len(), 2);
    assert_eq!(traces[0].step, TraceStep::Initialize);
    assert_eq!(traces[0].transaction_id, Some(started.transaction.id));
    assert_eq!(
        traces[0].endpoint.as_deref(),
        Some("https://api.paystack.co/transaction/initialize")
    );
    assert_eq!(traces[0].method.as_deref(), Some("POST"));
    assert!(traces[0].succeeded);
    let request = &traces[0].context.as_ref().unwrap().0["request"];
    assert_eq!(request["reference"], started.transaction.reference.as_str());

    assert_eq!(traces[1].step, TraceStep::Verify);
    assert_eq!(traces[1].http_status, Some(200));
    let response = &traces[1].context.as_ref().unwrap().0["response"];
    assert_eq!(response["data"]["authorization"], "[redacted]");
    assert_eq!(response["data"]["amount"], 100_000);

    Ok(())
}

#[laravel::test(app = untraced_paystack)]
async fn nothing_is_traced_while_tracing_is_off(_app: Application) -> laravel::Result<()> {
    let _http = fake_paystack();
    let member = User::factory().create().await?;

    payments::checkout(&member, PaymentVendor::Paystack, purchase(&member), None)
        .await?
        .expect("opened");

    assert_eq!(PaymentTrace::query().count().await?, 0);

    Ok(())
}

#[laravel::test(app = tracing_paystack)]
async fn old_traces_are_pruned_and_the_screen_needs_the_payments_gate(app: Application) -> laravel::Result<()> {
    let _http = fake_paystack();
    let member = User::factory().create().await?;
    payments::checkout(&member, PaymentVendor::Paystack, purchase(&member), None)
        .await?
        .expect("opened");

    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(
            [("finance.payments".to_owned(), GateAccess::View)]
                .into_iter()
                .collect(),
        )
        .create()
        .await?;
    admin.roles().attach(&role).await?;
    app.get("/app-splash/payment-traces")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .component("admin/PaymentTraces")
        .has_count("traces.data", 1);
    let outsider = User::factory().admin().create().await?;
    app.get("/app-splash/payment-traces")
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    app.command("payments:prune-traces").await.assert_successful();
    assert_eq!(PaymentTrace::query().count().await?, 1);

    app.travel(31.days());
    app.command("payments:prune-traces --dry-run").await.assert_successful();
    assert_eq!(PaymentTrace::query().count().await?, 1);
    app.command("payments:prune-traces").await.assert_successful();
    assert_eq!(PaymentTrace::query().count().await?, 0);

    Ok(())
}
