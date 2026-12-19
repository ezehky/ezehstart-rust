//! The video library: references to videos on an allowlisted host, never files of ours. A row is
//! a provider and the provider's id, and its folders follow the same rules as the image library's.

use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::media_folders;
use crate::models::{
    ActivityAction, ActivityLog, MediaVisibility, SiteConfig, User, UserType, Video, VideoFolder, VideoProvider,
    VideoUsage,
};

/// What adding a link came to.
pub enum Added {
    Video(Box<Video>),
    /// The account already holds this video. Adding it twice is a slip, and the useful answer
    /// to a slip is the thing the person meant.
    Existing(Box<Video>),
    QuotaFull,
    /// Not a link from an allowed host.
    Refused,
}

pub struct VideoDetails<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub duration: Option<u32>,
    pub folder: Option<&'a VideoFolder>,
    pub visibility: MediaVisibility,
    pub audience: Option<UserType>,
}

pub struct FolderSettings<'a> {
    pub name: &'a str,
    pub parent: Option<&'a VideoFolder>,
    pub shared: bool,
    pub visibility: MediaVisibility,
    pub audience: Option<UserType>,
}

/// How many more videos this account may add, or `None` for no limit. Administrators are never counted.
pub async fn remaining_for(user: &User) -> laravel::Result<Option<u64>> {
    if user.is_admin() {
        return Ok(None);
    }

    let Some(limit) = SiteConfig::load().await?.uploads.video_limit() else {
        return Ok(None);
    };

    Ok(Some(limit.saturating_sub(user.videos().count().await?)))
}

