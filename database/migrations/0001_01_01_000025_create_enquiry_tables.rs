use laravel::db::Transaction;

/// The contact form's enquiries, the people who send them, and the roles on the careers page
/// an application can name.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("career_openings", |table| {
            table.id();
            // What the Apply link carries. Made once from the first title and never rewritten,
            // so retitling a role doesn't break a link somebody was already sent.
            table.string("slug").unique();
            table.string("title");
            table.string("department").length(30).index();
            table.string("team").length(120).nullable();
            table.string("location").length(150);
            table.string("employment_type").length(20);
            table.string("summary").length(600);
            table.integer("flow_order").unsigned().default(0);
            table.boolean("is_active").default(true).index();
            table.timestamps();
        })
        .await?;

    // Once per address: a second enquiry updates the name rather than storing it again.
    tx.schema()
        .create("enquirers", |table| {
            table.id();
            table.string("name");
            table.string("email").length(190).unique();
            // The latest CV this person sent, kept so an application sent without one takes it.
            // The file is on the private `local` disk, never a public one.
            table.string("cv_url").length(500).nullable();
            table.string("cv_path").length(500).nullable();
            table.string("cv_name").length(190).nullable();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("enquiries", |table| {
            table.id();
            table.foreign_id("enquirer_id").constrained().cascade_on_delete();
            // An application outlives its role: closing a role mustn't take its applications.
            table
                .foreign_id("career_opening_id")
                .nullable()
                .constrained()
                .null_on_delete();
            // The CV this one was sent with, so a later upload never changes what it said.
            table.string("cv_url").length(500).nullable();
            table.string("cv_path").length(500).nullable();
            table.string("cv_name").length(190).nullable();
            table.string("company").nullable();
            table.text("description");
            table.string("ip_address").length(45).nullable();
            // Set once the notice went out; empty on an old row means mail was failing then.
            table.timestamp("notified_at").nullable();
            table.string("enquiry_type").length(30).index();
            table.string("status").length(20).default("new").index();
            table.timestamps();
        })
        .await
}
