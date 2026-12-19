use app::actions::{account_deletion, video_library};
use app::models::{GateAccess, MediaVisibility, Role, SiteConfig, User, UserType, Video, VideoFolder, VideoProvider};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn admin_with(access: GateAccess) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates([("content.video-library".to_owned(), access)].into_iter().collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

#[laravel::test]
async fn a_pasted_link_becomes_a_reference_and_a_second_paste_finds_it(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/app/videos")
        .acting_as(&member)
        .from("/app/videos")
        .form([
            ("url", "https://youtu.be/dQw4w9WgXcQ?si=share"),
            ("visibility", "public"),
        ])
        .follow_redirects()
        .await
        .assert_inertia()
        .component("library/Videos")
        .has_flash("added")
        .first("videos.data", |video| {
            video
                .equals("title", "YouTube video")
                .equals("embed_url", "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ")
                .equals("thumbnail_url", "https://i.ytimg.com/vi/dQw4w9WgXcQ/hqdefault.jpg")
                .equals("visibility", "private")
                .etc()
        });

    app.post("/app/videos")
        .acting_as(&member)
        .form([("url", "https://www.youtube.com/watch?v=dQw4w9WgXcQ")])
        .await
        .assert_redirect();

    let videos = member.videos().get().await?;
    assert_eq!(videos.len(), 1);
    assert_eq!(videos[0].provider, VideoProvider::Youtube);
    app.assert_database_has(
        "activity_logs",
        json!({ "action": "video_add", "loggable_id": videos[0].id }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn links_from_anywhere_else_and_past_the_quota_are_refused(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let mut config = SiteConfig::load().await?;
    config.uploads.user_video_limit = 1;
    config.save().await?;

    app.post("/app/videos")
        .acting_as(&member)
        .form([("url", "https://evil.example/embed/dQw4w9WgXcQ")])
        .await
        .assert_invalid(&["url"]);

    app.post("/app/videos")
        .acting_as(&member)
        .form([("url", "https://vimeo.com/76979871")])
        .await
        .assert_redirect();

    app.post("/app/videos")
        .acting_as(&member)
        .form([("url", "https://vimeo.com/22439234")])
        .await
        .assert_invalid(&["url"]);

    assert_eq!(member.videos().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn editing_never_repoints_the_video(app: Application) -> laravel::Result<()> {
    let admin = admin_with(GateAccess::Modify).await?;
    let video = create!(Video::factory() { user: &admin }).await?;

    app.put(format!("/app-splash/videos/{}", video.id))
        .acting_as(&admin)
        .form([
            ("title", "Launch film"),
            ("description", "  The keynote.  "),
            ("duration", "245"),
            ("video_id", "99999999"),
            ("visibility", "type"),
            ("visible_to_type", "user"),
        ])
        .await
        .assert_redirect();

    let saved = video.fresh().await?.unwrap();
    assert_eq!(saved.title, "Launch film");
    assert_eq!(saved.description.as_deref(), Some("The keynote."));
    assert_eq!(saved.duration, Some(245));
    assert_eq!(saved.video_id, video.video_id);
    assert_eq!(saved.visibility, MediaVisibility::Type);
    assert_eq!(saved.visible_to_type, Some(UserType::User));

    app.put(format!("/app-splash/videos/{}", video.id))
        .acting_as(&admin)
        .form([("title", "Launch film"), ("duration", "50000")])
        .await
        .assert_invalid(&["duration"]);

    Ok(())
}

#[laravel::test]
async fn a_video_in_use_refuses_to_be_removed(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let video = create!(Video::factory() { user: &member }).await?;
    video_library::sync_usages("post", 3, "body", &[video.id]).await?;

    app.delete("/app/videos")
        .acting_as(&member)
        .form([("ids[]", video.id.to_string())])
        .await
        .assert_redirect();
    app.assert_model_exists(&video).await;

    video_library::sync_usages("post", 3, "body", &[]).await?;

    app.delete("/app/videos")
        .acting_as(&member)
        .form([("ids[]", video.id.to_string())])
        .await
        .assert_redirect();
    app.assert_model_missing(&video).await;

    Ok(())
}

#[laravel::test]
async fn libraries_stay_apart_and_the_gate_ladder_holds(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(GateAccess::View).await?;
    let member = User::factory().create().await?;
    let members_video = create!(Video::factory() { user: &member }).await?;
    let sites_video = create!(Video::factory() { user: &viewer }).await?;

    app.get("/app/videos")
        .acting_as(&User::factory().create().await?)
        .await
        .assert_inertia()
        .has_count("videos.data", 0);

    app.get("/app-splash/videos")
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("videos.data", 1)
        .equals("videos.data.0.id", sites_video.id)
        .equals("abilities.create", false);

    app.post("/app-splash/videos")
        .acting_as(&viewer)
        .form([("url", "https://vimeo.com/76979871")])
        .await
        .assert_forbidden();

    app.put(format!("/app/videos/{}", members_video.id))
        .acting_as(&User::factory().create().await?)
        .form([("title", "Mine now")])
        .await
        .assert_not_found();

    let role = Role::factory()
        .with_gates([("users.members".to_owned(), GateAccess::View)].into_iter().collect())
        .create()
        .await?;
    viewer.roles().attach(&role).await?;

    app.get(format!("/app-splash/members/{}/videos", member.id))
        .acting_as(&viewer)
        .await
        .assert_inertia()
        .has_count("videos.data", 1)
        .equals("videos.data.0.id", members_video.id);

    Ok(())
}

#[laravel::test]
async fn folders_hold_videos_and_let_go_of_them(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;

    app.post("/app/video-folders")
        .acting_as(&member)
        .form([("name", "Talks")])
        .await
        .assert_redirect();
    let talks = VideoFolder::first_where(VideoFolder::name.eq("Talks")).await?.unwrap();
    let video = create!(Video::factory() { user: &member }).await?;

    app.post("/app/video-moves")
        .acting_as(&member)
        .form([("ids[]", video.id.to_string()), ("folder_id", talks.id.to_string())])
        .await
        .assert_redirect();
    assert_eq!(video.fresh().await?.unwrap().video_folder_id, Some(talks.id));

    app.delete(format!("/app/video-folders/{}", talks.id))
        .acting_as(&member)
        .await
        .assert_redirect();
    assert_eq!(video.fresh().await?.unwrap().video_folder_id, None);

    Ok(())
}

#[laravel::test]
async fn removing_an_account_takes_its_videos_with_it(app: Application) -> laravel::Result<()> {
    let member = User::factory().create().await?;
    let video = create!(Video::factory() { user: &member }).await?;
    video_library::sync_usages("post", 1, "body", &[video.id]).await?;

    account_deletion::finalize(member).await?;

    app.assert_model_missing(&video).await;

    Ok(())
}
