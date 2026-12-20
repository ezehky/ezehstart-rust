use laravel::db::Transaction;

/// The payees a checkout can be split with. The vendor holds the subaccount and pays its share
/// out; a row here is only written once the vendor has accepted it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payment_subaccounts", |table| {
            table.id();
            table.string("vendor").length(20).index();
            table.string("business_name").length(150);
            table.string("description").length(250).nullable();
            table.string("subaccount_code").length(191);
            // Flutterwave updates a subaccount by its numeric id, not by the code a checkout carries.
            table.string("vendor_record_id").length(100).nullable();
            table.string("bank_code").length(50);
            table.string("bank_name").length(150).nullable();
            table.string("account_number").length(30);
            // What the vendor resolved the account to: who the money actually reaches.
            table.string("account_name").length(150).nullable();
            table.string("contact_email").length(190).nullable();
            table.string("contact_phone").length(30).nullable();
            table.string("currency").length(3);
            // Hundredths of a percent, like the fee terms: 1250 keeps 12.5% for the site.
            table.integer("platform_bps").unsigned().default(0);
            table.boolean("is_active").default(true);
            table.timestamps();
            table.unique(["vendor", "subaccount_code"]);
        })
        .await?;

    tx.schema()
        .alter("transaction_gateways", |table| {
            table
                .foreign_id("payment_subaccount_id")
                .nullable()
                .constrained()
                .null_on_delete();
        })
        .await
}
