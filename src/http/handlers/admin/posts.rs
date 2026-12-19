use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;
use serde::Serialize;
use serde_json::json;

use crate::actions::blog::{self, PostInput};
use crate::models::{Category, CategoryGroup, Image, Post, PostStatus, Tag, User};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("title", "Post").locked().sortable(),
    Column::new("categories", "Categories"),
    Column::new("user", "Author"),
    Column::new("views", "Reads").sortable(),
    Column::new("status", "Status").sortable(),
    Column::new("published_at", "Published").sortable(),
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    status: Option<PostStatus>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct PostForm {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(required, max_length(500))]
    excerpt: String,
    #[validate(required, max_length(500000))]
    content: String,
    image_id: Option<u64>,
    #[validate(max_length(255))]
    meta_title: Option<String>,
    #[validate(max_length(500))]
    meta_description: Option<String>,
    #[serde(default)]
    is_featured: bool,
    #[serde(default)]
    status: PostStatus,
    published_at: Option<Timestamp>,
    #[serde(default)]
    #[validate(max_items(50))]
    category_ids: Vec<u64>,
    #[serde(default)]
    #[validate(max_items(30), each(max_length(50)))]
    tag_names: Vec<String>,
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("posts", COLUMNS, state, &admin).date_column("published_at");
    let posts = table
        .apply(listing(&admin, &filters).await?, "created_at")
        .with(Post::user)
        .with(Post::categories)
        .paginate(15)
        .await?
        .with_query_string();

    let scoped = blog::scoped(Post::query(), &admin).await?;
    let metrics = json!({
        "published": scoped.clone().filter(Post::live()).count().await?,
        "drafts": scoped.clone().filter(Post::status.eq(PostStatus::Draft)).count().await?,
        "reads": scoped.sum(Post::views).await?.unwrap_or(0),
    });

    Ok(inertia::render(
        "admin/posts/Index",
        props! {
            posts,
            filters,
            metrics,
            ownPostsOnly => blog::author_restricted(&admin).await?,
            statuses => statuses(),
            table => table.props(),
        },
    ))
}

pub async fn export(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    Query(selection): Query<Selection>,
    Query(options): Query<ExportOptions>,
    request: Request,
) -> laravel::Result<Download> {
    let table = Table::new("posts", COLUMNS, state, &admin).date_column("published_at");
    let columns = table.export_columns(&options);
    let posts = selection
        .apply(table.apply(listing(&admin, &filters).await?, "created_at"))
        .with(Post::user)
        .with(Post::categories)
        .get()
        .await?;

    let name = crate::models::SiteConfig::load().await?.general.name;
    let rows = posts
        .iter()
        .map(|post| columns.iter().map(|column| cell(post, column.key, &name)).collect())
        .collect();

    tables::export(&admin, &request, "posts", &columns, rows, options.format).await
}

pub async fn create() -> laravel::Result<Page> {
    editor(None).await
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<PostForm>().await?;
    let input = input(form, None).await?;

    blog::save(&admin, None, input, &request).await?;

    Ok(Redirect::to("/app-splash/posts").with("status", "The post has been saved."))
}

/// An author reaches their own posts and nothing else. A 404 rather than a 403, so a refused
/// account can't map which posts exist.
pub async fn edit(Authenticated(admin): Authenticated<User>, post: Post) -> laravel::Result<Page> {
    laravel::abort_unless(blog::can_work_on(&post, &admin).await?, 404)?;

    editor(Some(post)).await
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    post: Post,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(blog::can_work_on(&post, &admin).await?, 404)?;

    let form = request.validate::<PostForm>().await?;
    let input = input(form, Some(post.id)).await?;

    blog::save(&admin, Some(post), input, &request).await?;

    Ok(Redirect::to("/app-splash/posts").with("status", "The post has been saved."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    post: Post,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(blog::can_work_on(&post, &admin).await?, 404)?;

    blog::delete(&admin, post, &request).await?;

    Ok(Redirect::back().with("status", "The post has been deleted."))
}

async fn editor(post: Option<Post>) -> laravel::Result<Page> {
    let mut cover = None;
    let mut selected = json!({ "category_ids": [], "tag_names": [] });

    if let Some(post) = &post {
        if let Some(image) = post.image().first().await? {
            cover = Some(json!({ "id": image.id, "title": image.title, "url": image.url().await? }));
        }

        let category_ids: Vec<u64> = post.categories().query().pluck(Category::id).await?;
        let tag_names: Vec<String> = post.tags().query().order_by(Tag::name).pluck(Tag::name).await?;
        selected = json!({ "category_ids": category_ids, "tag_names": tag_names });
    }

    let categories = Category::query()
        .filter(Category::category_group.eq(CategoryGroup::Blog) & Category::is_active.eq(true))
        .order_by(Category::flow_order)
        .order_by(Category::name)
        .get()
        .await?;
    let tags: Vec<String> = Tag::query()
        .filter(Tag::is_active.eq(true))
        .order_by(Tag::name)
        .pluck(Tag::name)
        .await?;

    Ok(inertia::render(
        "admin/posts/Edit",
        props! { post, cover, selected, categories, tags, statuses => statuses() },
    ))
}

async fn input(form: PostForm, ignore: Option<u64>) -> laravel::Result<PostInput> {
    let mut taken = Post::query().filter(Post::title.eq(&form.title));
    if let Some(id) = ignore {
        taken = taken.filter(Post::id.ne(id));
    }
    if taken.exists().await? {
        invalid!(title => "Another post already has this title.");
    }

    if form.status == PostStatus::Scheduled && form.published_at.is_none() {
        invalid!(published_at => "Pick the date and time this post should go live.");
    }

    if let Some(id) = form.image_id
        && Image::find(id).await?.is_none()
    {
        invalid!(image_id => "That image is no longer in the library.");
    }

    Ok(PostInput {
        category_ids: blog::blog_categories(&form.category_ids).await?,
        title: form.title,
        excerpt: form.excerpt,
        content: form.content,
        image_id: form.image_id,
        meta_title: form.meta_title,
        meta_description: form.meta_description,
        is_featured: form.is_featured,
        status: form.status,
        published_at: form.published_at,
        tag_names: form.tag_names,
    })
}

async fn listing(admin: &User, filters: &Filters) -> laravel::Result<Builder<Post>> {
    let mut query = blog::scoped(Post::query(), admin).await?;

    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(Post::title.contains(search));
    }

    if let Some(status) = filters.status {
        query = query.filter(Post::status.eq(status));
    }

    Ok(query)
}

fn statuses() -> Vec<serde_json::Value> {
    PostStatus::ALL
        .into_iter()
        .map(|status| json!({ "value": status, "label": status.label() }))
        .collect()
}

fn cell(post: &Post, column: &str, site_name: &str) -> String {
    match column {
        "title" => post.title.clone(),
        "categories" => post
            .categories
            .try_loaded()
            .map(|categories| {
                categories
                    .iter()
                    .map(|category| category.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        "user" => post
            .user
            .try_loaded()
            .and_then(|user| user.as_ref().map(|user| user.name.clone()))
            .unwrap_or_else(|| site_name.to_owned()),
        "views" => post.views.to_string(),
        "status" => post.status.label().to_owned(),
        "published_at" => tables::date(post.published_at),
        _ => String::new(),
    }
}
