use laravel::db::Transaction;

/// Reference data seeded from `database/data`: countries, their states or regions, and where a
/// profile says its holder lives. A place in use is switched off, never deleted.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("countries", |table| {
            table.id();
            table.string("name").index();
            // What the seeder matches on, so refreshing the list updates a country in place.
            table.string("iso2").length(2).unique();
            table.string("iso3").length(3).nullable();
            // Text: written with a plus, and some carry operator variants that aren't numbers.
            table.string("phone_code").length(10).nullable();
            table.string("currency").length(10).nullable();
            table.string("currency_symbol").length(10).nullable();
            // The emoji, not an image: it renders everywhere and costs no request.
            table.string("flag").length(20).nullable();
            table.boolean("is_active").default(true).index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("regions", |table| {
            table.id();
            table.foreign_id("country_id").constrained().cascade_on_delete();
            table.string("name").length(100);
            table.boolean("is_active").default(true).index();
            table.timestamps();
            table.unique(["country_id", "name"]);
        })
        .await?;

    tx.schema()
        .alter("user_profiles", |table| {
            table.foreign_id("country_id").nullable().constrained().null_on_delete();
            table.foreign_id("region_id").nullable().constrained().null_on_delete();
        })
        .await
}
