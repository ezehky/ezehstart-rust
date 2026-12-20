use laravel::db::Transaction;

/// Google, GitHub or Facebook identities an account signs in with. No access token is kept:
/// the identity is only asked who someone is, once per sign-in, never acted on later.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("user_connected_accounts", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // A `SocialProvider` case.
            table.string("provider").length(20);
            // The provider's own stable id. An email can change on the provider's side; this can't.
            table.string("provider_id").length(191);
            // What the security page shows, so a member can tell which account is connected.
            table.string("nickname").nullable();
            table.string("email").nullable();
            table.timestamp("last_used_at").nullable();
            table.timestamps();
            table.unique(["provider", "provider_id"]);
            table.unique(["user_id", "provider"]);
        })
        .await
}
