use laravel::db::Transaction;

/// The mailing list and the popup that grows it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // An address, not an account: signing up never creates a user. A member who signs up is
    // linked by user_id, and the link goes (the address stays) if the account does...
    tx.schema()
        .create("newsletter_subscribers", |table| {
            table.id();
            table.string("email").unique();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.timestamp("unsubscribed_at").nullable().index();
            table.string("ip_address").length(45).nullable();
            table.timestamps();
        })
        .await?;

    // Only the latest live row is ever shown, so older ones are history, not a queue.
    tx.schema()
        .create("announcements", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            // Both optional: an image-only promo carries its message in the picture.
            table.string("title").nullable();
            table.text("body").nullable();
            table.foreign_id("image_id").nullable().constrained().null_on_delete();
            table.string("icon").length(60).nullable();
            table.string("link_url").length(500).nullable();
            table.string("link_label").length(60).nullable();
            table.boolean("show_newsletter").default(true);
            table.string("layout").length(20).default("stacked");
            // An open end means "from now" or "until replaced".
            table.timestamp("starts_at").nullable();
            table.timestamp("ends_at").nullable();
            table.boolean("is_active").default(true);
            table.timestamps();
            table.index(["is_active", "starts_at", "ends_at"]);
        })
        .await
}
