use app::actions::file_storage;
use app::models::{ActivityAction, ActivityLog, GateAccess, Image, Role, SiteConfig, User};
use laravel::http::client::Attachment;
use laravel::storage;
use laravel::testing::prelude::*;

fn with_r2() -> Application {
    app::testing::configure()
        .with_envs([
            ("R2_ACCESS_KEY_ID", "key"),
            ("R2_SECRET_ACCESS_KEY", "secret"),
            ("R2_BUCKET", "media"),
            ("R2_ENDPOINT", "https://account.r2.cloudflarestorage.com"),
            ("R2_PUBLIC_URL", "https://media.example.com"),
        ])
        .create()
}

async fn switch_cloud(on: bool) -> laravel::Result<()> {
    let mut config = SiteConfig::load().await?;
    config.storage.cloud = on;
    config.save().await
}

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("config.file-storage".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test(app = with_r2)]
async fn new_uploads_go_to_r2_once_it_is_switched_on(app: Application) -> laravel::Result<()> {
    let local = storage::fake("public")?;
    let r2 = storage::fake("r2")?;
    let member = User::factory().create().await?;
    switch_cloud(true).await?;

    app.post("/app/images")
        .acting_as(&member)
        .from("/app/images")
        .attach("files[]", Attachment::fake_image("beach.png", 40, 40))
        .await
        .assert_redirect();

    let image = member.images().first_or_fail().await?;

    assert_eq!(image.disk, "r2");
    r2.assert_exists(&image.file_path).await;
    local.assert_missing(&image.file_path).await;
    assert_eq!(
        image.url().await?,
        format!("https://media.example.com/{}", image.file_path)
    );

    Ok(())
}

#[laravel::test]
async fn the_switch_alone_never_sends_uploads_to_a_bucket_without_keys(app: Application) -> laravel::Result<()> {
    let local = storage::fake("public")?;
    let member = User::factory().create().await?;
    switch_cloud(true).await?;

    app.post("/app/images")
        .acting_as(&member)
        .from("/app/images")
        .attach("files[]", Attachment::fake_image("beach.png", 40, 40))
        .await
        .assert_redirect();

    let image = member.images().first_or_fail().await?;

    assert_eq!(image.disk, "public");
    local.assert_exists(&image.file_path).await;
    assert_eq!(file_storage::missing_env().len(), 4);

    Ok(())
}

#[laravel::test(app = with_r2)]
async fn a_saved_public_address_replaces_the_one_in_env(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Modify).await?;

    app.put("/app-splash/file-storage")
        .acting_as(&admin)
        .from("/app-splash/file-storage")
        .form([("cloud", "1"), ("public_url", "http://insecure.example.com")])
        .await
        .assert_invalid(&["public_url"]);

    app.put("/app-splash/file-storage")
        .acting_as(&admin)
        .form([("cloud", "1"), ("public_url", "https://cdn.example.com/")])
        .await
        .assert_redirect();

    let config = SiteConfig::load().await?;

    assert!(config.storage.cloud);
    assert_eq!(
        file_storage::public_url(&config).as_deref(),
        Some("https://cdn.example.com")
    );
    assert_eq!(file_storage::active_disk(&config), "r2");

    Ok(())
}

#[laravel::test(app = with_r2)]
async fn the_sync_moves_images_in_batches_and_skips_what_it_cannot_move(app: Application) -> laravel::Result<()> {
    let local = storage::fake("public")?;
    let r2 = storage::fake("r2")?;
    let admin = admin_with(GateAccess::Modify).await?;
    switch_cloud(true).await?;

    let images = Image::factory().count(12).create().await?;
    for image in &images[1..] {
        storage::disk("public")?.put(&image.file_path, "pixels").await?;
    }
    let missing = &images[0];

    app.post("/app-splash/storage-syncs")
        .acting_as(&admin)
        .from("/app-splash/file-storage")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("sync.moved", 9)
        .flash("sync.failed", vec![missing.id])
        .flash("sync.remaining", 2);

    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::StorageSync))
            .await?
            .is_none()
    );

    app.post("/app-splash/storage-syncs")
        .acting_as(&admin)
        .from("/app-splash/file-storage")
        .json(serde_json::json!({ "skip": [missing.id], "moved": 9 }))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("sync.moved", 2)
        .flash("sync.remaining", 0);

    for image in &images[1..] {
        let image = Image::find_or_fail(image.id).await?;
        assert_eq!(image.disk, "r2");
        r2.assert_contents(&image.file_path, "pixels").await;
        local.assert_missing(&image.file_path).await;
    }
    assert_eq!(Image::find_or_fail(missing.id).await?.disk, "public");

    let log = ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::StorageSync))
        .await?
        .expect("the finished sync is logged");
    assert_eq!(log.description, "Moved 11 files to Cloudflare R2.");

    Ok(())
}

#[laravel::test(app = with_r2)]
async fn only_modify_access_runs_a_sync(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;

    app.get("/app-splash/file-storage")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .component("admin/FileStorage")
        .equals("status.configured", true);

    app.post("/app-splash/storage-syncs")
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_sync_is_refused_while_r2_is_not_configured(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Modify).await?;

    app.post("/app-splash/storage-syncs")
        .acting_as(&admin)
        .await
        .assert_status(422);

    Ok(())
}
