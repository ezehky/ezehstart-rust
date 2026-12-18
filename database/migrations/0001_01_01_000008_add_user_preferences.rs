use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // What each account keeps for itself, such as the columns it hides on each listing...
    tx.schema()
        .alter("users", |table| {
            table.json("preferences").nullable();
        })
        .await
}
