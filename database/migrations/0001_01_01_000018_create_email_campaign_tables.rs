use laravel::db::Transaction;

/// Marketing email: reusable sections, templates to start from, campaigns, and one row per
/// address a campaign went to.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    // A saved run of blocks (a footer, a call to action) in the same shape a campaign's own
    // content takes. One default per type, kept by `actions::email_templates`, not by an index...
    tx.schema()
        .create("email_sections", |table| {
            table.id();
            table.string("name");
            table.string("section_type").length(20).default("custom").index();
            table.json("content");
            table.boolean("is_default").default(false);
            table.integer("used_count").unsigned().default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("email_templates", |table| {
            table.id();
            table.foreign_id("footer_section_id").nullable().references("email_sections").null_on_delete();
            table.string("name").index();
            table.string("description").length(500).nullable();
            // A campaign started from a template copies these, so a later edit here never
            // reaches a campaign that already exists.
            table.json("content");
            table.json("design");
            table.integer("used_count").unsigned().default(0);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("email_campaigns", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.foreign_id("email_template_id").nullable().references("email_templates").null_on_delete();
            table.foreign_id("footer_section_id").nullable().references("email_sections").null_on_delete();
            // Internal only, never put in the email.
            table.string("name");
            table.string("subject");
            table.string("preview_text").length(500).nullable();
            table.string("from_name");
            table.string("from_email");
            table.string("reply_to").nullable();
            table.json("content");
            table.json("design");
            table.string("audience").length(20).default("newsletter");
            // Only for the specific-addresses audience.
            table.json("recipient_emails").nullable();
            table.integer("estimated_recipients").unsigned().nullable();
            table.string("status").length(20).default("draft").index();
            table.timestamp("scheduled_at").nullable().index();
            table.timestamp("sent_at").nullable();
            // A repeat never re-sends this row: finishing copies it into the next occurrence,
            // so the sent listing stays a record of what actually went out.
            table.string("recurrence").length(20).default("none");
            table.timestamp("recurrence_ends_at").nullable();
            table.foreign_id("recurs_from_id").nullable().references("email_campaigns").null_on_delete();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("email_campaign_recipients", |table| {
            table.id();
            table.foreign_id("email_campaign_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.string("email");
            table.string("status").length(20).default("pending").index();
            table.text("error").nullable();
            table.timestamp("sent_at").nullable();
            table.timestamps();
            // An address is written once per campaign, so an overlapping run can't mail it twice.
            table.unique(["email_campaign_id", "email"]);
        })
        .await
}
