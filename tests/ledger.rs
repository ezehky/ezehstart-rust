use app::actions::ledger::{self, NewTransaction};
use app::models::{
    ActivityAction, ActivityLog, Currency, GateAccess, RATE_SCALE, Role, Transaction, TransactionBalance,
    TransactionGroup, TransactionStatus, TransactionWallet, User,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn snapshot_of(transaction: &Transaction) -> laravel::Result<(i64, i64)> {
    let balance = TransactionBalance::first_where(TransactionBalance::transaction_id.eq(transaction.id))
        .await?
        .expect("a snapshot was written");

    Ok((balance.balance_before, balance.balance_after))
}

#[laravel::test]
async fn a_balance_counts_only_confirmed_rows_on_the_wallet(_app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    let deposit = ledger::record(&NewTransaction::credit(
        member.id,
        TransactionGroup::Deposit,
        10_000,
        "Top-up",
    ))
    .await?;
    let purchase = ledger::record(&NewTransaction::debit(
        member.id,
        TransactionGroup::Purchase,
        3_000,
        "Order #1",
    ))
    .await?;
    ledger::record(&NewTransaction {
        status: TransactionStatus::Queued,
        ..NewTransaction::credit(member.id, TransactionGroup::Deposit, 50_000, "Bank transfer")
    })
    .await?;
    ledger::record(&NewTransaction {
        wallet: TransactionWallet::None,
        ..NewTransaction::debit(member.id, TransactionGroup::Purchase, 99_000, "Paid by card")
    })
    .await?;

    assert_eq!(ledger::balance_for(member.id).await?, 7_000);
    assert_eq!(snapshot_of(&deposit).await?, (0, 10_000));
    assert_eq!(snapshot_of(&purchase).await?, (10_000, 7_000));
    assert_eq!(TransactionBalance::query().count().await?, 2);
    assert!(deposit.reference.starts_with("TXN-"));

    Ok(())
}

#[laravel::test]
async fn a_queued_deposit_is_settled_once(app: Application) -> laravel::Result<()> {
    let reviewer = admin_with(&[("finance.transactions", GateAccess::Modify)]).await?;
    let viewer = admin_with(&[("finance.transactions", GateAccess::View)]).await?;
    let member = User::factory().create().await?;
    let queued = ledger::record(&NewTransaction {
        status: TransactionStatus::Queued,
        ..NewTransaction::credit(member.id, TransactionGroup::Deposit, 5_000, "Bank transfer")
    })
    .await?;
    let path = format!("/app-splash/transactions/{}/settlement", queued.id);

    app.post(&path)
        .acting_as(&viewer)
        .json(json!({ "status": "confirmed" }))
        .await
        .assert_forbidden();

    app.post(&path)
        .acting_as(&reviewer)
        .json(json!({ "status": "confirmed", "note": "Matched the bank statement" }))
        .await
        .assert_redirect();

    let settled = queued.fresh().await?.expect("still there");
    assert_eq!(settled.status, TransactionStatus::Confirmed);
    assert_eq!(snapshot_of(&settled).await?, (0, 5_000));
    assert_eq!(ledger::balance_for(member.id).await?, 5_000);

    let log = ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::TransactionConfirm))
        .await?
        .expect("the settlement was logged");
    assert!(log.description.contains("Matched the bank statement"));

    // A second click, or a second reviewer, finds nothing to claim...
    app.post(&path)
        .acting_as(&reviewer)
        .json(json!({ "status": "rejected" }))
        .await
        .assert_invalid(&["status"]);
    assert_eq!(ledger::balance_for(member.id).await?, 5_000);

    Ok(())
}

