use laravel::db::Transaction;

/// Gateway payments: which vendor a ledger row went through, and every webhook a vendor sent.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("transaction_gateways", |table| {
            table.id();
            table.foreign_id("transaction_id").unique().constrained().cascade_on_delete();
            table.string("vendor").length(40).default("manual").index();
            // What the vendor was asked to charge in, so money settled in another currency is
            // held for review rather than credited at face value...
            table.string("currency").length(10).nullable();
            // The vendor's own ids are all a webhook arrives holding, so they're indexed...
            table.string("gateway_id").nullable().index();
            table.string("gateway_request_id").nullable().index();
            table.string("gateway_url").length(2000).nullable();
            table.string("channel").length(100).nullable();
            table.string("failure_reason").nullable();
            table.timestamp("expires_at").nullable();
            table.timestamp("paid_at").nullable();
            table.timestamp("verified_at").nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("payment_webhooks", |table| {
            table.id();
            table.string("vendor").length(40).index();
            // The vendor's event id, or a hash of the body. Unique with the vendor, so a retried
            // delivery is refused by the database rather than worked twice...
            table.string("event_key").length(191);
            table.string("event_name").length(191).nullable();
            table.string("topic").length(30).default("other").index();
            table.string("reference").length(200).nullable().index();
            table.json("payload");
            table.string("status").length(20).default("pending").index();
            table.integer("attempts").unsigned().default(0);
            table.text("last_error").nullable();
            table.timestamp("processed_at").nullable();
            table.timestamps();
            table.unique(["vendor", "event_key"]);
        })
        .await
}
