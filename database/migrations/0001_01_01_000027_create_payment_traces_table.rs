use laravel::db::Transaction;

/// One row per call to a payment vendor, written only while PAYMENTS_TRACING is on, with every
/// credential and card field replaced before it is stored.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("payment_traces", |table| {
            table.id();
            // Null for calls that belong to no one payment: a token, a plan sync, a bank list.
            table
                .foreign_id("transaction_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("vendor").length(20).index();
            table.string("step").length(20).index();
            table.string("method").length(10).nullable();
            table.string("endpoint").length(500).nullable();
            table.integer("http_status").unsigned().nullable();
            table.integer("duration_ms").unsigned().nullable();
            table.boolean("succeeded").default(false).index();
            table.string("message").length(500).nullable();
            table.json("context").nullable();
            table.timestamps();
            table.index(["created_at"]);
        })
        .await
}
