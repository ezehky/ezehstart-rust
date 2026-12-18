use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("name").length(100);
            table.string("slug").length(120).unique();
            table.string("description").nullable();
            // Null means never configured, which grants nothing rather than everything...
            table.json("gates").nullable();
            table.boolean("is_active").default(true);
            table.boolean("is_protected").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("role_user", |table| {
            table.foreign_id("role_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.unique(["role_id", "user_id"]);
        })
        .await
}
