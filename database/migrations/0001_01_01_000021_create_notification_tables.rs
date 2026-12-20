use laravel::db::Transaction;

/// The bell menu, the kinds of notice an account may switch off, and each account's switches.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("notifications", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // A `NotificationTopic` key, kept as text so a topic retired from the code still reads.
            table.string("topic").length(60);
            table.string("message").length(500);
            table.string("url").length(500).nullable();
            table.timestamp("read_at").nullable();
            table.timestamps();
            table.index(["user_id", "read_at"]);
        })
        .await?;

    // Rows rather than enum cases, so an administrator can add a kind (a campaign audience) or
    // silence one for everybody without a deploy. The kinds the code raises are seeded by slug.
    tx.schema()
        .create("notification_types", |table| {
            table.id();
            table.string("slug").length(100).unique();
            table.string("title");
            table.string("description").length(1000).nullable();
            table.integer("flow_order").unsigned().default(0);
            // Off means nobody receives it, whatever their own switch says.
            table.boolean("is_active").default(true).index();
            // What an account that never touched its switch gets: opt-out or opt-in.
            table.boolean("enabled_by_default").default(true);
            table.timestamps();
        })
        .await?;

    // Only a choice an account made is stored; no row means the type's default...
    tx.schema()
        .create("notification_preferences", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("notification_type_id").constrained().cascade_on_delete();
            table.boolean("enabled");
            table.timestamps();
            table.unique(["user_id", "notification_type_id"]);
        })
        .await?;

    tx.schema()
        .alter("email_campaigns", |table| {
            // Read only by the notification-type audience.
            table
                .foreign_id("notification_type_id")
                .nullable()
                .constrained()
                .null_on_delete();
        })
        .await
}
