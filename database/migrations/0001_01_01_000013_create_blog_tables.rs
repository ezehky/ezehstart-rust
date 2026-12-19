use laravel::db::Transaction;

/// Posts and the taxonomy they hang off. Categories and tags are polymorphic, so a later
/// products feature reuses both tables rather than adding a second set and a second screen.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("categories", |table| {
            table.id();
            table.foreign_id("parent_id").nullable().references("categories").null_on_delete();
            // What it's a category of: slugs are unique per group, so "news" can be both...
            table.string("category_group").length(30).index();
            table.string("name").index();
            table.string("slug");
            table.text("description").nullable();
            table.integer("flow_order").unsigned().default(0);
            table.boolean("is_active").default(true).index();
            table.timestamps();
            table.unique(["category_group", "slug"]);
        })
        .await?;

    tx.schema()
        .create("categorizables", |table| {
            table.id();
            table.foreign_id("category_id").constrained().cascade_on_delete();
            table.morphs("categorizable");
            table.timestamps();
            table.unique(["category_id", "categorizable_type", "categorizable_id"]);
        })
        .await?;

    tx.schema()
        .create("tags", |table| {
            table.id();
            table.string("name").unique();
            table.string("slug").unique();
            table.boolean("is_active").default(true).index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("taggables", |table| {
            table.id();
            table.foreign_id("tag_id").constrained().cascade_on_delete();
            table.morphs("taggable");
            table.timestamps();
            table.unique(["tag_id", "taggable_type", "taggable_id"]);
        })
        .await?;

    tx.schema()
        .create("posts", |table| {
            table.id();
            // An author's account can go; the post stays, bylined with the site's name...
            table.foreign_id("user_id").nullable().constrained().null_on_delete();
            table.foreign_id("image_id").nullable().constrained().null_on_delete();
            table.string("title").unique();
            table.string("slug").unique();
            table.string("excerpt").length(500);
            table.text("content");
            table.integer("read_minutes").unsigned().default(1);
            table.big_integer("views").unsigned().default(0);
            table.string("meta_title").nullable();
            table.string("meta_description").length(500).nullable();
            table.string("status").length(20).default("draft").index();
            table.timestamp("published_at").nullable().index();
            table.boolean("is_featured").default(false).index();
            table.timestamps();
        })
        .await
}
