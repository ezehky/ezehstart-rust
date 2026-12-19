use app::models::{ActivityAction, ActivityLog, Announcement, GateAccess, Image, ImageUsage, Role, SiteConfig, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("content.announcements".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn an_announcement_needs_something_to_show(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Create).await?;

    app.post("/app-splash/announcements")
        .acting_as(&admin)
        .json(json!({ "media": "image" }))
        .await
        .assert_invalid(&["image_id"]);

    app.post("/app-splash/announcements")
        .acting_as(&admin)
        .json(json!({ "media": "icon", "icon": "gift" }))
        .await
        .assert_invalid(&["title"]);

    app.post("/app-splash/announcements")
        .acting_as(&admin)
        .json(json!({ "media": "icon", "icon": "not-an-icon", "title": "Sale" }))
        .await
        .assert_invalid(&["icon"]);

    app.post("/app-splash/announcements")
        .acting_as(&admin)
        .json(json!({ "title": "Sale", "starts_on": "2027-01-10", "ends_on": "2027-01-09" }))
        .await
        .assert_invalid(&["ends_on"]);

    assert_eq!(Announcement::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn saving_records_the_picture_and_deleting_releases_it(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Full).await?;
    let image = Image::factory().create().await?;

    app.post("/app-splash/announcements")
        .acting_as(&admin)
        .json(json!({
            "media": "image",
            "image_id": image.id,
            "title": "Spring sale",
            "link_url": "https://example.com/sale",
            "link_label": "Shop now",
            "show_newsletter": false,
            "starts_on": "2027-01-10",
            "ends_on": "2027-01-10",
            "is_active": true,
        }))
        .await
        .assert_redirect();

    let announcement = Announcement::query().first().await?.expect("an announcement");
    assert_eq!(announcement.image_id, Some(image.id));
    // The whole of the last day counts: the window closes at the midnight after it.
    assert_eq!(
        announcement.ends_at.unwrap().as_second() - announcement.starts_at.unwrap().as_second(),
        86_400
    );
    assert!(
        ImageUsage::first_where(ImageUsage::image_id.eq(image.id) & ImageUsage::usable_id.eq(announcement.id))
            .await?
            .is_some()
    );
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::AnnouncementCreate))
            .await?
            .is_some()
    );

    // Switching to an icon drops the picture and its usage.
    app.put(format!("/app-splash/announcements/{}", announcement.id))
        .acting_as(&admin)
        .json(
            json!({ "media": "icon", "icon": "gift", "image_id": image.id, "title": "Spring sale", "is_active": true }),
        )
        .await
        .assert_redirect();

    let announcement = announcement.fresh().await?.unwrap();
    assert_eq!(announcement.image_id, None);
    assert_eq!(announcement.icon.as_deref(), Some("gift"));
    assert!(
        ImageUsage::first_where(ImageUsage::image_id.eq(image.id))
            .await?
            .is_none()
    );

    app.delete(format!("/app-splash/announcements/{}", announcement.id))
        .acting_as(&admin)
        .await
        .assert_redirect();

    assert_eq!(Announcement::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn deleting_needs_full_access(app: Application) -> laravel::Result<()> {
    let editor = admin_with(GateAccess::Modify).await?;
    let announcement = Announcement::factory().create().await?;

    app.delete(format!("/app-splash/announcements/{}", announcement.id))
        .acting_as(&editor)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn the_popup_shows_the_newest_live_announcement(app: Application) -> laravel::Result<()> {
    let now = laravel::now();
    create!(Announcement {
        title: Some("Ended".to_owned()),
        ends_at: Some((now.clone() - 1.days()).timestamp()),
        is_active: true,
    })
    .await?;
    create!(Announcement {
        title: Some("Tomorrow".to_owned()),
        starts_at: Some((now.clone() + 1.days()).timestamp()),
        is_active: true,
    })
    .await?;
    create!(Announcement {
        title: Some("Off".to_owned()),
        is_active: false,
    })
    .await?;
    create!(Announcement {
        title: Some("Older".to_owned()),
        starts_at: Some((now.clone() - 3.days()).timestamp()),
        is_active: true,
    })
    .await?;
    create!(Announcement {
        title: Some("Running".to_owned()),
        starts_at: Some((now - 1.days()).timestamp()),
        show_newsletter: true,
        is_active: true,
    })
    .await?;

    app.get("/")
        .await
        .assert_inertia()
        .equals("popup.title", "Running")
        .equals("popup.newsletter", true);

    // A form that refuses every address is worse than none.
    let mut config = SiteConfig::load().await?;
    config.newsletter.enabled = false;
    config.save().await?;

    app.get("/").await.assert_inertia().equals("popup.newsletter", false);

    Ok(())
}

#[laravel::test]
async fn without_an_announcement_the_popup_is_the_sign_up_while_its_switch_is_on(
    app: Application,
) -> laravel::Result<()> {
    app.get("/")
        .await
        .assert_inertia()
        .equals("popup.key", "newsletter")
        .equals("footerNewsletter", true);

    let mut config = SiteConfig::load().await?;
    config.newsletter.popup = false;
    config.save().await?;

    app.get("/").await.assert_inertia().equals("popup", json!(null));

    // A workspace never asks.
    let member = User::factory().create().await?;
    Announcement::factory().create().await?;
    app.get("/app")
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("popup", json!(null))
        .equals("footerNewsletter", false);

    Ok(())
}
