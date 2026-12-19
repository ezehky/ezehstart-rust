use std::io::Cursor;

use app::actions::{account_deletion, image_library};
use app::models::{ActivityAction, GateAccess, Image, ImageFolder, MediaVisibility, Role, SiteConfig, User, UserType};
use image::{ImageFormat, Rgb, RgbImage};
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::storage;
use laravel::testing::prelude::*;

fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
    let pixels = RgbImage::from_fn(width, height, |x, y| Rgb([(x % 256) as u8, (y % 256) as u8, 120]));
    let mut bytes = Cursor::new(Vec::new());

    pixels.write_to(&mut bytes, format).unwrap();

    bytes.into_inner()
}

fn photo(name: &str, width: u32, height: u32) -> Attachment {
    Attachment::from_data(picture(width, height, ImageFormat::Jpeg), name)
}

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("content.image-library".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn only_image_of(user: &User) -> laravel::Result<Image> {
    let mut images = user.images().get().await?;

    assert_eq!(images.len(), 1);

    Ok(images.remove(0))
}

#[laravel::test]
async fn a_large_photo_is_stored_as_webp_and_kept_private_for_a_member(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let member = User::factory().create().await?;

    app.post("/app/images")
        .acting_as(&member)
        .from("/app/images")
        .attach("files[]", photo("Beach day.jpg", 3000, 1500))
        .form([("visibility", "public")])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("library/Images")
        .flash("upload.skipped", 0)
        .flash("upload.rejected", 0);

    let image = only_image_of(&member).await?;

    assert_eq!(image.title, "Beach day");
    assert_eq!(image.mime_type, "image/webp");
    assert_eq!((image.width, image.height), (Some(2560), Some(1280)));
    assert!(
        image
            .file_path
            .starts_with(&format!("library/{}/beach-day-", member.id))
    );
    assert_eq!(image.visibility, MediaVisibility::Private);
    disk.assert_exists(&image.file_path).await;
    app.assert_database_has(
        "activity_logs",
        json!({ "action": "image_upload", "loggable_id": image.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn the_quota_stops_a_member_and_anything_not_a_picture_is_turned_away(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let member = User::factory().create().await?;
    let mut config = SiteConfig::load().await?;
    config.uploads.user_image_limit = 1;
    config.save().await?;

    app.post("/app/images")
        .acting_as(&member)
        .from("/app/images")
        .attach("files[]", Attachment::from_data(b"not a picture".to_vec(), "notes.png"))
        .attach("files[]", Attachment::fake_image("one.png", 40, 40))
        .attach("files[]", Attachment::fake_image("two.png", 40, 40))
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("upload.rejected", 1)
        .flash("upload.skipped", 1);

    assert_eq!(member.images().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn renaming_and_cropping_keep_the_address(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let member = User::factory().create().await?;

    app.post("/app/images")
        .acting_as(&member)
        .attach(
            "files[]",
            Attachment::from_data(picture(400, 200, ImageFormat::Png), "wide.png"),
        )
        .await
        .assert_redirect();

    let image = only_image_of(&member).await?;

    app.put(format!("/app/images/{}", image.id))
        .acting_as(&member)
        .form([("title", "Renamed"), ("alt_text", "A gradient")])
        .await
        .assert_redirect();

    app.put(format!("/app/images/{}/crop", image.id))
        .acting_as(&member)
        .form([("x", "0.25"), ("y", "0"), ("width", "0.5"), ("height", "1")])
        .await
        .assert_redirect();

    let cropped = image.fresh().await?.unwrap();

    assert_eq!(cropped.title, "Renamed");
    assert_eq!(cropped.file_path, image.file_path);
    assert_eq!((cropped.width, cropped.height), (Some(200), Some(200)));
    let stored = disk.get(&image.file_path).await?;
    assert_eq!(image::load_from_memory(&stored).unwrap().width(), 200);

    app.put(format!("/app/images/{}/crop", image.id))
        .acting_as(&member)
        .form([("x", "0"), ("y", "0"), ("width", "0.01"), ("height", "0.01")])
        .await
        .assert_invalid(&["width"]);

    Ok(())
}

#[laravel::test]
async fn an_image_in_use_refuses_to_be_deleted(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let member = User::factory().create().await?;

    app.post("/app/images")
        .acting_as(&member)
        .attach("files[]", Attachment::fake_image("cover.png", 40, 40))
        .await
        .assert_redirect();

    let image = only_image_of(&member).await?;
    image_library::sync_usages("post", 7, "cover", &[image.id, image.id]).await?;

    app.delete("/app/images")
        .acting_as(&member)
        .form([("ids[]", image.id.to_string())])
        .await
        .assert_redirect();

    app.assert_model_exists(&image).await;

    image_library::sync_usages("post", 7, "cover", &[]).await?;

    app.delete("/app/images")
        .acting_as(&member)
        .form([("ids[]", image.id.to_string())])
        .await
        .assert_redirect();

    app.assert_model_missing(&image).await;
    disk.assert_missing(&image.file_path).await;

    Ok(())
}

#[laravel::test]
async fn a_member_never_reaches_another_library(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let theirs = Image::factory().create().await?;

    app.get("/app/images")
        .acting_as(&member)
        .await
        .assert_inertia()
        .has_count("images.data", 0);

    app.put(format!("/app/images/{}", theirs.id))
        .acting_as(&member)
        .form([("title", "Mine now")])
        .await
        .assert_not_found();

    app.delete("/app/images")
        .acting_as(&member)
        .form([("ids[]", theirs.id.to_string())])
        .await
        .assert_redirect();

    app.assert_model_exists(&theirs).await;

    Ok(())
}

#[laravel::test]
async fn member_uploads_stay_out_of_the_admin_library(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::View).await?;
    let member = User::factory().create().await?;
    let members_image = create!(Image::factory() { user: &member }).await?;
    let sites_image = create!(Image::factory() { user: &admin }).await?;

    app.get("/app-splash/images")
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("images.data", 1)
        .equals("images.data.0.id", sites_image.id)
        .equals("abilities.upload", false);

    let role = Role::factory()
        .with_gates([("users.members".to_owned(), GateAccess::View)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    app.get(format!("/app-splash/members/{}/images", member.id))
        .acting_as(&admin)
        .await
        .assert_inertia()
        .has_count("images.data", 1)
        .equals("images.data.0.id", members_image.id);

    Ok(())
}

#[laravel::test]
async fn the_gate_ladder_guards_every_admin_write(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let viewer = admin_with(GateAccess::View).await?;
    let editor = admin_with(GateAccess::Modify).await?;
    let image = create!(Image::factory() { user: &editor }).await?;

    app.post("/app-splash/images")
        .acting_as(&viewer)
        .attach("files[]", Attachment::fake_image("a.png", 20, 20))
        .await
        .assert_forbidden();

    app.put(format!("/app-splash/images/{}", image.id))
        .acting_as(&editor)
        .form([("title", "Hero"), ("visibility", "type"), ("visible_to_type", "user")])
        .await
        .assert_redirect();

    let saved = image.fresh().await?.unwrap();
    assert_eq!(saved.visibility, MediaVisibility::Type);
    assert_eq!(saved.visible_to_type, Some(UserType::User));

    app.delete("/app-splash/images")
        .acting_as(&editor)
        .form([("ids[]", image.id.to_string())])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn a_folder_import_rebuilds_the_tree_and_reuses_it(app: Application) -> laravel::Result<()> {
    storage::fake("public")?;
    let admin = admin_with(GateAccess::Create).await?;

    for _ in 0..2 {
        app.post("/app-splash/images")
            .acting_as(&admin)
            .attach("files[]", Attachment::fake_image("sea.png", 20, 20))
            .attach("files[]", Attachment::fake_image("sand.png", 20, 20))
            .form([
                ("paths[]", "Holiday/Beach/sea.png"),
                ("paths[]", "Holiday/sand.png"),
                ("shared", "1"),
                ("visibility", "public"),
            ])
            .await
            .assert_redirect();
    }

    let folders = ImageFolder::query().order_by(ImageFolder::id).get().await?;
    assert_eq!(folders.len(), 2);
    assert_eq!(
        (folders[0].name.as_str(), folders[0].parent_id, folders[0].user_id),
        ("Holiday", None, None)
    );
    assert_eq!(
        (folders[1].name.as_str(), folders[1].parent_id),
        ("Beach", Some(folders[0].id))
    );
    assert_eq!(
        Image::query()
            .filter(Image::image_folder_id.eq(folders[1].id))
            .count()
            .await?,
        2
    );

    let member = User::factory().create().await?;
    app.post("/app/images")
        .acting_as(&member)
        .attach("files[]", Attachment::fake_image("sea.png", 20, 20))
        .form([("paths[]", "Holiday/sea.png")])
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn deleting_a_folder_keeps_what_was_inside(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/app/image-folders")
        .acting_as(&member)
        .form([("name", "Trips")])
        .await
        .assert_redirect();
    let trips = ImageFolder::first_where(ImageFolder::name.eq("Trips")).await?.unwrap();

    app.post("/app/image-folders")
        .acting_as(&member)
        .form([("name", "trips")])
        .await
        .assert_invalid(&["name"]);

    let nested = create!(ImageFolder::factory() { user_id: member.id, parent_id: trips.id }).await?;
    let image = create!(Image::factory() { user: &member, image_folder_id: trips.id }).await?;

    app.delete(format!("/app/image-folders/{}", trips.id))
        .acting_as(&member)
        .await
        .assert_redirect();

    assert_eq!(image.fresh().await?.unwrap().image_folder_id, None);
    assert_eq!(nested.fresh().await?.unwrap().parent_id, None);
    app.assert_database_has(
        "activity_logs",
        json!({ "action": ActivityAction::ImageFolderDelete, "loggable_id": trips.id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn an_image_only_moves_where_its_owner_can_see_it(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Modify).await?;
    let member = User::factory().create().await?;
    let shared = ImageFolder::factory().create().await?;
    let members_image = create!(Image::factory() { user: &member }).await?;
    let sites_image = create!(Image::factory() { user: &admin }).await?;

    app.post("/app-splash/image-moves")
        .acting_as(&admin)
        .form([
            ("ids[]", members_image.id.to_string()),
            ("ids[]", sites_image.id.to_string()),
            ("folder_id", shared.id.to_string()),
        ])
        .await
        .assert_redirect();

    assert_eq!(members_image.fresh().await?.unwrap().image_folder_id, None);
    assert_eq!(sites_image.fresh().await?.unwrap().image_folder_id, Some(shared.id));

    Ok(())
}

#[laravel::test]
async fn removing_an_account_takes_its_library_with_it(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("public")?;
    let member = User::factory().create().await?;

    app.post("/app/images")
        .acting_as(&member)
        .attach("files[]", Attachment::fake_image("me.png", 40, 40))
        .await
        .assert_redirect();

    let image = only_image_of(&member).await?;
    image_library::sync_usages("post", 1, "cover", &[image.id]).await?;
    let mut config = SiteConfig::load().await?;
    config.accounts.anonymize_after_deletion = false;
    config.save().await?;

    account_deletion::finalize(member).await?;

    app.assert_model_missing(&image).await;
    disk.assert_missing(&image.file_path).await;

    Ok(())
}

#[laravel::test]
async fn blank_choices_from_the_browser_mean_the_root_and_no_audience(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let folder = create!(ImageFolder::factory() { user_id: member.id }).await?;
    let image = create!(Image::factory() { user: &member, image_folder_id: folder.id }).await?;

    app.put(format!("/app/images/{}", image.id))
        .acting_as(&member)
        .form([
            ("title", "Kept"),
            ("alt_text", ""),
            ("image_folder_id", ""),
            ("visibility", "private"),
            ("visible_to_type", ""),
        ])
        .await
        .assert_redirect();

    let saved = image.fresh().await?.unwrap();
    assert_eq!(saved.image_folder_id, None);
    assert_eq!(saved.alt_text, None);

    app.post("/app/image-moves")
        .acting_as(&member)
        .form([("ids[]", image.id.to_string()), ("folder_id", folder.id.to_string())])
        .await
        .assert_redirect();
    app.post("/app/image-moves")
        .acting_as(&member)
        .form([("ids[]", image.id.to_string()), ("folder_id", String::new())])
        .await
        .assert_redirect();

    assert_eq!(image.fresh().await?.unwrap().image_folder_id, None);

    Ok(())
}
