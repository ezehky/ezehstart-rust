use laravel::db::Builder;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde::Serialize;

use crate::actions::media_folders::{self, FolderSummary};
use crate::actions::video_library::{self, Added, VideoDetails};
use crate::http::handlers::library::{self, Filters};
use crate::models::{MediaVisibility, User, UserType, Video, VideoFolder, VideoProvider};

#[laravel::input]
#[validate(authenticated)]
pub struct AddForm {
    #[validate(required, max_length(500))]
    url: String,
    #[validate(max_length(255))]
    title: Option<String>,
    folder_id: Option<u64>,
    #[serde(default)]
    visibility: MediaVisibility,
    #[validate(required_if(visibility, "type"))]
    visible_to_type: Option<UserType>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct VideoForm {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(2000))]
    description: Option<String>,
    /// Seconds. Twelve hours isn't a real ceiling on video, just one that keeps a typo out.
    #[validate(between(1, 43200))]
    duration: Option<u32>,
    video_folder_id: Option<u64>,
    #[serde(default)]
    visibility: MediaVisibility,
    #[validate(required_if(visibility, "type"))]
    visible_to_type: Option<UserType>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct Selection {
    #[validate(required, min_items(1), max_items(200))]
    ids: Vec<u64>,
}

#[derive(Serialize)]
struct VideoSummary {
    id: u64,
    title: String,
    description: Option<String>,
    provider: VideoProvider,
    provider_label: &'static str,
    embed_url: String,
    watch_url: String,
    thumbnail_url: Option<String>,
    duration: Option<u32>,
    video_folder_id: Option<u64>,
    visibility: MediaVisibility,
    visible_to_type: Option<UserType>,
    created_at: laravel::time::Timestamp,
}

impl From<Video> for VideoSummary {
    fn from(video: Video) -> Self {
        VideoSummary {
            provider_label: video.provider.label(),
            embed_url: video.embed_url(),
            watch_url: video.watch_url(),
            thumbnail_url: video.thumbnail_url(),
            id: video.id,
            title: video.title,
            description: video.description,
            provider: video.provider,
            duration: video.duration,
            video_folder_id: video.video_folder_id,
            visibility: video.visibility,
            visible_to_type: video.visible_to_type,
            created_at: video.created_at,
        }
    }
}

pub async fn index(Authenticated(user): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    page(&user, None, filters).await
}

/// Add a pasted link. A link the account already holds opens the row it has rather than failing.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<AddForm>().await?;
    let folder = browsable_folder(&user, form.folder_id).await?;

    let added = video_library::add(
        &user,
        &form.url,
        VideoDetails {
            title: form.title.as_deref().unwrap_or_default(),
            description: None,
            duration: None,
            folder: folder.as_ref(),
            visibility: form.visibility,
            audience: form.visible_to_type,
        },
        &request,
    )
    .await?;

    let status = match added {
        Added::Video(video) => {
            inertia::flash("added", video.id)?;
            "Video added to the library."
        }
        Added::Existing(video) => {
            inertia::flash("added", video.id)?;
            "That video is already in the library, so nothing was added."
        }
        Added::QuotaFull => invalid!(url => "Your video limit is full. Remove one before adding another."),
        Added::Refused => invalid!(url => "Paste a link from YouTube (youtube.com, youtu.be) or Vimeo (vimeo.com)."),
    };

    Ok(Redirect::back().with("status", status))
}

/// The title, description and folder change; the provider and id never do.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut video: Video,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(video.is_manageable_by(&user), 404)?;

    let form = request.validate::<VideoForm>().await?;
    let owner: User = video.user().first_or_fail().await?;
    let folder = browsable_folder(&user, form.video_folder_id).await?;

    if let Some(folder) = &folder
        && !folder.accepts(&owner).await?
    {
        invalid!(video_folder_id => "That folder isn't in this video's library.");
    }

    video_library::update(
        &user,
        &mut video,
        VideoDetails {
            title: &form.title,
            description: form.description.as_deref(),
            duration: form.duration,
            folder: folder.as_ref(),
            visibility: form.visibility,
            audience: form.visible_to_type,
        },
        &request,
    )
    .await?;

    Ok(Redirect::back().with("status", "Video saved."))
}

/// Delete a selection. A video something is using stays, and the message says which.
pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<Selection>().await?;
    let videos = manageable(&user, &form.ids).await?;
    let (mut deleted, mut refused) = (0, Vec::new());

    for video in videos {
        match video_library::delete(&user, video, &request).await? {
            Ok(()) => deleted += 1,
            Err(reason) => refused.push(reason),
        }
    }

    let status = match refused.is_empty() {
        true => format!("{deleted} video(s) removed from the library."),
        false => format!("{deleted} video(s) removed from the library. {}", refused.join(" ")),
    };

    Ok(Redirect::back().with("status", status))
}

/// The library screen; `owner` is one member's library, opened from their page.
pub async fn page(viewer: &User, owner: Option<&User>, filters: Filters) -> laravel::Result<Page> {
    let folders = VideoFolder::query()
        .filter(VideoFolder::browsable_by(viewer, owner))
        .get()
        .await?;
    let current = filters
        .folder
        .and_then(|id| folders.iter().find(|folder| folder.id == id))
        .map(|folder| folder.id);

    let videos = listing(viewer, owner, current, &filters)
        .paginate(library::PER_PAGE)
        .await?
        .with_query_string()
        .map(VideoSummary::from);

    Ok(inertia::render(
        "library/Videos",
        props! {
            videos,
            folders => media_folders::tree(folders.iter().map(FolderSummary::from).collect()),
            current,
            filters,
            owner => library::owner_summary(owner),
            remaining => video_library::remaining_for(viewer).await?,
            base => viewer.user_type.dashboard_path(),
            abilities => library::abilities(viewer, owner, library::VIDEO_GATE).await?,
        },
    ))
}

/// The videos this account may manage out of the ids it sent; anything else is dropped.
pub async fn manageable(user: &User, ids: &[u64]) -> laravel::Result<Vec<Video>> {
    let videos = Video::query().filter(Video::id.is_in(ids.to_vec())).get().await?;

    Ok(videos
        .into_iter()
        .filter(|video| video.is_manageable_by(user))
        .collect())
}

/// A folder this account may file into or under, or a 404.
pub async fn browsable_folder(user: &User, id: Option<u64>) -> laravel::Result<Option<VideoFolder>> {
    let Some(id) = id else {
        return Ok(None);
    };

    let folder = VideoFolder::query()
        .filter(VideoFolder::id.eq(id) & VideoFolder::browsable_by(user, None))
        .first()
        .await?;

    Ok(Some(folder.or_abort(404)?))
}

fn listing(viewer: &User, owner: Option<&User>, folder: Option<u64>, filters: &Filters) -> Builder<Video> {
    let mut query = Video::query().filter(Video::visible_to(viewer, owner));

    if let Some(folder) = folder {
        query = query.filter(Video::video_folder_id.eq(folder));
    }

    if let Some(search) = filters.search() {
        query = query.filter(Video::title.contains(search));
    }

    match filters.sort() {
        Some("oldest") => query.order_by(Video::created_at).order_by(Video::id),
        Some("name") => query.order_by(Video::title).order_by(Video::id),
        _ => query.order_by(Video::created_at.desc()).order_by(Video::id.desc()),
    }
}
