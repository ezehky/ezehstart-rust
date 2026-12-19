use laravel::db::Transaction;

/// Subscriptions: the plans on offer, their prices and features, each price's copy on a vendor,
/// and the subscription rows kept in step with what the vendor bills.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("subscription_plans", |table| {
            table.id();
            table.string("name").length(150);
            table.string("slug").length(170).unique();
            table.text("description").nullable();
            table.boolean("is_free").default(false);
            table.boolean("is_recommended").default(false);
            table.integer("trial_days").unsigned().default(0);
            // Everything in that plan comes with this one. Restricted, so a plan another
            // builds on can't vanish from under it...
            table
                .foreign_id("includes_plan_id")
                .nullable()
                .references("subscription_plans")
                .restrict_on_delete();
            table.boolean("is_active").default(true).index();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("subscription_plan_prices", |table| {
            table.id();
            table.foreign_id("subscription_plan_id").constrained().cascade_on_delete();
            table.string("billing_interval").length(20);
            table.big_integer("amount").unsigned();
            table.string("currency").length(10);
            table.boolean("is_active").default(true);
            table.timestamps();
            table.unique(["subscription_plan_id", "billing_interval"]);
        })
        .await?;

    tx.schema()
        .create("subscription_plan_features", |table| {
            table.id();
            table.foreign_id("subscription_plan_id").constrained().cascade_on_delete();
            table.string("feature").length(60);
            // Null is unlimited...
            table.big_integer("feature_limit").unsigned().nullable();
            table.timestamps();
            table.unique(["subscription_plan_id", "feature"]);
        })
        .await?;

    tx.schema()
        .create("subscription_plan_vendors", |table| {
            table.id();
            table.foreign_id("subscription_plan_id").constrained().cascade_on_delete();
            table.foreign_id("subscription_plan_price_id").constrained().cascade_on_delete();
            table.string("vendor").length(40);
            // Emptied when the price changes, so the next checkout creates a fresh copy...
            table.string("vendor_plan_id").default("");
            table.string("vendor_product_id").nullable();
            table.timestamps();
            table.unique(["subscription_plan_price_id", "vendor"]);
        })
        .await?;

    tx.schema()
        .create("subscriptions", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("subscription_plan_id").constrained().restrict_on_delete();
            table
                .foreign_id("subscription_plan_price_id")
                .nullable()
                .constrained()
                .restrict_on_delete();
            // Null for a trial, which no vendor bills...
            table.string("vendor").length(40).nullable();
            table.string("vendor_subscription_id").nullable().index();
            table.string("vendor_customer_id").nullable();
            table.string("vendor_plan_id").nullable();
            table.text("vendor_token").nullable();
            table.big_integer("amount").unsigned().default(0);
            table.string("currency").length(10);
            table.string("billing_interval").length(20).nullable();
            table.string("status").length(20).default("pending");
            table.timestamp("current_period_ends_at").nullable();
            table.boolean("cancel_at_period_end").default(false);
            table.timestamp("cancelled_at").nullable();
            table.timestamp("ended_at").nullable();
            table.timestamps();
            table.index(["user_id", "status"]);
        })
        .await
}
