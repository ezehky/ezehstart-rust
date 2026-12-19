use laravel::db::Transaction;

/// Currencies and the ledger. Every amount is an integer of minor units in the default
/// currency; a reader's own currency is applied when it is shown, never when it is stored.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("currencies", |table| {
            table.id();
            table.string("name").length(100);
            table.string("code").length(3).unique();
            table.string("symbol").length(20);
            table.string("symbol_position").length(10).default("before");
            // How many of this currency one unit of the default buys, in hundred-millionths.
            // The default is always exactly 100000000...
            table.big_integer("rate").unsigned().default(100_000_000);
            table.boolean("is_default").default(false).index();
            table.boolean("is_active").default(true).index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .alter("users", |table| {
            // The currency amounts are shown in; empty means the default...
            table.foreign_id("currency_id").nullable().constrained().null_on_delete();
        })
        .await?;

    tx.schema()
        .create("transactions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // The public identifier: a receipt never leaks how many transactions there are...
            table.string("reference").length(40).unique();
            table.string("transaction_type").length(20).index();
            table.string("transaction_group").length(40).index();
            table.string("transaction_wallet").length(20).default("balance").index();
            table.big_integer("amount").unsigned();
            table.string("description");
            table.string("via").length(30).default("platform").index();
            table.nullable_morphs("transactionable");
            table.string("status").length(30).default("confirmed").index();
            table.timestamps();
            table.index(["user_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("transaction_balances", |table| {
            table.id();
            // One snapshot per transaction: a second would mean the movement applied twice...
            table.foreign_id("transaction_id").unique().constrained().cascade_on_delete();
            table.big_integer("balance_before");
            table.big_integer("balance_after");
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("transaction_charges", |table| {
            table.id();
            table.foreign_id("transaction_id").constrained().cascade_on_delete();
            table.string("charge_type").length(20).default("fee");
            table.big_integer("amount").unsigned();
            table.timestamps();
            table.unique(["transaction_id", "charge_type"]);
        })
        .await?;

    tx.schema()
        .create("transaction_metas", |table| {
            table.id();
            table.foreign_id("transaction_id").unique().constrained().cascade_on_delete();
            table.json("content");
            table.timestamps();
        })
        .await
}
