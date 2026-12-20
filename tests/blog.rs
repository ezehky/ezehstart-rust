use app::actions::blog;
use app::models::{
    ActivityAction, ActivityLog, Category, GateAccess, Image, ImageUsage, Post, PostStatus, Role, Tag, User, Video,
    VideoProvider, VideoUsage,
};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::json;

async fn admin_with(gates: &[(&str, GateAccess)]) -> laravel::Result<User> {
    let admin = User::factory().admin().create().await?;
    let role = Role::factory()
        .with_gates(gates.iter().map(|(key, access)| ((*key).to_owned(), *access)).collect())
        .create()
        .await?;
    admin.roles().attach(&role).await?;

    Ok(admin)
}

async fn author() -> laravel::Result<User> {
    let author = User::factory().admin().create().await?;
    let role = create!(Role {
        name: "Author",
        slug: blog::AUTHOR_ROLE,
        gates: [("content.blogs".to_owned(), GateAccess::Create)]
            .into_iter()
            .collect::<app::models::GateMap>(),
    })
    .await?;
    author.roles().attach(&role).await?;

    Ok(author)
}

#[laravel::test]
async fn a_post_is_saved_clean_with_its_taxonomy_and_the_media_it_uses(app: Application) -> laravel::Result<()> {
    let editor = admin_with(&[("content.blogs", GateAccess::Create)]).await?;
    let news = Category::factory().create().await?;
    let cover = Image::factory().create().await?;
    let inline = Image::factory().create().await?;
    let video = create!(Video {
        user_id: editor.id,
        title: "Launch",
        provider: VideoProvider::Youtube,
        video_id: "dQw4w9WgXcQ",
    })
    .await?;
    create!(Tag {
        name: "Rust",
        slug: "rust"
    })
    .await?;

    app.post("/app-splash/posts")
        .acting_as(&editor)
        .json(json!({
            "title": "Hello world",
            "excerpt": "The first post.",
            "content": format!(
                r#"<p onclick="x()">Hi<script>alert(1)</script></p><img src="/a.webp" data-image-id="{}"><iframe src="https://youtu.be/dQw4w9WgXcQ"></iframe>"#,
                inline.id
            ),
            "image_id": cover.id,
            "status": "published",
            "category_ids": [news.id],
            "tag_names": ["rust", "Releases", "releases "],
        }))
        .await
        .assert_redirect_to("/app-splash/posts");

    let post = Post::first_where(Post::slug.eq("hello-world"))
        .await?
        .expect("the post was saved");

    assert_eq!(post.user_id, Some(editor.id));
    assert_eq!(post.status, PostStatus::Published);
    assert!(post.published_at.is_some());
    assert!(!post.content.contains("script") && !post.content.contains("onclick"));
    assert_eq!(post.categories().query().pluck(Category::id).await?, vec![news.id]);

    let mut tags: Vec<String> = post.tags().query().pluck(Tag::slug).await?;
    tags.sort();
    assert_eq!(tags, vec!["releases", "rust"]);
    assert_eq!(Tag::query().count().await?, 2);

    let usages: Vec<(u64, String)> = ImageUsage::query()
        .filter(ImageUsage::usable_id.eq(post.id))
        .get()
        .await?
        .into_iter()
        .map(|usage| (usage.image_id, usage.field))
        .collect();
    assert!(usages.contains(&(cover.id, "cover".to_owned())));
    assert!(usages.contains(&(inline.id, "body".to_owned())));
    assert!(
        VideoUsage::first_where(VideoUsage::video_id.eq(video.id))
            .await?
            .is_some()
    );
    assert!(
        ActivityLog::first_where(ActivityLog::action.eq(ActivityAction::PostCreate))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn titles_are_unique_and_a_schedule_needs_a_date(app: Application) -> laravel::Result<()> {
    let editor = admin_with(&[("content.blogs", GateAccess::Create)]).await?;
    let taken = Post::factory().create().await?;

    app.post("/app-splash/posts")
        .acting_as(&editor)
        .json(json!({ "title": taken.title, "excerpt": "x", "content": "<p>x</p>" }))
        .await
        .assert_invalid(&["title"]);

    app.post("/app-splash/posts")
        .acting_as(&editor)
        .json(json!({ "title": "Later", "excerpt": "x", "content": "<p>x</p>", "status": "scheduled" }))
        .await
        .assert_invalid(&["published_at"]);

    Ok(())
}

#[laravel::test]
async fn scheduling_waits_for_its_date_and_a_past_date_publishes_at_once(app: Application) -> laravel::Result<()> {
    let editor = admin_with(&[("content.blogs", GateAccess::Create)]).await?;

    app.post("/app-splash/posts")
        .acting_as(&editor)
        .json(json!({
            "title": "Back-dated",
            "excerpt": "x",
            "content": "<p>x</p>",
            "status": "scheduled",
            "published_at": "2020-01-01T09:00:00Z",
        }))
        .await
        .assert_redirect();

    let back_dated = Post::first_where(Post::title.eq("Back-dated")).await?.unwrap();
    assert_eq!(back_dated.status, PostStatus::Published);

    let due = Post::factory()
        .state(|post, _| {
            post.status(PostStatus::Scheduled)
                .published_at(laravel::now() - 5.minutes())
        })
        .create()
        .await?;
    let later = Post::factory()
        .state(|post, _| {
            post.status(PostStatus::Scheduled)
                .published_at(laravel::now() + 1.days())
        })
        .create()
        .await?;

    let published = blog::publish_due(&[], false).await?;

    assert_eq!(published.iter().map(|post| post.id).collect::<Vec<_>>(), vec![due.id]);
    assert_eq!(Post::find_or_fail(due.id).await?.status, PostStatus::Published);
    assert_eq!(Post::find_or_fail(later.id).await?.status, PostStatus::Scheduled);
    assert!(blog::publish_due(&[], false).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn readers_only_ever_reach_live_posts(app: Application) -> laravel::Result<()> {
    let live = Post::factory().live().create().await?;
    let draft = Post::factory().create().await?;
    let tomorrow = Post::factory()
        .state(|post, _| {
            post.status(PostStatus::Published)
                .published_at(laravel::now() + 1.days())
        })
        .create()
        .await?;

    app.get("/blog")
        .await
        .assert_inertia()
        .component("site/blog/Index")
        .has_count("posts.data", 1)
        .equals("posts.data.0.slug", live.slug.as_str());

    app.get(format!("/blog/{}", live.slug))
        .await
        .assert_inertia()
        .component("site/blog/Show")
        .equals("post.title", live.title.as_str());
    assert_eq!(Post::find_or_fail(live.id).await?.views, 1);

    app.get(format!("/blog/{}", draft.slug)).await.assert_not_found();
    app.get(format!("/blog/{}", tomorrow.slug)).await.assert_not_found();

    let feed = app.get("/blog/feed").await;
    feed.assert_ok().assert_see(&live.title);
    assert!(!feed.text().contains(&draft.title));

    let sitemap = app.get("/sitemap.xml").await;
    sitemap.assert_see(&format!("/blog/{}", live.slug));
    assert!(!sitemap.text().contains(&draft.slug));

    Ok(())
}

#[laravel::test]
async fn an_author_is_held_to_their_own_posts(app: Application) -> laravel::Result<()> {
    let author = author().await?;
    let mine = Post::factory().create().await?;
    Post::query()
        .filter(Post::id.eq(mine.id))
        .update()
        .user_id(Some(author.id))
        .await?;
    let theirs = Post::factory().create().await?;

    app.get("/app-splash/posts")
        .acting_as(&author)
        .await
        .assert_inertia()
        .has_count("posts.data", 1)
        .equals("posts.data.0.id", mine.id)
        .equals("ownPostsOnly", true);

    app.get(format!("/app-splash/posts/{}/edit", theirs.id))
        .acting_as(&author)
        .await
        .assert_not_found();
    app.get(format!("/app-splash/posts/{}/edit", mine.id))
        .acting_as(&author)
        .await
        .assert_ok();

    let editor = admin_with(&[("content.blogs", GateAccess::Full)]).await?;
    app.get("/app-splash/posts")
        .acting_as(&editor)
        .await
        .assert_inertia()
        .equals("ownPostsOnly", false);

    Ok(())
}

#[laravel::test]
async fn deleting_a_post_releases_its_cover(app: Application) -> laravel::Result<()> {
    let editor = admin_with(&[("content.blogs", GateAccess::Full)]).await?;
    let cover = Image::factory().create().await?;

    app.post("/app-splash/posts")
        .acting_as(&editor)
        .json(json!({ "title": "Covered", "excerpt": "x", "content": "<p>x</p>", "image_id": cover.id }))
        .await
        .assert_redirect();
    let post = Post::first_where(Post::title.eq("Covered")).await?.unwrap();

    app.delete(format!("/app-splash/posts/{}", post.id))
        .acting_as(&editor)
        .await
        .assert_redirect();

    assert!(Post::find(post.id).await?.is_none());
    assert_eq!(ImageUsage::query().count().await?, 0);
    assert!(Image::find(cover.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_category_with_posts_refuses_to_go_and_a_tag_just_comes_off(app: Application) -> laravel::Result<()> {
    let admin = admin_with(&[
        ("content.categories", GateAccess::Full),
        ("content.tags", GateAccess::Full),
    ])
    .await?;
    let news = Category::factory().create().await?;
    let tag = Tag::factory().create().await?;
    let post = Post::factory().create().await?;
    post.categories().attach(&news).await?;
    post.tags().attach(&tag).await?;

    app.delete(format!("/app-splash/categories/{}", news.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(Category::find(news.id).await?.is_some());

    app.delete(format!("/app-splash/tags/{}", tag.id))
        .acting_as(&admin)
        .await
        .assert_redirect();
    assert!(Tag::find(tag.id).await?.is_none());
    assert!(Post::find(post.id).await?.is_some());

    app.post("/app-splash/category-batches")
        .acting_as(&admin)
        .form([("names", format!("Guides, {}\nReleases", news.name).as_str())])
        .await
        .assert_redirect();
    assert_eq!(Category::query().count().await?, 3);

    Ok(())
}

#[laravel::test]
async fn the_blog_gates_guard_each_screen(app: Application) -> laravel::Result<()> {
    let viewer = admin_with(&[("content.blogs", GateAccess::View)]).await?;

    app.get("/app-splash/posts").acting_as(&viewer).await.assert_ok();
    app.get("/app-splash/posts/create")
        .acting_as(&viewer)
        .await
        .assert_forbidden();
    app.get("/app-splash/categories")
        .acting_as(&viewer)
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test]
async fn editors_preview_a_post_readers_cannot_reach_yet(app: Application) -> laravel::Result<()> {
    let author = author().await?;
    let draft = Post::factory().create().await?;
    assert!(!draft.is_live());

    app.get(draft.path()).await.assert_not_found();

    let editor = admin_with(&[("content.blogs", GateAccess::View)]).await?;
    app.get(format!("/app-splash/posts/{}/preview", draft.id))
        .acting_as(&editor)
        .await
        .assert_ok()
        .assert_inertia()
        .component("site/blog/Show")
        .equals("preview", true)
        .equals("post.title", draft.title.as_str());
    app.get(format!("/app-splash/posts/{}/preview", draft.id))
        .acting_as(&author)
        .await
        .assert_not_found();

    assert_eq!(
        Post::find(draft.id).await?.unwrap().views,
        draft.views,
        "a preview is not a read"
    );

    Ok(())
}
