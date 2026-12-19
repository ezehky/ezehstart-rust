use laravel::db::Condition;
use laravel::model::{
    BelongsTo, Faker, IntoCreate, MorphKey, MorphToMany, MorphedByMany, create, factory, join_row, model, morph,
};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Image, User};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PostStatus {
    #[default]
    Draft,
    Published,
    /// Written and waiting for its date, so nobody has to remember to come back and publish.
    Scheduled,
    /// Taken down but kept: a post that has been linked to or indexed keeps its row and URL.
    Archived,
}

impl PostStatus {
    pub const ALL: [PostStatus; 4] = [
        PostStatus::Draft,
        PostStatus::Published,
        PostStatus::Scheduled,
        PostStatus::Archived,
    ];

    pub fn label(self) -> &'static str {
        match self {
            PostStatus::Draft => "Draft",
            PostStatus::Published => "Published",
            PostStatus::Scheduled => "Scheduled",
            PostStatus::Archived => "Archived",
        }
    }
}

/// What a category is a category *of*. The group keeps a blog category out of a product picker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CategoryGroup {
    #[default]
    Blog,
}

#[morph]
pub enum Categorizable {
    Post(Post),
}

#[morph]
pub enum Taggable {
    Post(Post),
}

#[join_row(table = "categorizables")]
pub struct Categorization {
    pub categorizable: MorphKey<Categorizable>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[join_row(table = "taggables")]
pub struct Tagging {
    pub taggable: MorphKey<Taggable>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[model]
pub struct Category {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub category_group: CategoryGroup,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    #[default]
    pub flow_order: u32,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "parent_id")]
    pub parent: BelongsTo<Option<Category>>,
    #[morphed_by_many(Categorization::categorizable)]
    pub posts: MorphedByMany<Post>,
}

#[model]
pub struct Tag {
    pub id: u64,
    pub name: String,
    pub slug: String,
    #[default]
    pub is_active: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[morphed_by_many(Tagging::taggable)]
    pub posts: MorphedByMany<Post>,
}

#[model]
pub struct Post {
    pub id: u64,
    pub user_id: Option<u64>,
    pub image_id: Option<u64>,
    pub title: String,
    pub slug: String,
    pub excerpt: String,
    pub content: String,
    #[default]
    pub read_minutes: u32,
    #[default]
    pub views: u64,
    pub meta_title: Option<String>,
    pub meta_description: Option<String>,
    #[default]
    pub status: PostStatus,
    pub published_at: Option<Timestamp>,
    #[default]
    pub is_featured: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub image: BelongsTo<Option<Image>>,
    #[morph_to_many(Categorization::categorizable)]
    pub categories: MorphToMany<Category>,
    #[morph_to_many(Tagging::taggable)]
    pub tags: MorphToMany<Tag>,
}

impl Post {
    /// The morph name image and video usages record a post under.
    pub const USAGE_TYPE: &str = "post";

    /// Readable by the public: published, and past its moment. The date half is what makes a
    /// post published for tomorrow stay out of sight until tomorrow.
    pub fn live() -> Condition {
        Post::status.eq(PostStatus::Published)
            & Post::published_at.is_not_null()
            & Post::published_at.le(laravel::now())
    }

    pub fn due_for_publishing() -> Condition {
        Post::status.eq(PostStatus::Scheduled)
            & Post::published_at.is_not_null()
            & Post::published_at.le(laravel::now())
    }

    pub fn is_live(&self) -> bool {
        self.status == PostStatus::Published && self.published_at.is_some_and(|at| at <= laravel::now().timestamp())
    }

    pub fn meta_title_or_default(&self) -> &str {
        self.meta_title
            .as_deref()
            .filter(|title| !title.is_empty())
            .unwrap_or(&self.title)
    }

    pub fn meta_description_or_default(&self) -> String {
        match self.meta_description.as_deref().filter(|text| !text.is_empty()) {
            Some(description) => description.to_owned(),
            None => self.excerpt.chars().take(155).collect(),
        }
    }

    pub fn path(&self) -> String {
        format!("/blog/{}", self.slug)
    }
}

#[factory(Category)]
pub struct CategoryFactory;

impl CategoryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Category> {
        let name = format!("{} {}", fake.words(2), fake.unique().number(1_u64..1_000_000));

        create!(Category {
            category_group: CategoryGroup::Blog,
            slug: crate::actions::media_folders::slug(&name),
            name,
        })
    }
}

#[factory(Tag)]
pub struct TagFactory;

impl TagFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Tag> {
        let name = format!("{} {}", fake.words(2), fake.unique().number(1_u64..1_000_000));

        create!(Tag {
            slug: crate::actions::media_folders::slug(&name),
            name,
        })
    }
}

#[factory(Post)]
pub struct PostFactory;

impl PostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Post> {
        let title = format!("{} {}", fake.sentence(), fake.unique().number(1_u64..1_000_000));

        create!(Post {
            user: User::factory(),
            slug: crate::actions::media_folders::slug(&title),
            title,
            excerpt: fake.sentence(),
            content: format!("<p>{}</p>", fake.paragraph()),
        })
    }

    pub fn live(self) -> Self {
        self.state(|post, _| {
            post.status(PostStatus::Published)
                .published_at(laravel::now() - 1.hours())
        })
    }
}
