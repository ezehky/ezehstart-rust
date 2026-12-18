use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("faqs", |table| {
            table.id();
            table.string("faq_type").length(30).default("general").index();
            table.string("question");
            // Sanitised rich text: a paragraph with a short list runs past 255 characters at once...
            table.text("answer");
            table.integer("flow_order").unsigned().default(0);
            table.boolean("is_active").default(true).index();
            table.timestamps();
        })
        .await
}
