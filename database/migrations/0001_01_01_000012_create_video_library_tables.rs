use laravel::db::Transaction;

/// A second set of tables rather than a shared media one: the two libraries are browsed apart,
/// and a folder of banners has nothing to say about videos.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("video_folders", |table| {
            table.id();
            table.foreign_id("user_id").nullable().constrained().cascade_on_delete();
            table.foreign_id("parent_id").nullable().references("video_folders").null_on_delete();
            table.string("name").index();
            table.string("slug");
            table.string("visibility").length(20).default("private").index();
            table.string("visible_to_type").length(20).nullable();
            table.timestamps();
            table.unique(["user_id", "parent_id", "slug"]);
        })
        .await?;

    tx.schema()
        .create("videos", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("video_folder_id").nullable().constrained().null_on_delete();
            table.string("title").index();
            table.string("provider").length(20).index();
            // The provider's own id, never a URL: the player address is rebuilt from the pair...
            table.string("video_id").length(64);
            table.text("description").nullable();
            table.integer("duration").unsigned().nullable();
            table.string("visibility").length(20).default("private").index();
            table.string("visible_to_type").length(20).nullable();
            table.timestamps();
            // Two people may each keep the same video; one person adding it twice is a slip...
            table.unique(["user_id", "provider", "video_id"]);
            table.index(["user_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .create("video_usages", |table| {
            table.id();
            table.foreign_id("video_id").constrained().restrict_on_delete();
            table.string("usable_type").length(50);
            table.big_integer("usable_id").unsigned();
            table.string("field").length(50).default("video");
            table.timestamp("created_at").use_current();
            table.unique(["video_id", "usable_type", "usable_id", "field"]);
            table.index(["usable_type", "usable_id"]);
        })
        .await
}
