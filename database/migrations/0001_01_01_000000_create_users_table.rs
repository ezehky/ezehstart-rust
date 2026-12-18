use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("users", |table| {
            table.id();
            table.string("name");
            table.string("email").unique();
            table.timestamp("email_verified_at").nullable();
            table.string("password");
            table.string("phone_number").length(20).nullable();
            table.string("avatar").nullable();
            // Which workspace this account signs in to: fixed in code, never a row...
            table.string("user_type").length(20).default("user").index();
            table.string("status").length(30).default("active").index();
            // An admin's personal override of the merged role gates. Null inherits the roles...
            table.json("gates").nullable();
            table.string("timezone").length(64).nullable();
            table.timestamp("last_seen_at").nullable();
            table.remember_token();
            table.timestamps();
        })
        .await
}