/// Add a pasted link to the account's library. Nothing calls out to the provider for its title,
/// so an untitled video is named after its host and renamed by whoever cares.
pub async fn add(user: &User, link: &str, details: VideoDetails<'_>, request: &Request) -> laravel::Result<Added> {
    let Some((provider, video_id)) = VideoProvider::resolve(link) else {
        return Ok(Added::Refused);
    };

    let existing = Video::query()
        .filter(Video::user_id.eq(user.id) & Video::provider.eq(provider) & Video::video_id.eq(&video_id))
        .first()
        .await?;

    if let Some(existing) = existing {
        return Ok(Added::Existing(Box::new(existing)));
    }

    if remaining_for(user).await? == Some(0) {
        return Ok(Added::QuotaFull);
    }

    let title = match details.title.trim() {
        "" => format!("{} video", provider.label()),
        title => title.to_owned(),
    };
    let (visibility, audience) = details.visibility.for_owner(details.audience, Some(user));

    let video = create!(Video {
        user_id: user.id,
        video_folder_id: details.folder.map(|folder| folder.id),
        title: &title,
        provider,
        video_id,
        description: cleaned(details.description),
        duration: details.duration,
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(ActivityAction::VideoAdd, format!("Added the video “{title}”."))
        .by(user)
        .on("video", video.id)
        .from(request)
        .save()
        .await?;

    Ok(Added::Video(Box::new(video)))
}

/// Rename, describe and refile a video. The provider and id never change: repointing a row
/// would silently change what every page already embedding it shows.
pub async fn update(
    actor: &User,
    video: &mut Video,
    details: VideoDetails<'_>,
    request: &Request,
) -> laravel::Result<()> {
    let owner: User = video.user().first_or_fail().await?;
    let (visibility, audience) = details.visibility.for_owner(details.audience, Some(&owner));
    let original = snapshot(video);

    update!(video {
        title: details.title.trim(),
        description: cleaned(details.description),
        duration: details.duration,
        video_folder_id: details.folder.map(|folder| folder.id),
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::VideoUpdate,
        format!("Updated the video “{}”.", video.title),
    )
    .by(actor)
    .on("video", video.id)
    .changes(original, snapshot(video))
    .from(request)
    .save()
    .await
    .map(drop)
}

/// Remove a video from the library, or say why not. Nothing is deleted at the provider, and
/// nothing should be: the file was never ours.
pub async fn delete(actor: &User, video: Video, request: &Request) -> laravel::Result<Result<(), String>> {
    let uses = video.usages().count().await?;

    if uses > 0 {
        return Ok(Err(format!(
            "“{}” is used in {uses} place(s). Remove it from there first.",
            video.title
        )));
    }

    let (id, title) = (video.id, video.title.clone());

    video.delete().await?;

    ActivityLog::entry(ActivityAction::VideoDelete, format!("Deleted the video “{title}”."))
        .by(actor)
        .on("video", id)
        .from(request)
        .save()
        .await?;

    Ok(Ok(()))
}

/// Refile a batch. Only videos whose owner's library shows the folder move.
pub async fn move_videos(
    actor: &User,
    videos: Vec<Video>,
    folder: Option<&VideoFolder>,
    request: &Request,
) -> laravel::Result<usize> {
    let destination = folder.map_or("the library root".to_owned(), |folder| folder.name.clone());
    let mut moved = 0;

    for mut video in videos {
        if let Some(folder) = folder
            && !folder.accepts(&video.user().first_or_fail().await?).await?
        {
            continue;
        }

        let original = json!({ "video_folder_id": video.video_folder_id });

        update!(video {
            video_folder_id: folder.map(|folder| folder.id)
        })
        .await?;

        ActivityLog::entry(
            ActivityAction::VideoUpdate,
            format!("Moved the video “{}” to {destination}.", video.title),
        )
        .by(actor)
        .on("video", video.id)
        .changes(original, json!({ "video_folder_id": video.video_folder_id }))
        .from(request)
        .save()
        .await?;

        moved += 1;
    }

    Ok(moved)
}

/// Make a folder, or say why not: names are unique among siblings.
pub async fn create_folder(
    actor: &User,
    settings: FolderSettings<'_>,
    request: &Request,
) -> laravel::Result<Result<VideoFolder, String>> {
    let owner_id = (!(settings.shared && actor.is_admin())).then_some(actor.id);
    let name = settings.name.trim();
    let parent_id = settings.parent.map(|parent| parent.id);

    if sibling(owner_id, parent_id, name).await?.is_some() {
        return Ok(Err(format!("There is already a folder called “{name}” here.")));
    }

    let (visibility, audience) = settings
        .visibility
        .for_owner(settings.audience, owner_id.map(|_| actor));
    let folder = create!(VideoFolder {
        user_id: owner_id,
        parent_id,
        name,
        slug: media_folders::slug(name),
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::VideoFolderCreate,
        format!("Created the video folder “{name}”."),
    )
    .by(actor)
    .on("video_folder", folder.id)
    .from(request)
    .save()
    .await?;

    Ok(Ok(folder))
}

/// Rename a folder and reset who may browse it. The videos inside keep their own visibility.
pub async fn update_folder(
    actor: &User,
    folder: &mut VideoFolder,
    name: &str,
    visibility: MediaVisibility,
    audience: Option<UserType>,
    request: &Request,
) -> laravel::Result<Result<(), String>> {
    let name = name.trim();

    if let Some(existing) = sibling(folder.user_id, folder.parent_id, name).await?
        && existing.id != folder.id
    {
        return Ok(Err(format!("There is already a folder called “{name}” here.")));
    }

    let owner: Option<User> = folder.user().first().await?;
    let (visibility, audience) = visibility.for_owner(audience, owner.as_ref());
    let original =
        json!({ "name": folder.name, "visibility": folder.visibility, "visible_to_type": folder.visible_to_type });

    update!(folder {
        name,
        slug: media_folders::slug(name),
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::VideoFolderUpdate,
        format!("Updated the video folder “{name}”."),
    )
    .by(actor)
    .on("video_folder", folder.id)
    .changes(
        original,
        json!({ "name": folder.name, "visibility": folder.visibility, "visible_to_type": folder.visible_to_type }),
    )
    .from(request)
    .save()
    .await?;

    Ok(Ok(()))
}

/// Remove a folder. Its videos fall back to the root and its subfolders move up, by foreign key.
pub async fn delete_folder(actor: &User, folder: VideoFolder, request: &Request) -> laravel::Result<()> {
    let (id, name) = (folder.id, folder.name.clone());

    folder.delete().await?;

    ActivityLog::entry(
        ActivityAction::VideoFolderDelete,
        format!("Deleted the video folder “{name}”."),
    )
    .by(actor)
    .on("video_folder", id)
    .from(request)
    .save()
    .await
    .map(drop)
}

/// Point one field of a record at these videos, in order, replacing whatever it held.
pub async fn sync_usages(usable_type: &str, usable_id: u64, field: &str, video_ids: &[u64]) -> laravel::Result<()> {
    db::transaction(async |_| {
        VideoUsage::query()
            .filter(VideoUsage::usable_type.eq(usable_type))
            .filter(VideoUsage::usable_id.eq(usable_id))
            .filter(VideoUsage::field.eq(field))
            .delete()
            .await?;

        let mut seen = Vec::new();

        for id in video_ids.iter().filter(|id| **id > 0) {
            if seen.contains(id) {
                continue;
            }

            seen.push(*id);
            create!(VideoUsage {
                video_id: *id,
                usable_type,
                usable_id,
                field,
            })
            .await?;
        }

        Ok(())
    })
    .await
}

/// Take an account's videos with it when the account is removed outright. There's nothing on
/// disk, only the usage rows that would otherwise stand in the way.
pub async fn purge(user_id: u64) -> laravel::Result<()> {
    let ids: Vec<u64> = Video::query()
        .filter(Video::user_id.eq(user_id))
        .get()
        .await?
        .iter()
        .map(|video| video.id)
        .collect();

    if ids.is_empty() {
        return Ok(());
    }

    VideoUsage::query()
        .filter(VideoUsage::video_id.is_in(ids.clone()))
        .delete()
        .await?;
    Video::query().filter(Video::id.is_in(ids)).delete().await?;

    Ok(())
}

fn cleaned(text: Option<&str>) -> Option<String> {
    text.map(str::trim).filter(|text| !text.is_empty()).map(str::to_owned)
}

async fn sibling(owner_id: Option<u64>, parent_id: Option<u64>, name: &str) -> laravel::Result<Option<VideoFolder>> {
    let owner = match owner_id {
        Some(id) => VideoFolder::user_id.eq(id),
        None => VideoFolder::user_id.is_null(),
    };
    let parent = match parent_id {
        Some(id) => VideoFolder::parent_id.eq(id),
        None => VideoFolder::parent_id.is_null(),
    };

    VideoFolder::query()
        .filter(owner & parent & VideoFolder::slug.eq(media_folders::slug(name)))
        .first()
        .await
}

fn snapshot(video: &Video) -> serde_json::Value {
    json!({
        "title": video.title,
        "description": video.description,
        "duration": video.duration,
        "video_folder_id": video.video_folder_id,
        "visibility": video.visibility,
        "visible_to_type": video.visible_to_type,
    })
}
