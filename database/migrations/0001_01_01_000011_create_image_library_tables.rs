use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("image_folders", |table| {
            table.id();
            // Null is a shared folder the site owns; a member's folders go with the member...
            table.foreign_id("user_id").nullable().constrained().cascade_on_delete();
            // Deleting a parent promotes its children to the root rather than taking the subtree...
            table.foreign_id("parent_id").nullable().references("image_folders").null_on_delete();
            table.string("name").index();
            table.string("slug");
            table.string("visibility").length(20).default("private").index();
            table.string("visible_to_type").length(20).nullable();
            table.timestamps();
            table.unique(["user_id", "parent_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("images", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // A folder is a label: losing one drops its images back to the root, never the files...
            table.foreign_id("image_folder_id").nullable().constrained().null_on_delete();
            table.string("title").index();
            // Written once at upload and never again: every page using the image points here...
            table.string("file_path").unique();
            table.string("disk").length(20).default("public");
            table.string("mime_type").length(100);
            table.string("extension").length(10);
            table.big_integer("size").unsigned();
            table.integer("width").unsigned().nullable();
            table.integer("height").unsigned().nullable();
            table.string("alt_text").length(500).nullable();
            table.string("visibility").length(20).default("private").index();
            table.string("visible_to_type").length(20).nullable();
            table.timestamps();
            table.index(["user_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("image_usages", |table| {
            table.id();
            // Restrict, not cascade: this row is the reason an image in use refuses to be deleted...
            table.foreign_id("image_id").constrained().restrict_on_delete();
            table.string("usable_type").length(50);
            table.big_integer("usable_id").unsigned();
            table.string("field").length(50).default("image");
            table.timestamp("created_at").use_current();
            table.unique(["image_id", "usable_type", "usable_id", "field"]);
            table.index(["usable_type", "usable_id"]);
        })
        .await
}
