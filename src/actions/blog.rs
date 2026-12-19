//! Posts: saving, publishing, authorship and the public reads.

use laravel::db::{self, Builder};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::actions::{image_library, media_folders, rich_text, video_library};
use crate::models::{
    ActivityAction, ActivityLog, Category, CategoryGroup, GateAccess, Post, PostStatus, Role, Tag, User, Video,
};

pub const GATE: &str = "content.blogs";

/// Held by slug, so the role can be renamed without breaking authorship.
pub const AUTHOR_ROLE: &str = "author";

const WORDS_PER_MINUTE: usize = 200;

/// An author is held to the posts they wrote, unless something else on the account grants full
/// access to the blog: an editor-in-chief holds the author role and full access.
pub async fn author_restricted(user: &User) -> laravel::Result<bool> {
    let is_author = user
        .roles()
        .query()
        .filter(Role::slug.eq(AUTHOR_ROLE) & Role::is_active.eq(true))
        .exists()
        .await?;

    Ok(is_author && !user.can_access(GATE, GateAccess::Full).await?)
}

/// The rows this account may work on. The listing, its counts and its export all go through
/// it, so an author never sees a row they'd be refused on opening.
pub async fn scoped(query: Builder<Post>, user: &User) -> laravel::Result<Builder<Post>> {
    Ok(if author_restricted(user).await? {
        query.filter(Post::user_id.eq(user.id))
    } else {
        query
    })
}

/// A post with no author left is nobody's to claim, so a restricted author is refused it.
pub async fn can_work_on(post: &Post, user: &User) -> laravel::Result<bool> {
    Ok(!author_restricted(user).await? || post.user_id == Some(user.id))
}

pub struct PostInput {
    pub title: String,
    pub excerpt: String,
    pub content: String,
    pub image_id: Option<u64>,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    pub is_featured: bool,
    pub status: PostStatus,
    pub published_at: Option<Timestamp>,
    pub category_ids: Vec<u64>,
    pub tag_names: Vec<String>,
}

/// Write a post, new or existing, with its taxonomy and the media it uses.
pub async fn save(author: &User, existing: Option<Post>, input: PostInput, request: &Request) -> laravel::Result<Post> {
    let content = rich_text::sanitize(&input.content);
    let read_minutes = read_minutes(&content);
    let was_published = existing
        .as_ref()
        .is_some_and(|post| post.status == PostStatus::Published);
    let original = existing.as_ref().map(snapshot);
    // An explicit date wins over the automatic stamp; that is what allows scheduling and back-dating...
    let published_at = input
        .published_at
        .or(existing.as_ref().and_then(|post| post.published_at));
    let (status, published_at) = resolve_status(input.status, published_at);

    let post = db::transaction(async |_| {
        let post = match existing {
            Some(mut post) => {
                let slug = if post.title == input.title {
                    post.slug.clone()
                } else {
                    unique_slug(&input.title, Some(post.id)).await?
                };

                update!(post {
                    title: &input.title,
                    slug,
                    excerpt: &input.excerpt,
                    content: &content,
                    read_minutes,
                    image_id: input.image_id,
                    meta_title: blank_to_none(input.meta_title.clone()),
                    meta_description: blank_to_none(input.meta_description.clone()),
                    is_featured: input.is_featured,
                    status,
                    published_at,
                })
                .await?;

                post
            }
            None => {
                create!(Post {
                    user_id: Some(author.id),
                    slug: unique_slug(&input.title, None).await?,
                    title: &input.title,
                    excerpt: &input.excerpt,
                    content: &content,
                    read_minutes,
                    image_id: input.image_id,
                    meta_title: blank_to_none(input.meta_title.clone()),
                    meta_description: blank_to_none(input.meta_description.clone()),
                    is_featured: input.is_featured,
                    status,
                    published_at,
                })
                .await?
            }
        };

        post.categories().sync(&input.category_ids).await?;
        post.tags().sync(resolve_tags(&input.tag_names).await?).await?;
        sync_media(&post).await?;

        Ok(post)
    })
    .await?;

    let (action, verb) = match (&original, status) {
        (None, _) => (ActivityAction::PostCreate, "Created"),
        (Some(_), PostStatus::Published) if !was_published => (ActivityAction::PostPublish, "Published"),
        _ => (ActivityAction::PostUpdate, "Updated"),
    };

    let mut entry = ActivityLog::entry(action, format!("{verb} the post “{}”.", post.title))
        .by(author)
        .from(request);

    if let Some(original) = original {
        entry = entry.changes(original, snapshot(&post));
    }

    entry.save().await?;

    Ok(post)
}

