use app::actions::ledger::NewTransaction;
use app::actions::payments;
use app::models::{
    ActivityAction, ActivityLog, GateAccess, PaymentSubaccount, PaymentVendor, Role, TransactionGateway,
    TransactionGroup, TransactionWallet, User,
};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

fn with_vendors() -> Application {
    app::testing::configure()
        .with_envs([
            ("PAYSTACK_SECRET_KEY", "sk_test_secret"),
            ("MONNIFY_API_KEY", "MK_TEST"),
            ("MONNIFY_SECRET_KEY", "monnify_secret"),
            ("MONNIFY_CONTRACT_CODE", "1234567890"),
        ])
        .create()
}

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("finance.subaccounts".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

fn paystack_banks() -> serde_json::Value {
    json!({ "status": true, "data": [
        { "code": "058", "name": "Guaranty Trust Bank", "active": true },
        { "code": "999", "name": "Closed Bank", "active": false },
    ] })
}

async fn subaccount(vendor: PaymentVendor, code: &str) -> laravel::Result<PaymentSubaccount> {
    create!(PaymentSubaccount {
        vendor,
        business_name: "Ada Stores",
        subaccount_code: code,
        bank_code: "058",
        bank_name: Some("Guaranty Trust Bank".to_owned()),
        account_number: "0123456789",
        contact_email: Some("ada@example.com".to_owned()),
        currency: "NGN",
        platform_bps: 1_250,
        is_active: true,
    })
    .await
}

fn purchase(member: &User) -> NewTransaction {
    NewTransaction {
        wallet: TransactionWallet::None,
        ..NewTransaction::debit(member.id, TransactionGroup::Purchase, 100_000, "Order #1")
    }
}

#[laravel::test(app = with_vendors)]
async fn a_subaccount_is_saved_only_once_the_vendor_accepts_it(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("api.paystack.co/bank*", paystack_banks())
        .with(
            "api.paystack.co/subaccount",
            json!({ "status": true, "data": { "subaccount_code": "ACCT_ada", "id": 55, "account_name": "ADA OBI", "settlement_bank": "Guaranty Trust Bank" } }),
        )
        .prevent_stray_requests();
    let admin = admin_with(GateAccess::Create).await?;

    let form = json!({
        "vendor": "paystack",
        "business_name": "Ada Stores",
        "bank_code": "058",
        "account_number": "0123456789",
        "platform_percentage": "12.5",
        "is_active": true,
    });

    // A bank the vendor doesn't list, or has closed, is refused before the vendor is asked...
    let mut closed_bank = form.clone();
    closed_bank["bank_code"] = json!("999");
    app.post("/app-splash/subaccounts")
        .acting_as(&admin)
        .json(&closed_bank)
        .await
        .assert_invalid(&["bank_code"]);
    app.assert_database_count("payment_subaccounts", 0).await;

    app.post("/app-splash/subaccounts")
        .acting_as(&admin)
        .json(&form)
        .await
        .assert_redirect();

    let saved = PaymentSubaccount::first_where(PaymentSubaccount::subaccount_code.eq("ACCT_ada"))
        .await?
        .expect("saved");
    assert_eq!(saved.platform_bps, 1_250);
    assert_eq!(saved.account_name.as_deref(), Some("ADA OBI"));
    assert_eq!(saved.currency, "NGN");
    // Paystack's percentage_charge is the site's share...
    http.assert_sent(|request| request.url().ends_with("/subaccount") && request.data()["percentage_charge"] == 12.5);
    assert!(
        ActivityLog::query()
            .filter(ActivityLog::action.eq(ActivityAction::SubaccountCreate))
            .exists()
            .await?
    );

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_vendor_refusal_writes_nothing_and_monnify_needs_an_email(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("api.paystack.co/bank*", paystack_banks())
        .with(
            "api.paystack.co/subaccount",
            client::response()
                .status(400)
                .json(json!({ "status": false, "message": "Account details are invalid" })),
        )
        .prevent_stray_requests();
    let admin = admin_with(GateAccess::Create).await?;

    app.post("/app-splash/subaccounts")
        .acting_as(&admin)
        .json(json!({
            "vendor": "paystack", "business_name": "Ada Stores", "bank_code": "058",
            "account_number": "0123456789", "platform_percentage": "10", "is_active": true,
        }))
        .await
        .assert_invalid(&["business_name"]);
    app.assert_database_count("payment_subaccounts", 0).await;

    app.post("/app-splash/subaccounts")
        .acting_as(&admin)
        .json(json!({
            "vendor": "monnify", "business_name": "Ada Stores", "bank_code": "058",
            "account_number": "0123456789", "platform_percentage": "10", "is_active": true,
        }))
        .await
        .assert_invalid(&["contact_email"]);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn an_edit_is_sent_to_the_vendor_only_when_something_it_holds_changed(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("api.paystack.co/bank*", paystack_banks())
        .with(
            "api.paystack.co/subaccount/ACCT_ada",
            json!({ "status": true, "data": { "subaccount_code": "ACCT_ada", "settlement_bank": "Guaranty Trust Bank" } }),
        )
        .prevent_stray_requests();
    let admin = admin_with(GateAccess::Modify).await?;
    let ada = subaccount(PaymentVendor::Paystack, "ACCT_ada").await?;
    let mut form = json!({
        "business_name": "Ada Stores", "bank_code": "058", "account_number": "0123456789",
        "contact_email": "ada@example.com", "platform_percentage": "12.5", "is_active": true,
    });

    app.put(format!("/app-splash/subaccounts/{}", ada.id))
        .acting_as(&admin)
        .json(&form)
        .await
        .assert_redirect();
    http.assert_not_sent(|request| request.url().contains("/subaccount/"));

    form["platform_percentage"] = json!("20");
    form["is_active"] = json!(false);
    app.put(format!("/app-splash/subaccounts/{}", ada.id))
        .acting_as(&admin)
        .json(&form)
        .await
        .assert_redirect();
    http.assert_sent(|request| {
        request.url().ends_with("/subaccount/ACCT_ada")
            && request.data()["percentage_charge"] == 20.0
            && request.data()["active"] == false
    });

    let ada = ada.fresh().await?.unwrap();
    assert_eq!(ada.platform_bps, 2_000);
    assert!(!ada.is_active);

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_checkout_split_with_a_subaccount_names_it_to_the_vendor(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "api.paystack.co/transaction/initialize",
            json!({ "status": true, "data": { "authorization_url": "https://checkout.paystack.com/abc", "reference": "x" } }),
        )
        .with("*/api/v1/auth/login", json!({ "requestSuccessful": true, "responseBody": { "accessToken": "token-1", "expiresIn": 3600 } }))
        .with(
            "*/init-transaction",
            json!({ "requestSuccessful": true, "responseBody": { "checkoutUrl": "https://sandbox.monnify.com/checkout/1", "transactionReference": "MNFY|1" } }),
        )
        .prevent_stray_requests();
    let member = User::factory().create().await?;
    let ada = subaccount(PaymentVendor::Paystack, "ACCT_ada").await?;

    let started = payments::checkout(&member, PaymentVendor::Paystack, purchase(&member), Some(&ada))
        .await?
        .expect("opened");
    http.assert_sent(|request| {
        request.url().ends_with("/transaction/initialize") && request.data()["subaccount"] == "ACCT_ada"
    });
    let gateway = TransactionGateway::first_where(TransactionGateway::transaction_id.eq(started.transaction.id))
        .await?
        .unwrap();
    assert_eq!(gateway.payment_subaccount_id, Some(ada.id));

    // Monnify counts from the payee's side: the payee keeps 87.5% when the site keeps 12.5%...
    let shop = subaccount(PaymentVendor::Monnify, "MFY_SUB_1").await?;
    payments::checkout(&member, PaymentVendor::Monnify, purchase(&member), Some(&shop))
        .await?
        .expect("opened");
    http.assert_sent(|request| {
        request.url().ends_with("/init-transaction")
            && request.data()["incomeSplitConfig"][0]["subAccountCode"] == "MFY_SUB_1"
            && request.data()["incomeSplitConfig"][0]["splitPercentage"] == 87.5
    });

    // The subaccount's own vendor only, and never a wallet deposit...
    let refused = payments::checkout(&member, PaymentVendor::Monnify, purchase(&member), Some(&ada)).await?;
    assert!(refused.is_err_and(|reason| reason.contains("Paystack")));
    let deposit = NewTransaction::credit(member.id, TransactionGroup::Deposit, 100_000, "Top-up");
    let refused = payments::checkout(&member, PaymentVendor::Paystack, deposit, Some(&ada)).await?;
    assert!(refused.is_err());

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn a_subaccount_a_payment_was_split_with_is_kept(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            "api.paystack.co/transaction/initialize",
            json!({ "status": true, "data": { "authorization_url": "https://checkout.paystack.com/abc", "reference": "x" } }),
        )
        .prevent_stray_requests();
    let admin = admin_with(GateAccess::Full).await?;
    let member = User::factory().create().await?;
    let used = subaccount(PaymentVendor::Paystack, "ACCT_used").await?;
    let unused = subaccount(PaymentVendor::Paystack, "ACCT_unused").await?;
    payments::checkout(&member, PaymentVendor::Paystack, purchase(&member), Some(&used))
        .await?
        .expect("opened");

    app.delete(format!("/app-splash/subaccounts/{}", used.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(used.fresh().await?.is_some());

    app.delete(format!("/app-splash/subaccounts/{}", unused.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(unused.fresh().await?.is_none());

    Ok(())
}

#[laravel::test(app = with_vendors)]
async fn the_screen_needs_its_gate(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;
    let outsider = User::factory().admin().create().await?;

    app.get("/app-splash/subaccounts")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .component("admin/Subaccounts")
        .has_count("vendors", 3);
    app.get("/app-splash/subaccounts")
        .acting_as(&outsider)
        .await
        .assert_forbidden();
    app.post("/app-splash/subaccounts")
        .acting_as(&viewer)
        .json(json!({}))
        .await
        .assert_forbidden();

    Ok(())
}
