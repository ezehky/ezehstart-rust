use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // Every version of a policy is its own row and none is ever deleted: a consent record points
    // at the exact text somebody accepted, and evidence you can edit afterwards isn't evidence...
    tx.schema()
        .create("policies", |table| {
            table.id();
            table.string("policy_type").length(30).index();
            table.string("version").length(20);
            table.string("title");
            table.string("intro").length(500).nullable();
            // Sanitised HTML from the rich-text editor...
            table.long_text("content");
            table.boolean("requires_consent").default(false);
            table.string("status").length(20).default("draft").index();
            table.timestamp("effective_at").nullable();
            table.timestamps();
            table.unique(["policy_type", "version"]);
        })
        .await?;

    tx.schema()
        .create("user_consents", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // Restricts rather than cascades: deleting a policy somebody accepted should fail loudly...
            table.foreign_id("policy_id").constrained().restrict_on_delete();
            table.timestamp("accepted_at").use_current();
            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(500).nullable();
            table.unique(["user_id", "policy_id"]);
        })
        .await
}