/// A scheduled post whose date has already passed has nothing to wait for, so it is published
/// rather than left for the next sweep. Going live stamps the date once; fixing a typo three
/// months later doesn't push the post back to the top of the feed.
pub fn resolve_status(status: PostStatus, published_at: Option<Timestamp>) -> (PostStatus, Option<Timestamp>) {
    let now = laravel::now().timestamp();

    match (status, published_at) {
        (PostStatus::Published, None) => (PostStatus::Published, Some(now)),
        (PostStatus::Scheduled, Some(at)) if at <= now => (PostStatus::Published, Some(at)),
        (status, at) => (status, at),
    }
}

/// Release what the post holds, then remove it. The usage rows go first, or the cover's
/// restrict rule would refuse the delete.
pub async fn delete(actor: &User, post: Post, request: &Request) -> laravel::Result<()> {
    let title = post.title.clone();

    db::transaction(async |_| {
        for field in ["cover", "body"] {
            image_library::sync_usages(Post::USAGE_TYPE, post.id, field, &[]).await?;
        }
        video_library::sync_usages(Post::USAGE_TYPE, post.id, "body", &[]).await?;
        post.categories().sync(Vec::<u64>::new()).await?;
        post.tags().sync(Vec::<u64>::new()).await?;
        post.delete().await?;

        Ok(())
    })
    .await?;

    ActivityLog::entry(ActivityAction::PostDelete, format!("Deleted the post “{title}”."))
        .by(actor)
        .from(request)
        .save()
        .await?;

    Ok(())
}

/// Publish every scheduled post whose moment has come. Each is claimed with a conditional
/// update, so two overlapping sweeps can't both publish the same post.
pub async fn publish_due(ids: &[u64], dry_run: bool) -> laravel::Result<Vec<Post>> {
    let mut query = Post::query().filter(Post::status.eq(PostStatus::Scheduled));

    query = if ids.is_empty() {
        query.filter(Post::due_for_publishing())
    } else {
        query.filter(Post::id.is_in(ids.to_vec()))
    };

    let due = query.order_by(Post::published_at).get().await?;

    if dry_run {
        return Ok(due);
    }

    let mut published = Vec::new();

    for post in due {
        let claimed = Post::query()
            .filter(Post::id.eq(post.id) & Post::status.eq(PostStatus::Scheduled))
            .update()
            .status(PostStatus::Published)
            .published_at(post.published_at.unwrap_or_else(|| laravel::now().timestamp()))
            .await?;

        if claimed > 0 {
            published.push(post);
        }
    }

    Ok(published)
}

/// The public feed. Everything the site shows a reader starts here.
pub fn published() -> Builder<Post> {
    Post::query()
        .filter(Post::live())
        .order_by(Post::published_at.desc())
        .order_by(Post::id.desc())
}

/// Posts to read next: the same categories first, topped up with the newest.
pub async fn related_to(post: &Post, limit: u64) -> laravel::Result<Vec<Post>> {
    let category_ids: Vec<u64> = post.categories().query().pluck(Category::id).await?;
    let mut related = Vec::new();

    if !category_ids.is_empty() {
        related = published()
            .filter(Post::id.ne(post.id))
            .filter(Post::categories.exists_where(Category::id.is_in(category_ids)))
            .limit(limit)
            .get()
            .await?;
    }

    let held = related.len() as u64;

    if held < limit {
        let mut skip: Vec<u64> = related.iter().map(|other| other.id).collect();
        skip.push(post.id);

        related.extend(
            published()
                .filter(!Post::id.is_in(skip))
                .limit(limit - held)
                .get()
                .await?,
        );
    }

    Ok(related)
}

