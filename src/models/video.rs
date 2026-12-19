use laravel::db::Condition;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::models::{MediaVisibility, User, UserType};

/// The video hosts the library accepts, and so the only hosts a page of ours will frame.
///
/// This is the allowlist, not a convenience. A row stores a provider and an id, and the player
/// URL is rebuilt from them on every render, so no URL an author typed ever reaches a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum VideoProvider {
    Youtube,
    Vimeo,
}

impl VideoProvider {
    pub fn label(self) -> &'static str {
        match self {
            VideoProvider::Youtube => "YouTube",
            VideoProvider::Vimeo => "Vimeo",
        }
    }

    /// The player. YouTube's no-cookie host sets nothing until the reader presses play, so a
    /// page with a video on it doesn't need a consent banner it wouldn't otherwise need.
    pub fn embed_url(self, id: &str) -> String {
        match self {
            VideoProvider::Youtube => format!("https://www.youtube-nocookie.com/embed/{id}"),
            VideoProvider::Vimeo => format!("https://player.vimeo.com/video/{id}"),
        }
    }

    pub fn watch_url(self, id: &str) -> String {
        match self {
            VideoProvider::Youtube => format!("https://www.youtube.com/watch?v={id}"),
            VideoProvider::Vimeo => format!("https://vimeo.com/{id}"),
        }
    }

    /// A still for the grid. Vimeo's needs an API call per tile, which a grid isn't worth.
    pub fn thumbnail_url(self, id: &str) -> Option<String> {
        match self {
            VideoProvider::Youtube => Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            VideoProvider::Vimeo => None,
        }
    }

    /// The provider and id behind any link one of them serves: the watch page, the short link,
    /// shorts and live paths, or an embed URL that has been through here before. `None` for
    /// anything else, which every caller treats as a refusal.
    pub fn resolve(link: &str) -> Option<(VideoProvider, String)> {
        let url = Url::parse(link.trim()).ok()?;

        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }

        let host = url.host_str()?.to_ascii_lowercase();
        let host = host.strip_prefix("www.").unwrap_or(&host);
        let segments: Vec<&str> = url.path_segments()?.filter(|segment| !segment.is_empty()).collect();

        let found = match (host, segments.as_slice()) {
            ("youtube.com" | "m.youtube.com" | "youtube-nocookie.com", ["watch"]) => url
                .query_pairs()
                .find(|(key, _)| key == "v")
                .map(|(_, id)| (VideoProvider::Youtube, id.into_owned())),
            ("youtube.com" | "m.youtube.com" | "youtube-nocookie.com", ["embed" | "v" | "shorts" | "live", id, ..]) => {
                Some((VideoProvider::Youtube, (*id).to_owned()))
            }
            ("youtu.be", [id, ..]) => Some((VideoProvider::Youtube, (*id).to_owned())),
            ("vimeo.com", ["video", id, ..]) | ("vimeo.com", [id, ..]) | ("player.vimeo.com", ["video", id, ..]) => {
                Some((VideoProvider::Vimeo, (*id).to_owned()))
            }
            _ => None,
        }?;

        found.0.is_valid_id(&found.1).then_some(found)
    }

    fn is_valid_id(self, id: &str) -> bool {
        match self {
            VideoProvider::Youtube => {
                (6..=20).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            }
            VideoProvider::Vimeo => (6..=12).contains(&id.len()) && id.chars().all(|c| c.is_ascii_digit()),
        }
    }
}

#[model]
pub struct VideoFolder {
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
    pub videos: HasMany<Video>,
}

impl VideoFolder {
    /// The same rule as image folders: a member browses their own, an administrator the site's.
    pub fn browsable_by(viewer: &User, owner: Option<&User>) -> Condition {
        match owner {
            Some(owner) => VideoFolder::user_id.eq(owner.id),
            None if viewer.is_admin() => {
                VideoFolder::user_id.is_null() | VideoFolder::user.exists_where(User::user_type.eq(UserType::Admin))
            }
            None => VideoFolder::user_id.eq(viewer.id),
        }
    }

    pub fn is_shared(&self) -> bool {
        self.user_id.is_none()
    }

