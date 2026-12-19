use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::storage;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{User, UserType};

/// Who may see one item in a media library. Carried by the item itself and never inherited from
/// its folder: folders are labels people reorganise, and permissions that move when a file is
/// refiled are permissions nobody can reason about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MediaVisibility {
    /// Only the uploader and administrators.
    #[default]
    Private,
    /// Every account of the type named in `visible_to_type`.
    Type,
    /// Anyone, including on public pages.
    Public,
}

impl MediaVisibility {
    /// The visibility and audience a row stores. A member's media is theirs alone whatever the
    /// form asked for, and only `Type` keeps an audience, so changing visibility twice can't
    /// quietly restore an old one.
    pub fn for_owner(self, audience: Option<UserType>, owner: Option<&User>) -> (MediaVisibility, Option<UserType>) {
        match owner {
            Some(owner) if !owner.is_admin() => (MediaVisibility::Private, None),
            _ => match self {
                MediaVisibility::Type => (self, audience),
                _ => (self, None),
            },
        }
    }
}

#[model]
pub struct ImageFolder {
    pub id: u64,
    /// None is a shared folder: it belongs to the site rather than to a person.
    pub user_id: Option<u64>,
    pub parent_id: Option<u64>,
    pub name: String,
    pub slug: String,
    #[default]
    pub visibility: MediaVisibility,
    pub visible_to_type: Option<UserType>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[has_many]
    pub images: HasMany<Image>,
}

impl ImageFolder {
    /// The folders a library screen lists. A member browses their own; an administrator the
    /// site's: shared folders and those an admin made. `owner` is one account's library, asked
    /// for by a screen that has already established the right to look.
    pub fn browsable_by(viewer: &User, owner: Option<&User>) -> Condition {
        match owner {
            Some(owner) => ImageFolder::user_id.eq(owner.id),
            None if viewer.is_admin() => {
                ImageFolder::user_id.is_null() | ImageFolder::user.exists_where(User::user_type.eq(UserType::Admin))
            }
            None => ImageFolder::user_id.eq(viewer.id),
        }
    }

    pub fn is_shared(&self) -> bool {
        self.user_id.is_none()
    }

    /// Whether an image belonging to `owner` may be filed here: only where the owner's own library
    /// shows the folder, so nothing disappears from it by being moved.
    pub async fn accepts(&self, owner: &User) -> laravel::Result<bool> {
        ImageFolder::query()
            .filter(ImageFolder::id.eq(self.id) & ImageFolder::browsable_by(owner, None))
            .exists()
            .await
    }
}

#[model]
pub struct Image {
    pub id: u64,
    pub user_id: u64,
    pub image_folder_id: Option<u64>,
    /// The display name, and the only part anybody may rename.
    pub title: String,
    #[serde(skip)]
    pub file_path: String,
    #[serde(skip)]
    #[default]
    pub disk: String,
    pub mime_type: String,
    pub extension: String,
    /// Bytes.
    pub size: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub alt_text: Option<String>,
    #[default]
    pub visibility: MediaVisibility,
    pub visible_to_type: Option<UserType>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub image_folder: BelongsTo<Option<ImageFolder>>,
    #[has_many]
    pub usages: HasMany<ImageUsage>,
}

impl Image {
    /// The images a library screen lists. A member's uploads are theirs alone, and they stay out
    /// of the admin library too: reaching one member's library is the per-member screen, which
    /// passes `owner`.
    pub fn visible_to(viewer: &User, owner: Option<&User>) -> Condition {
        match owner {
            Some(owner) => Image::user_id.eq(owner.id),
            None if viewer.is_admin() => Image::user.exists_where(User::user_type.eq(UserType::Admin)),
            None => Image::user_id.eq(viewer.id),
        }
    }

    /// Seeing an image is not the right to change it: an administrator may, and so may the owner.
    pub fn is_manageable_by(&self, user: &User) -> bool {
        user.is_admin() || self.user_id == user.id
    }

    /// Only these can be cropped: a GIF would keep its first frame, and an SVG has no pixels.
    pub fn can_crop(&self) -> bool {
        matches!(self.mime_type.as_str(), "image/jpeg" | "image/png" | "image/webp")
    }

    /// The address every page using this image points at. It never changes, crops included.
    pub async fn url(&self) -> laravel::Result<String> {
        storage::disk(&self.disk)?.url(&self.file_path).await
    }

    /// The URL stamped with the last change, for the library's own tiles: a crop writes over the
    /// same file, and the browser would go on showing the copy it holds.
    pub async fn preview_url(&self) -> laravel::Result<String> {
        Ok(format!("{}?v={}", self.url().await?, self.updated_at.as_second()))
    }
}

/// A record that something is using an image, so "is this image in use" is one indexed query
/// rather than a scan of every model that might embed one.
#[model]
pub struct ImageUsage {
    pub id: u64,
    pub image_id: u64,
    pub usable_type: String,
    pub usable_id: u64,
    /// Which attribute holds it: a cover and an image in the body are different usages.
    pub field: String,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub image: BelongsTo<Image>,
}

#[factory(ImageFolder)]
pub struct ImageFolderFactory;

impl ImageFolderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<ImageFolder> {
        let name = fake.words(2);

        create!(ImageFolder {
            slug: name.slug(),
            name,
        })
    }

    pub fn owned_by(self, user: &User) -> Self {
        let id = user.id;
        self.state(move |folder, _| folder.user_id(id))
    }
}

#[factory(Image)]
pub struct ImageFactory;

impl ImageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Image> {
        create!(Image {
            user: User::factory(),
            title: fake.words(2),
            file_path: format!("library/{}.png", fake.uuid()),
            disk: "public",
            mime_type: "image/png",
            extension: "png",
            size: 1024_u64,
            width: 100_u32,
            height: 100_u32,
        })
    }
}
