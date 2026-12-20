use app::actions::ledger::{self, NewTransaction};
use app::models::{ActivityAction, ActivityLog, Notification, SiteConfig, TransactionGroup, User};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

#[laravel::test]
async fn a_member_downloads_their_data_without_the_secrets(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    ledger::record(&NewTransaction::credit(
        member.id,
        TransactionGroup::Deposit,
        12_345,
        "Card",
    ))
    .await?;
    Notification::factory().owned_by(&member).create().await?;
    ActivityLog::entry(ActivityAction::Login, "Signed in.")
        .by(&member)
        .save()
        .await?;

    let response = app.get("/app/data-export/file").acting_as(&member).await;
    response.assert_ok().assert_header_contains("cache-control", "no-store");

    let document: Value = serde_json::from_str(&response.text())?;
    assert_eq!(document["account"]["email"], json!(member.email));
    assert_eq!(document["transactions"][0]["amount"], json!("123.45"));
    assert_eq!(document["notifications"].as_array().map(Vec::len), Some(1));
    assert_eq!(document["activity"]["total_entries"], json!(1));
    assert_eq!(document["security"]["two_factor_enabled"], json!(false));

    let text = response.text();
    for secret in [
        "password\"",
        "remember_token",
        "recovery_codes",
        "credential_id",
        "\"gates\"",
    ] {
        assert!(!text.contains(secret), "the export carries {secret}");
    }

    app.assert_database_has(
        "activity_logs",
        json!({ "user_id": member.id, "action": "data_export" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_page_counts_what_the_file_holds(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    Notification::factory().owned_by(&member).count(2).create().await?;

    app.get("/app/data-export")
        .acting_as(&member)
        .await
        .assert_inertia()
        .component("account/DataExport")
        .contains("contents", json!({ "label": "Notifications", "count": 2 }));

    Ok(())
}

#[laravel::test]
async fn the_switch_closes_both_routes(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mut config = SiteConfig::load().await?;
    config.accounts.data_export = false;
    config.save().await?;

    app.get("/app/data-export").acting_as(&member).await.assert_not_found();
    app.get("/app/data-export/file")
        .acting_as(&member)
        .await
        .assert_not_found();

    Ok(())
}
