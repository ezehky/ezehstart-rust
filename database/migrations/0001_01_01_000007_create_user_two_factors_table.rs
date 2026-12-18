use laravel::db::Transaction;

/// A table of its own rather than columns on users: the secret and the recovery codes are the
/// most sensitive values in the schema, and keeping them off the model every request loads
/// keeps them out of memory, caches and log dumps.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_two_factors", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.unique(["user_id"]);
            // Encrypted by the model. Set when enrolment starts; live only once confirmed_at is...
            table.text("secret").nullable();
            table.text("recovery_codes").nullable();
            // "Remember this device", stored only as a hash so a stolen database hands nobody a second factor...
            table.string("remember_token").nullable();
            table.timestamp("remember_expires_at").nullable();
            table.integer("recovery_generated_count").unsigned().default(0);
            // The last time step accepted, so one code can't be replayed inside its window...
            table.big_integer("last_used_step").unsigned().nullable();
            table.timestamp("confirmed_at").nullable();
            table.timestamp("last_used_at").nullable();
            table.timestamps();
        })
        .await
}