#[laravel::test]
async fn an_adjustment_is_logged_and_never_overdraws(app: Application) -> laravel::Result<()> {
    let finance = admin_with(&[("finance.transactions", GateAccess::Create)]).await?;
    let reviewer = admin_with(&[("finance.transactions", GateAccess::Modify)]).await?;
    let member = User::factory().create().await?;

    app.post("/app-splash/transaction-adjustments")
        .acting_as(&reviewer)
        .json(json!({ "user_id": member.id, "transaction_type": "credit", "amount": "10", "reason": "Goodwill" }))
        .await
        .assert_forbidden();

    app.post("/app-splash/transaction-adjustments")
        .acting_as(&finance)
        .json(json!({ "user_id": member.id, "transaction_type": "credit", "amount": "12.50", "reason": "Goodwill" }))
        .await
        .assert_redirect();
    assert_eq!(ledger::balance_for(member.id).await?, 1_250);

    let adjustment = Transaction::first_where(Transaction::user_id.eq(member.id))
        .await?
        .expect("recorded");
    assert_eq!(adjustment.transaction_group, TransactionGroup::Adjustment);
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::TransactionCreate))
            .await?
            .is_some()
    );

    app.post("/app-splash/transaction-adjustments")
        .acting_as(&finance)
        .json(json!({ "user_id": member.id, "transaction_type": "debit", "amount": "13", "reason": "Fix" }))
        .await
        .assert_invalid(&["amount"]);

    app.post("/app-splash/transaction-adjustments")
        .acting_as(&finance)
        .json(json!({ "user_id": finance.id, "transaction_type": "credit", "amount": "1", "reason": "Fix" }))
        .await
        .assert_invalid(&["user_id"]);

    assert_eq!(Transaction::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_member_sees_only_their_own_statement(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let other = User::factory().create().await?;
    ledger::record(&NewTransaction::credit(
        member.id,
        TransactionGroup::Deposit,
        2_000,
        "Mine",
    ))
    .await?;
    ledger::record(&NewTransaction::credit(
        other.id,
        TransactionGroup::Deposit,
        9_000,
        "Theirs",
    ))
    .await?;

    app.get("/app/transactions")
        .acting_as(&member)
        .await
        .assert_ok()
        .assert_inertia()
        .component("member/Transactions")
        .has_count("transactions.data", 1)
        .equals("transactions.data.0.description", "Mine")
        .equals("transactions.data.0.balance_after", 2_000)
        .equals("balance", 2_000);

    Ok(())
}

#[laravel::test]
async fn a_new_default_rebases_every_rate(app: Application) -> laravel::Result<()> {
    let owner = admin_with(&[("config.currencies", GateAccess::Full)]).await?;
    let editor = admin_with(&[("config.currencies", GateAccess::Create)]).await?;
    let naira = create!(Currency {
        name: "Naira",
        code: "NGN",
        symbol: "₦",
        rate: RATE_SCALE,
        is_default: true,
        is_active: true,
    })
    .await?;
    let dollar = create!(Currency {
        name: "Dollar",
        code: "USD",
        symbol: "$",
        rate: 50_000,
        is_active: true,
    })
    .await?;
    let pound = create!(Currency {
        name: "Pound",
        code: "GBP",
        symbol: "£",
        rate: 40_000,
        is_active: true,
    })
    .await?;
    let member = User::factory().create().await?;
    app::actions::currencies::set_for_user(&mut member.clone(), Some(&dollar)).await?;

    app.put("/app-splash/default-currency")
        .acting_as(&editor)
        .json(json!({ "currency_id": dollar.id }))
        .await
        .assert_forbidden();

    app.put("/app-splash/default-currency")
        .acting_as(&owner)
        .json(json!({ "currency_id": dollar.id }))
        .await
        .assert_redirect();

    let rate = async |currency: &Currency| laravel::Result::<u64>::Ok(currency.fresh().await?.unwrap().rate);
    assert_eq!(rate(&dollar).await?, RATE_SCALE);
    assert_eq!(rate(&naira).await?, 2_000 * RATE_SCALE);
    assert_eq!(rate(&pound).await?, 80_000_000);
    assert!(dollar.fresh().await?.unwrap().is_default);
    assert!(!naira.fresh().await?.unwrap().is_default);
    assert_eq!(member.fresh().await?.unwrap().currency_id, None);

    app.delete(format!("/app-splash/currencies/{}", dollar.id))
        .acting_as(&owner)
        .await
        .assert_invalid(&["currency"]);
    assert!(dollar.fresh().await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_member_picks_a_display_currency(app: Application) -> laravel::Result<()> {
    let naira = create!(Currency {
        name: "Naira",
        code: "NGN",
        symbol: "₦",
        rate: RATE_SCALE,
        is_default: true,
        is_active: true,
    })
    .await?;
    let dollar = create!(Currency {
        name: "Dollar",
        code: "USD",
        symbol: "$",
        rate: 65_000,
        is_active: true,
    })
    .await?;
    let hidden = create!(Currency {
        name: "Rand",
        code: "ZAR",
        symbol: "R",
        rate: 1_200_000,
        is_active: false,
    })
    .await?;
    let member = User::factory().create().await?;

    app.put("/app/currency")
        .acting_as(&member)
        .json(json!({ "currency_id": dollar.id }))
        .await
        .assert_redirect();
    let member = member.fresh().await?.unwrap();
    assert_eq!(member.currency_id, Some(dollar.id));

    app.get("/app/transactions")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("currency.code", "USD");

    app.put("/app/currency")
        .acting_as(&member)
        .json(json!({ "currency_id": hidden.id }))
        .await
        .assert_invalid(&["currency_id"]);

    // The default is stored as no pick, so a later change of default carries the member along...
    app.put("/app/currency")
        .acting_as(&member)
        .json(json!({ "currency_id": naira.id }))
        .await
        .assert_redirect();
    assert_eq!(member.fresh().await?.unwrap().currency_id, None);

    Ok(())
}

#[laravel::test]
async fn an_account_with_ledger_rows_is_never_pruned(app: Application) -> laravel::Result<()> {
    let unverified = User::factory().unverified().create().await?;
    ledger::record(&NewTransaction::credit(
        unverified.id,
        TransactionGroup::Deposit,
        100,
        "Top-up",
    ))
    .await?;

    app.travel(10.days());
    app.command("account:prune-unverified").await.assert_successful();
    app.travel(10.days());
    app.command("account:prune-unverified").await.assert_successful();

    assert!(unverified.fresh().await?.is_some());
    assert!(app::actions::account_deletion::has_history(&unverified).await?);

    Ok(())
}
