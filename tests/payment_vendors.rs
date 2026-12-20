use app::actions::ledger::{self, NewTransaction};
use app::actions::{gateways, payments};
use app::models::{
    GateAccess, PaymentVendor, PaymentWebhook, Role, Transaction, TransactionGateway, TransactionGroup,
    TransactionStatus, TransactionVia, User,
};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

const KORAPAY_SECRET: &str = "sk_test_korapay";
const MONNIFY_SECRET: &str = "monnify_secret";
const OPAY_SECRET: &str = "opay_secret";
const BACHS_WEBHOOK_SECRET: &str = "whsec_bachs";

fn with_vendors() -> Application {
    app::testing::configure()
        .with_envs([
            ("FLUTTERWAVE_SECRET_KEY", "FLWSECK_TEST"),
            ("FLUTTERWAVE_WEBHOOK_HASH", "flw-hash"),
            ("PAYPAL_CLIENT_ID", "paypal-client"),
            ("PAYPAL_SECRET", "paypal-secret"),
            ("PAYPAL_WEBHOOK_ID", "WH-1"),
            ("OPAY_MERCHANT_ID", "256612345678901"),
            ("OPAY_PUBLIC_KEY", "OPAYPUB"),
            ("OPAY_SECRET_KEY", OPAY_SECRET),
            ("MONNIFY_API_KEY", "MK_TEST"),
            ("MONNIFY_SECRET_KEY", MONNIFY_SECRET),
            ("MONNIFY_CONTRACT_CODE", "1234567890"),
            ("KORAPAY_SECRET_KEY", KORAPAY_SECRET),
            ("BACHS_SECRET_KEY", "sk_sandbox_bachs"),
            ("BACHS_WEBHOOK_SECRET", BACHS_WEBHOOK_SECRET),
        ])
        .create()
}

fn hmac_hex<M: Mac + KeyInit>(key: &str, message: &[u8]) -> String {
    let mut mac = <M as KeyInit>::new_from_slice(key.as_bytes()).unwrap();
    mac.update(message);

    hex::encode(mac.finalize().into_bytes())
}

async fn processing_deposit(member: &User, vendor: PaymentVendor, amount: u64) -> laravel::Result<Transaction> {
    let transaction = ledger::record(&NewTransaction {
        status: TransactionStatus::Processing,
        via: TransactionVia::PaymentGateway,
        ..NewTransaction::credit(member.id, TransactionGroup::Deposit, amount, "Wallet top-up")
    })
    .await?;
    create!(TransactionGateway {
        transaction_id: transaction.id,
        vendor,
        currency: Some("NGN".to_owned()),
    })
    .await?;

    Ok(transaction)
}

