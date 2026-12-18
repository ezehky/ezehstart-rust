use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.timestamp("deletion_requested_at").nullable();
            table.timestamp("deletion_scheduled_at").nullable().index();
            table.timestamp("unverified_notice_sent_at").nullable();
            table.timestamp("inactivity_reminder_sent_at").nullable();
            // Set when an account is anonymized at the end of its deletion window. Every listing
            // leaves these rows out; only the deleted-accounts screen shows them...
            table.soft_deletes();
        })
        .await?;

    // One row per reminder actually sent. The unique pair is the claim, so two overlapping
    // runs can't both mail the same warning...
    tx.schema()
        .create("user_deletion_reminders", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("reminder").length(20);
            table.timestamp("sent_at").use_current();
            table.unique(["user_id", "reminder"]);
        })
        .await
}
