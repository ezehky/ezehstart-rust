use laravel::db::Transaction;

/// A template can stand in for one of the emails the app sends on its own (`SystemEmail`).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("email_templates", |table| {
            // Read only when the template stands in for a system email: a campaign carries its own.
            table.string("subject").nullable();
            // Unique, so a slot has one design at most; null is an ordinary template.
            table.string("system_email").length(40).nullable().unique();
        })
        .await
}
