use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_profiles", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.unique(["user_id"]);
            table.string("gender").length(10).nullable();
            table.string("city").nullable();
            table.text("bio").nullable();
            table.string("work").nullable();
            table.timestamps();
        })
        .await?;

    // Append-only: a hash somebody used to sign in with, compared against and never edited...
    tx.schema()
        .create("password_histories", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("password");
            table.timestamp("created_at").use_current();
            table.index(["user_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("activity_logs", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("action").length(100).index();
            table.string("description").length(1000);
            table.json("original").nullable();
            table.json("changes").nullable();
            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(500).nullable();
            table.nullable_morphs("loggable");
            table.timestamp("created_at").use_current().index();
        })
        .await?;

    tx.schema()
        .create("site_settings", |table| {
            table.id();
            table.string("key").length(100).unique();
            table.json("value");
            table.timestamps();
        })
        .await
}