#[laravel::test(app = with_vendors)]
async fn every_vendor_with_keys_is_offered(_app: Application) -> laravel::Result<()> {
    let offered = gateways::available();

    for vendor in [
        PaymentVendor::Flutterwave,
        PaymentVendor::Paypal,
        PaymentVendor::Opay,
        PaymentVendor::Monnify,
        PaymentVendor::Korapay,
        PaymentVendor::Bachs,
    ] {
        assert!(offered.contains(&vendor), "{} should be offered", vendor.label());
        assert_eq!(
            vendor.bills_subscriptions(),
            matches!(vendor, PaymentVendor::Flutterwave | PaymentVendor::Paypal)
        );
    }
    // Paystack and Stripe have no keys in this app...
    assert!(!offered.contains(&PaymentVendor::Paystack));

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn flutterwave_is_paid_in_major_units(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.flutterwave.com/v3/payments",
            json!({ "status": "success", "data": { "link": "https://checkout.flutterwave.com/pay/abc" } }),
        )
        .with(
            "api.flutterwave.com/v3/transactions/verify_by_reference*",
            json!({ "status": "success", "data": { "status": "successful", "amount": 50, "currency": "NGN", "id": 9 } }),
        )
        .prevent_stray_requests();
    let member = User::factory().create().await?;

    app.post("/app/deposits")
        .acting_as(&member)
        .json(json!({ "amount": "50", "vendor": "flutterwave" }))
        .await
        .assert_valid(&["amount", "vendor"]);
    http.assert_sent(|request| request.url().ends_with("/payments") && request.data()["amount"] == 50.0);

    let deposit = Transaction::first_where(Transaction::user_id.eq(member.id))
        .await?
        .unwrap();
    app.get(format!("/payments/flutterwave/callback/{}", deposit.reference))
        .acting_as(&member)
        .await
        .assert_redirect_to("/app/transactions");

    assert_eq!(deposit.fresh().await?.unwrap().status, TransactionStatus::Confirmed);
    assert_eq!(ledger::balance_for(member.id).await?, 5_000);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_flutterwave_checkout_never_attempted_stays_open(_app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.flutterwave.com/v3/transactions/verify_by_reference*",
        client::response()
            .status(400)
            .json(json!({ "status": "error", "message": "No transaction was found for this id", "data": null })),
    );
    let member = User::factory().create().await?;
    let deposit = processing_deposit(&member, PaymentVendor::Flutterwave, 5_000).await?;

    let current = payments::verify(&deposit)
        .await?
        .expect("an unattempted checkout is an answer, not an error");

    assert_eq!(current.status, TransactionStatus::Processing);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_flutterwave_webhook_needs_the_secret_hash(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "api.flutterwave.com/v3/transactions/verify_by_reference*",
        json!({ "status": "success", "data": { "status": "successful", "amount": 50, "currency": "NGN", "id": 9 } }),
    );
    let member = User::factory().create().await?;
    let deposit = processing_deposit(&member, PaymentVendor::Flutterwave, 5_000).await?;
    let body = json!({ "event": "charge.completed", "data": { "tx_ref": deposit.reference } }).to_string();

    app.post("/webhooks/payments/flutterwave")
        .header("content-type", "application/json")
        .header("verif-hash", "wrong")
        .body(body.clone())
        .await
        .assert_status(401);

    app.post("/webhooks/payments/flutterwave")
        .header("content-type", "application/json")
        .header("verif-hash", "flw-hash")
        .body(body)
        .await
        .assert_ok();

    assert_eq!(deposit.fresh().await?.unwrap().status, TransactionStatus::Confirmed);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn monnify_logs_in_once_and_holds_a_partial_payment(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "sandbox.monnify.com/api/v1/auth/login",
            json!({ "requestSuccessful": true, "responseBody": { "accessToken": "token-1", "expiresIn": 3600 } }),
        )
        .with(
            "sandbox.monnify.com/api/v2/merchant/transactions/query*",
            json!({ "requestSuccessful": true, "responseBody": { "paymentStatus": "PARTIALLY_PAID", "amountPaid": 30,
                    "currency": "NGN", "transactionReference": "MNFY|1" } }),
        )
        .prevent_stray_requests();
    let member = User::factory().create().await?;
    let first = processing_deposit(&member, PaymentVendor::Monnify, 5_000).await?;
    let second = processing_deposit(&member, PaymentVendor::Monnify, 5_000).await?;

    payments::verify(&first).await?.unwrap();
    payments::verify(&second).await?.unwrap();

    // Short, so held rather than credited...
    assert_eq!(first.fresh().await?.unwrap().status, TransactionStatus::Processing);
    assert_eq!(ledger::balance_for(member.id).await?, 0);
    let logins = http
        .sent()
        .iter()
        .filter(|request| request.url().contains("/auth/login"))
        .count();
    assert_eq!(logins, 1);
    http.assert_sent(|request| {
        request.url().contains("/transactions/query") && request.header("authorization") == Some("Bearer token-1")
    });

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_monnify_webhook_is_signed_over_the_raw_body(app: Application) -> laravel::Result<()> {
    let body =
        json!({ "eventType": "SUCCESSFUL_TRANSACTION", "eventData": { "paymentReference": "none" } }).to_string();

    app.post("/webhooks/payments/monnify")
        .header("content-type", "application/json")
        .header(
            "monnify-signature",
            hmac_hex::<Hmac<sha2::Sha256>>(MONNIFY_SECRET, body.as_bytes()),
        )
        .body(body.clone())
        .await
        .assert_status(401);

    app.post("/webhooks/payments/monnify")
        .header("content-type", "application/json")
        .header(
            "monnify-signature",
            hmac_hex::<Hmac<sha2::Sha512>>(MONNIFY_SECRET, body.as_bytes()),
        )
        .body(body)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn paypal_captures_an_approved_order_when_verifying(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api-m.sandbox.paypal.com/v1/oauth2/token",
            json!({ "access_token": "A21", "expires_in": 32400 }),
        )
        .with(
            "api-m.sandbox.paypal.com/v2/checkout/orders/ORDER-1/capture",
            json!({ "id": "ORDER-1", "status": "COMPLETED", "purchase_units": [{ "payments": { "captures": [
                { "id": "CAP-1", "status": "COMPLETED", "amount": { "value": "50.00", "currency_code": "NGN" } }
            ] } }] }),
        )
        .with(
            "api-m.sandbox.paypal.com/v2/checkout/orders/ORDER-1",
            json!({ "id": "ORDER-1", "status": "APPROVED" }),
        )
        .with(
            "api-m.sandbox.paypal.com/v2/checkout/orders",
            json!({ "id": "ORDER-1", "status": "PAYER_ACTION_REQUIRED",
                    "links": [{ "rel": "payer-action", "href": "https://www.sandbox.paypal.com/checkoutnow?token=ORDER-1" }] }),
        )
        .prevent_stray_requests();
    let member = User::factory().create().await?;

    app.post("/app/deposits")
        .acting_as(&member)
        .json(json!({ "amount": "50", "vendor": "paypal" }))
        .await
        .assert_valid(&["amount", "vendor"]);
    http.assert_sent(|request| {
        request.url().ends_with("/v2/checkout/orders")
            && request.data()["purchase_units"][0]["amount"]["value"] == "50.00"
    });

    let deposit = Transaction::first_where(Transaction::user_id.eq(member.id))
        .await?
        .unwrap();
    payments::verify(&deposit).await?.unwrap();

    assert_eq!(deposit.fresh().await?.unwrap().status, TransactionStatus::Confirmed);
    let gateway = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(deposit.id))
        .await?
        .unwrap();
    // The capture is what a refund goes against...
    assert_eq!(gateway.gateway_request_id.as_deref(), Some("CAP-1"));
    http.assert_sent(|request| {
        request.url().ends_with("/capture")
            && request.header("paypal-request-id") == Some(format!("capture-{}", deposit.reference).as_str())
    });

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn an_opay_callback_is_signed_with_sha3(app: Application) -> laravel::Result<()> {
    let payload = json!({ "amount": "5000", "currency": "NGN", "reference": "none", "refunded": false,
                          "status": "SUCCESS", "timestamp": "2026-12-19T10:00:00Z", "token": "t1", "transactionId": "T1" });
    let template = r#"{Amount:"5000",Currency:"NGN",Reference:"none",Refunded:f,Status:"SUCCESS",Timestamp:"2026-12-19T10:00:00Z",Token:"t1",TransactionID:"T1"}"#;
    let signed = |signature: String| {
        json!({ "type": "transaction-status", "payload": payload, "sha512": signature }).to_string()
    };

    app.post("/webhooks/payments/opay")
        .header("content-type", "application/json")
        .body(signed(hmac_hex::<Hmac<sha2::Sha512>>(OPAY_SECRET, template.as_bytes())))
        .await
        .assert_status(401);

    app.post("/webhooks/payments/opay")
        .header("content-type", "application/json")
        .body(signed(hmac_hex::<Hmac<sha3::Sha3_512>>(
            OPAY_SECRET,
            template.as_bytes(),
        )))
        .await
        .assert_ok();

    let webhook = PaymentWebhook::query().first().await?.unwrap();
    assert_eq!(webhook.event_name.as_deref(), Some("transaction-status SUCCESS"));

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_korapay_webhook_signs_the_data_object_alone(app: Application) -> laravel::Result<()> {
    let data = r#"{"reference":"none","status":"success","amount":50}"#;
    let body = format!(r#"{{"event":"charge.success","data":{data}}}"#);

    app.post("/webhooks/payments/korapay")
        .header("content-type", "application/json")
        .header(
            "x-korapay-signature",
            hmac_hex::<Hmac<sha2::Sha256>>(KORAPAY_SECRET, body.as_bytes()),
        )
        .body(body.clone())
        .await
        .assert_status(401);

    app.post("/webhooks/payments/korapay")
        .header("content-type", "application/json")
        .header(
            "x-korapay-signature",
            hmac_hex::<Hmac<sha2::Sha256>>(KORAPAY_SECRET, data.as_bytes()),
        )
        .body(body)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_bachs_webhook_is_refused_once_stale(app: Application) -> laravel::Result<()> {
    let body = json!({ "id": "evt_1", "type": "checkout.completed", "data": { "reference": "none" } }).to_string();
    let header = |timestamp: i64| {
        let mut signed = format!("{timestamp}.").into_bytes();
        signed.extend_from_slice(body.as_bytes());
        format!(
            "t={timestamp},v1={}",
            hmac_hex::<Hmac<sha2::Sha256>>(BACHS_WEBHOOK_SECRET, &signed)
        )
    };
    let now = laravel::now().timestamp().as_second();

    app.post("/webhooks/payments/bachs")
        .header("content-type", "application/json")
        .header("x-bachs-signature-v2", header(now - 600))
        .body(body.clone())
        .await
        .assert_status(401);

    app.post("/webhooks/payments/bachs")
        .header("content-type", "application/json")
        .header("x-bachs-signature-v2", header(now))
        .body(body)
        .await
        .assert_ok()
        .assert_see("queued");

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_korapay_refund_goes_by_our_references(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.korapay.com/merchant/api/v1/charges/*",
            json!({ "status": true, "data": { "status": "success", "amount": 50, "currency": "NGN",
                    "payment_reference": "KPY-1" } }),
        )
        .with(
            "api.korapay.com/merchant/api/v1/refunds/initiate",
            json!({ "status": true, "data": { "status": "success" } }),
        );
    let finance = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(
            [("finance.transactions".to_owned(), GateAccess::Create)]
                .into_iter()
                .collect(),
        )
        .create()
        .await?;
    finance.roles().attach(&role).await?;
    let member = User::factory().create().await?;
    let deposit = processing_deposit(&member, PaymentVendor::Korapay, 5_000).await?;
    payments::verify(&deposit).await?.unwrap();

    app.post(format!("/app-splash/transactions/{}/refunds", deposit.id))
        .acting_as(&finance)
        .json(json!({ "amount": "20", "reason": "Asked to cancel" }))
        .await
        .assert_redirect();

    let refund = Transaction::first_where(Transaction::transaction_group.eq(TransactionGroup::Refund))
        .await?
        .unwrap();
    assert_eq!(refund.status, TransactionStatus::Confirmed);
    assert_eq!(ledger::balance_for(member.id).await?, 3_000);
    http.assert_sent(|request| {
        request.url().ends_with("/refunds/initiate")
            && request.data()["payment_reference"] == deposit.reference.as_str()
            && request.data()["reference"] == refund.reference.as_str()
            && request.data()["amount"] == 20.0
    });

    Ok(())
}