    /// Whether a video belonging to `owner` may be filed here: only where its owner's library shows it.
    pub async fn accepts(&self, owner: &User) -> laravel::Result<bool> {
        VideoFolder::query()
            .filter(VideoFolder::id.eq(self.id) & VideoFolder::browsable_by(owner, None))
            .exists()
            .await
    }
}

/// One video in the library: a reference to somebody else's host, never a file of ours.
#[model]
pub struct Video {
    pub id: u64,
    pub user_id: u64,
    pub video_folder_id: Option<u64>,
    pub title: String,
    pub provider: VideoProvider,
    pub video_id: String,
    pub description: Option<String>,
    /// Seconds, only where somebody typed it: nothing here asks the provider.
    pub duration: Option<u32>,
    #[default]
    pub visibility: MediaVisibility,
    pub visible_to_type: Option<UserType>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub video_folder: BelongsTo<Option<VideoFolder>>,
    #[has_many]
    pub usages: HasMany<VideoUsage>,
}

impl Video {
    /// The same rule as images: a member's videos are theirs alone and stay out of the admin library.
    pub fn visible_to(viewer: &User, owner: Option<&User>) -> Condition {
        match owner {
            Some(owner) => Video::user_id.eq(owner.id),
            None if viewer.is_admin() => Video::user.exists_where(User::user_type.eq(UserType::Admin)),
            None => Video::user_id.eq(viewer.id),
        }
    }

    pub fn is_manageable_by(&self, user: &User) -> bool {
        user.is_admin() || self.user_id == user.id
    }

    pub fn embed_url(&self) -> String {
        self.provider.embed_url(&self.video_id)
    }

    pub fn watch_url(&self) -> String {
        self.provider.watch_url(&self.video_id)
    }

    pub fn thumbnail_url(&self) -> Option<String> {
        self.provider.thumbnail_url(&self.video_id)
    }
}

/// A record that something is using a video, so a video on a published page refuses to be deleted.
#[model]
pub struct VideoUsage {
    pub id: u64,
    pub video_id: u64,
    pub usable_type: String,
    pub usable_id: u64,
    pub field: String,
    #[default]
    pub created_at: Timestamp,

    #[belongs_to]
    pub video: BelongsTo<Video>,
}

#[factory(VideoFolder)]
pub struct VideoFolderFactory;

impl VideoFolderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<VideoFolder> {
        let name = fake.words(2);

        create!(VideoFolder {
            slug: name.slug(),
            name,
        })
    }
}

#[factory(Video)]
pub struct VideoFactory;

impl VideoFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Video> {
        create!(Video {
            user: User::factory(),
            title: fake.words(2),
            provider: VideoProvider::Vimeo,
            video_id: fake.unique().number(100_000_000_u64..999_999_999).to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::VideoProvider::{self, Vimeo, Youtube};

    fn resolved(link: &str) -> Option<(VideoProvider, String)> {
        VideoProvider::resolve(link)
    }

    #[test]
    fn every_shape_a_share_button_gives_resolves() {
        let id = Some((Youtube, "dQw4w9WgXcQ".to_owned()));

        assert_eq!(resolved("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42"), id);
        assert_eq!(resolved("https://youtu.be/dQw4w9WgXcQ?si=abc"), id);
        assert_eq!(resolved("https://youtube.com/shorts/dQw4w9WgXcQ"), id);
        assert_eq!(resolved("https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ"), id);
        assert_eq!(
            resolved("https://vimeo.com/76979871"),
            Some((Vimeo, "76979871".to_owned()))
        );
        assert_eq!(
            resolved("https://player.vimeo.com/video/76979871?h=x"),
            Some((Vimeo, "76979871".to_owned()))
        );
    }

    #[test]
    fn anything_else_is_refused() {
        assert_eq!(resolved("https://evil.example/embed/dQw4w9WgXcQ"), None);
        assert_eq!(resolved("https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(resolved("javascript:alert(1)//youtube.com/watch?v=dQw4w9WgXcQ"), None);
        assert_eq!(resolved("https://www.youtube.com/watch?v=<script>"), None);
        assert_eq!(resolved("https://vimeo.com/channels/staffpicks"), None);
        assert_eq!(resolved("not a link"), None);
    }
}
