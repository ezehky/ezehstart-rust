use laravel::db::Transaction;

/// An account may have no password: one made by an email code, a passkey or a provider signs
/// in that way until its holder sets one.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("password").nullable().change();
        })
        .await
}
