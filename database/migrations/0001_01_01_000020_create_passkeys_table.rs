use laravel::db::Transaction;

/// WebAuthn keys held on an account holder's device. Only the public half ever reaches the
/// server, so a leaked row signs nobody in.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("passkeys", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            // What the account holder called the device: "Work laptop", not a key fingerprint.
            table.string("name").length(100);
            // Base64url. Unique, so one device's key can never belong to two accounts.
            table.string("credential_id").length(1024).unique();
            // The random handle the device stores with the key and answers with at sign-in. Shared
            // by all of an account's keys, and checked against the row the credential id finds.
            table.string("user_handle").length(36).index();
            // The serialised `webauthn_rs::Passkey`: public key, algorithm and sign counter.
            table.text("credential");
            table.timestamp("last_used_at").nullable();
            table.timestamps();
        })
        .await
}
