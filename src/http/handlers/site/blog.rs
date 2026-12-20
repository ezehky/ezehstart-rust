use laravel::head::schema::{BlogPosting, Person};
use laravel::head::{self, Feed, Head, OgImage, OgType};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::blog;
use crate::models::{Category, CategoryGroup, Post, SiteConfig, Tag};

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    #[validate(max_length(255))]
    category: Option<String>,
    #[validate(max_length(255))]
    tag: Option<String>,
}

/// The list. Category, tag and search ride in the query string, so a filtered list is a link
/// somebody can share, and the pager keeps them.
pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;
    let categories = Category::query()
        .filter(Category::category_group.eq(CategoryGroup::Blog) & Category::is_active.eq(true))
        .order_by(Category::flow_order)
        .order_by(Category::name)
        .get()
        .await?;

    let category = match filters.category.as_deref() {
        Some(slug) => categories.iter().find(|category| category.slug == slug).cloned(),
        None => None,
    };
    let tag = match filters.tag.as_deref() {
        Some(slug) => Tag::first_where(Tag::slug.eq(slug) & Tag::is_active.eq(true)).await?,
        None => None,
    };

    let mut query = blog::published();

    if let Some(category) = &category {
        query = query.filter(Post::categories.exists_where(Category::id.eq(category.id)));
    }
    if let Some(tag) = &tag {
        query = query.filter(Post::tags.exists_where(Tag::id.eq(tag.id)));
    }
    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(Post::title.contains(search) | Post::excerpt.contains(search));
    }

    let page = query
        .with(Post::user)
        .with(Post::image)
        .with(Post::categories)
        .paginate(9)
        .await?
        .with_query_string();

    head::merge(
        Head::new()
            .title("Blog")
            .description(format!("The latest posts from {}.", config.general.name))
            .paginated(&page)
            .feed(Feed::rss("/blog/feed").title("Blog")),
    );

    let mut cards = Vec::with_capacity(page.items().len());
    for post in page.items() {
        cards.push(card(post, &config.general.name).await?);
    }
    let mut cards = cards.into_iter();
    let posts = page.map(|_| cards.next().unwrap_or_default());

    Ok(inertia::render(
        "site/blog/Index",
        props! { posts, filters, categories, activeCategory => category, activeTag => tag },
    ))
}

/// Bound by slug, so a draft or a scheduled post would be reachable by guessing its address
/// unless this refuses anything not live.
pub async fn show(post: Post) -> laravel::Result<Page> {
    laravel::abort_unless(post.is_live(), 404)?;
    blog::record_view(&post).await?;

    page(post, false).await
}

/// The post as readers see it. A preview is the editor's view of a post not yet live: it
/// counts no read and says so on the page.
pub async fn page(mut post: Post, preview: bool) -> laravel::Result<Page> {
    post.load(Post::user).await?;
    post.load(Post::image).await?;
    post.load(Post::categories).await?;
    post.load(Post::tags).await?;

    let config = SiteConfig::load().await?;
    let author = author_name(&post, &config.general.name);
    let cover = match post.image.try_loaded().and_then(Option::as_ref) {
        Some(image) => Some((
            image.url().await?,
            image.alt_text.clone().unwrap_or_else(|| image.title.clone()),
        )),
        None => None,
    };
    let url = laravel::url::to(&post.path());

    let mut schema = BlogPosting::new()
        .headline(&post.title)
        .description(post.meta_description_or_default())
        .url(&url)
        .author(Person::new().name(&author));
    if let Some(published_at) = post.published_at {
        schema = schema.date_published(published_at);
    }

    let mut page_head = Head::new()
        .title(post.meta_title_or_default())
        .description(post.meta_description_or_default())
        .og_type(OgType::Article)
        .schema(schema);
    if let Some((src, alt)) = &cover {
        page_head = page_head.og_image(OgImage::new(src).alt(alt));
    }
    head::merge(page_head);

    let mut related = Vec::new();
    for other in blog::related_to(&post, 3).await? {
        related.push(card(&other, &config.general.name).await?);
    }

    Ok(inertia::render(
        "site/blog/Show",
        props! {
            post => json!({
                "title": post.title,
                "excerpt": post.excerpt,
                "content": post.content,
                "author": author,
                "published_at": post.published_at,
                "read_minutes": post.read_minutes.max(1),
                "cover": cover.map(|(src, alt)| json!({ "src": src, "alt": alt })),
                "categories": post.categories.try_loaded().map(<[Category]>::to_vec).unwrap_or_default(),
                "tags": post.tags.try_loaded().map(<[Tag]>::to_vec).unwrap_or_default(),
            }),
            related,
            preview,
        },
    ))
}

/// The latest twenty live posts: the excerpt and a link, never the body, so a reader comes to
/// the page for the rest.
pub async fn feed() -> laravel::Result<Response> {
    let config = SiteConfig::load().await?;
    let posts = blog::published().limit(20).get().await?;
    let updated = posts
        .iter()
        .map(|post| post.updated_at)
        .max()
        .unwrap_or_else(|| laravel::now().timestamp());

    let items: String = posts
        .iter()
        .map(|post| {
            let link = laravel::url::to(&post.path());
            format!(
                "    <item>\n      <title>{}</title>\n      <link>{}</link>\n      <guid isPermaLink=\"true\">{}</guid>\n      <description>{}</description>\n      <pubDate>{}</pubDate>\n    </item>\n",
                escape(&post.title),
                escape(&link),
                escape(&link),
                escape(&post.excerpt),
                rfc2822(post.published_at.unwrap_or(post.created_at)),
            )
        })
        .collect();

    let name = escape(&config.general.name);
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<rss version=\"2.0\">\n  <channel>\n    <title>{name} Blog</title>\n    <link>{}</link>\n    <description>The latest posts from {name}.</description>\n    <lastBuildDate>{}</lastBuildDate>\n{items}  </channel>\n</rss>\n",
        escape(&laravel::url::to("/blog")),
        rfc2822(updated),
    );

    Ok(body
        .with_header("content-type", "application/rss+xml; charset=utf-8")
        .into_response())
}

/// A card for a listing. The byline falls back to the site's name, since an author's account
/// can be deleted and the archive shouldn't read "by ".
pub async fn card(post: &Post, site_name: &str) -> laravel::Result<Value> {
    let cover = match post.image().first().await? {
        Some(image) => Some(image.url().await?),
        None => None,
    };
    let categories: Vec<Category> = match post.categories.try_loaded() {
        Some(categories) => categories.to_vec(),
        None => post.categories().get().await?,
    };

    Ok(json!({
        "id": post.id,
        "title": post.title,
        "slug": post.slug,
        "excerpt": post.excerpt,
        "cover": cover,
        "author": author_name(post, site_name),
        "published_at": post.published_at,
        "read_minutes": post.read_minutes.max(1),
        "is_featured": post.is_featured,
        "categories": categories,
    }))
}

fn author_name(post: &Post, site_name: &str) -> String {
    post.user
        .try_loaded()
        .and_then(|user| user.as_ref().map(|user| user.name.clone()))
        .unwrap_or_else(|| site_name.to_owned())
}

fn rfc2822(at: laravel::time::Timestamp) -> String {
    at.strftime("%a, %d %b %Y %H:%M:%S +0000").to_string()
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