/// A read, counted without touching updated_at: a reader opening a page isn't an edit.
pub async fn record_view(post: &Post) -> laravel::Result<()> {
    db::table("posts")
        .filter(db::col("id").eq(post.id))
        .update(db::values! { views: db::col("views") + 1 })
        .await?;

    Ok(())
}

/// Estimated on save at 200 words a minute, so a listing never strips tags off every card.
pub fn read_minutes(html: &str) -> u32 {
    let words = rich_text::text(html).split_whitespace().count();

    words.div_ceil(WORDS_PER_MINUTE).max(1) as u32
}

/// Tags arrive by name, since a chip just typed has no row yet. Matched on the slug, so
/// "Rust" and "rust" are one tag.
async fn resolve_tags(names: &[String]) -> laravel::Result<Vec<u64>> {
    let mut ids = Vec::new();

    for name in names.iter().map(|name| name.trim()).filter(|name| !name.is_empty()) {
        let slug = media_folders::slug(name);

        if slug.is_empty() {
            continue;
        }

        let tag = Tag::first_or_create(Tag::slug.eq(&slug), create!(Tag { name, slug: &slug })).await?;

        if !ids.contains(&tag.id) {
            ids.push(tag.id);
        }
    }

    Ok(ids)
}

/// The cover from its column, and what the body embeds read back out of the saved HTML: the
/// editor drops media in freely, so the finished content is what knows what the post uses.
async fn sync_media(post: &Post) -> laravel::Result<()> {
    image_library::sync_usages(
        Post::USAGE_TYPE,
        post.id,
        "cover",
        &post.image_id.into_iter().collect::<Vec<_>>(),
    )
    .await?;

    let images = rich_text::image_ids(&post.content);
    let known: Vec<u64> = if images.is_empty() {
        Vec::new()
    } else {
        crate::models::Image::query()
            .filter(crate::models::Image::id.is_in(images))
            .pluck(crate::models::Image::id)
            .await?
    };
    image_library::sync_usages(Post::USAGE_TYPE, post.id, "body", &known).await?;

    let mut videos = Vec::new();
    for (provider, id) in rich_text::video_refs(&post.content) {
        videos.extend(
            Video::query()
                .filter(Video::provider.eq(provider) & Video::video_id.eq(id))
                .pluck(Video::id)
                .await?,
        );
    }
    video_library::sync_usages(Post::USAGE_TYPE, post.id, "body", &videos).await
}

/// Titles are unique, but two titles can still slug alike ("Hello!" and "Hello?").
async fn unique_slug(title: &str, ignore: Option<u64>) -> laravel::Result<String> {
    let base = match media_folders::slug(title) {
        slug if slug.is_empty() => "post".to_owned(),
        slug => slug,
    };

    for attempt in 1.. {
        let slug = if attempt == 1 {
            base.clone()
        } else {
            format!("{base}-{attempt}")
        };
        let mut taken = Post::query().filter(Post::slug.eq(&slug));

        if let Some(id) = ignore {
            taken = taken.filter(Post::id.ne(id));
        }

        if !taken.exists().await? {
            return Ok(slug);
        }
    }

    unreachable!("an unbounded range always yields a free slug")
}

/// Only the blog group's active categories may be attached from the blog.
pub async fn blog_categories(ids: &[u64]) -> laravel::Result<Vec<u64>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    Category::query()
        .filter(Category::id.is_in(ids.to_vec()) & Category::category_group.eq(CategoryGroup::Blog))
        .pluck(Category::id)
        .await
}

fn blank_to_none(value: Option<String>) -> Option<String> {
    value.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty())
}

fn snapshot(post: &Post) -> serde_json::Value {
    serde_json::json!({
        "title": post.title,
        "excerpt": post.excerpt,
        "status": post.status,
        "published_at": post.published_at,
        "is_featured": post.is_featured,
        "image_id": post.image_id,
        "meta_title": post.meta_title,
        "meta_description": post.meta_description,
    })
}
