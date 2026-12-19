//! The image library: storing uploads, cropping in place, folders, and the rules about when an
//! image may be deleted.
//!
//! The stored path is written once and never changes. A rename changes the title, a crop
//! rewrites the file at the same path, so every page already pointing at an image keeps working.

use std::collections::BTreeMap;
use std::io::Cursor;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use laravel::db;
use laravel::http::UploadedFile;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::storage;
use serde_json::json;

use crate::models::{
    ActivityAction, ActivityLog, Image, ImageFolder, ImageUsage, MediaVisibility, SiteConfig, User, UserType,
};

/// Where uploads land, under the uploader's id so one library is one prefix on disk.
pub const STORAGE_PATH: &str = "library";
pub const DISK: &str = "public";

/// Wider than any screen it's shown on, so a full-width hero still looks sharp.
const MAX_DIMENSION: u32 = 2560;
/// Past about 80 the file grows faster than the eye can tell.
const WEBP_QUALITY: f32 = 80.0;
const JPEG_QUALITY: u8 = 90;
/// The smallest crop that's still a picture, in pixels.
const MIN_CROP: u32 = 10;

/// Who an upload is filed for and who may see it.
pub struct Placement<'a> {
    pub folder: Option<&'a ImageFolder>,
    pub visibility: MediaVisibility,
    pub audience: Option<UserType>,
}

/// What became of one file in an upload.
pub enum Stored {
    Image(Box<Image>),
    /// The member's quota is spent; nothing was written.
    QuotaFull,
    /// Not a JPEG, PNG or WebP under the size limit.
    Rejected,
}

/// How many more images this account may upload, or `None` for no limit. Administrators are
/// never counted: their library is the site's media, and a quota on it is a quota on the site.
pub async fn remaining_for(user: &User) -> laravel::Result<Option<u64>> {
    if user.is_admin() {
        return Ok(None);
    }

    let Some(limit) = SiteConfig::load().await?.uploads.image_limit() else {
        return Ok(None);
    };
    let held = user.images().count().await?;

    Ok(Some(limit.saturating_sub(held)))
}

/// Store one uploaded file and record it. A file the library can't take is reported rather than
/// failing the batch, so a bulk upload can say how many went through.
pub async fn store(
    user: &User,
    file: &UploadedFile,
    placement: &Placement<'_>,
    request: &Request,
) -> laravel::Result<Stored> {
    let uploads = SiteConfig::load().await?.uploads;

    if remaining_for(user).await? == Some(0) {
        return Ok(Stored::QuotaFull);
    }

    let accepted = matches!(file.extension(), Some("jpg" | "jpeg" | "png" | "webp"));

    if !accepted || file.size() > u64::from(uploads.max_image_kilobytes()) * 1024 {
        return Ok(Stored::Rejected);
    }

    let bytes = file.bytes().await?;
    let convert = uploads.convert_to_webp;
    let Some(prepared) = tokio::task::spawn_blocking(move || Prepared::from_upload(bytes, convert)).await? else {
        return Ok(Stored::Rejected);
    };

    let title = title_from(file.client_name());
    let path = format!(
        "{STORAGE_PATH}/{}/{}-{}.{}",
        user.id,
        file_stem(&title),
        laravel::str::random(6).to_lowercase(),
        prepared.extension
    );

    storage::disk(DISK)?.put(&path, prepared.bytes.as_slice()).await?;

    let (visibility, audience) = placement.visibility.for_owner(placement.audience, Some(user));
    let image = create!(Image {
        user_id: user.id,
        image_folder_id: placement.folder.map(|folder| folder.id),
        title: &title,
        file_path: &path,
        disk: DISK,
        mime_type: prepared.mime_type,
        extension: prepared.extension,
        size: prepared.bytes.len() as u64,
        width: prepared.width,
        height: prepared.height,
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(ActivityAction::ImageUpload, format!("Uploaded the image “{title}”."))
        .by(user)
        .on("image", image.id)
        .from(request)
        .save()
        .await?;

    Ok(Stored::Image(Box::new(image)))
}

pub struct ImageChanges<'a> {
    pub title: &'a str,
    pub alt_text: Option<&'a str>,
    pub folder: Option<&'a ImageFolder>,
    pub visibility: MediaVisibility,
    pub audience: Option<UserType>,
}

/// Rename, describe and refile an image. The title changes; the stored path never does.
pub async fn update(
    actor: &User,
    image: &mut Image,
    changes: ImageChanges<'_>,
    request: &Request,
) -> laravel::Result<()> {
    let owner: User = image.user().first_or_fail().await?;
    let (visibility, audience) = changes.visibility.for_owner(changes.audience, Some(&owner));
    let original = snapshot(image);

    update!(image {
        title: changes.title.trim(),
        alt_text: changes.alt_text.map(str::trim).filter(|alt| !alt.is_empty()),
        image_folder_id: changes.folder.map(|folder| folder.id),
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::ImageUpdate,
        format!("Updated the image “{}”.", image.title),
    )
    .by(actor)
    .on("image", image.id)
    .changes(original, snapshot(image))
    .from(request)
    .save()
    .await
    .map(drop)
}

/// The box a crop keeps, as fractions of the picture (0 to 1), the way the crop panel draws it,
/// so the size of the preview never matters.
#[derive(Clone, Copy, Debug)]
pub struct CropBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Cut the stored file down to a box and write it back over itself, at the same path. Returns
/// false, leaving the file alone, when the image can't be cropped or the box is too small.
pub async fn crop(actor: &User, image: &mut Image, area: CropBox, request: &Request) -> laravel::Result<bool> {
    if !image.can_crop() {
        return Ok(false);
    }

    let disk = storage::disk(&image.disk)?;
    let bytes = disk.get_with_limit(&image.file_path, 64 * 1024 * 1024).await?;
    let mime_type = image.mime_type.clone();
    let Some(cropped) = tokio::task::spawn_blocking(move || Prepared::cropped(&bytes, &mime_type, area)).await? else {
        return Ok(false);
    };

    disk.put(&image.file_path, cropped.bytes.as_slice()).await?;

    let original = snapshot(image);

    // updated_at moves even when the numbers come out the same, so the preview asks for the new file...
    update!(image {
        width: cropped.width,
        height: cropped.height,
        size: cropped.bytes.len() as u64,
        updated_at: laravel::now(),
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::ImageUpdate,
        format!("Cropped the image “{}”.", image.title),
    )
    .by(actor)
    .on("image", image.id)
    .changes(original, snapshot(image))
    .from(request)
    .save()
    .await?;

    Ok(true)
}

/// Delete an image and the file behind it, or say why not. An image something is using refuses
/// to go: the foreign key would refuse anyway, and this gives a sentence instead of an error.
pub async fn delete(actor: &User, image: Image, request: &Request) -> laravel::Result<Result<(), String>> {
    let uses = image.usages().count().await?;

    if uses > 0 {
        return Ok(Err(format!(
            "“{}” is used in {uses} place(s). Remove it from there first.",
            image.title
        )));
    }

    let (id, title) = (image.id, image.title.clone());
    let (disk, path) = (image.disk.clone(), image.file_path.clone());

    image.delete().await?;
    storage::disk(&disk)?.delete(&path).await?;

    ActivityLog::entry(ActivityAction::ImageDelete, format!("Deleted the image “{title}”."))
        .by(actor)
        .on("image", id)
        .from(request)
        .save()
        .await?;

    Ok(Ok(()))
}

/// Refile a batch. `None` is the library root. Only images whose owner's library shows the
/// folder move, so nothing disappears from its own library by being filed somewhere else.
pub async fn move_images(
    actor: &User,
    images: Vec<Image>,
    folder: Option<&ImageFolder>,
    request: &Request,
) -> laravel::Result<usize> {
    let destination = folder.map_or("the library root".to_owned(), |folder| folder.name.clone());
    let mut moved = 0;

    for mut image in images {
        if let Some(folder) = folder
            && !folder.accepts(&image.user().first_or_fail().await?).await?
        {
            continue;
        }

        let original = json!({ "image_folder_id": image.image_folder_id });

        update!(image {
            image_folder_id: folder.map(|folder| folder.id)
        })
        .await?;

        ActivityLog::entry(
            ActivityAction::ImageUpdate,
            format!("Moved the image “{}” to {destination}.", image.title),
        )
        .by(actor)
        .on("image", image.id)
        .changes(original, json!({ "image_folder_id": image.image_folder_id }))
        .from(request)
        .save()
        .await?;

        moved += 1;
    }

    Ok(moved)
}

pub struct FolderSettings<'a> {
    pub name: &'a str,
    pub parent: Option<&'a ImageFolder>,
    /// Owned by the site rather than the person making it. Only an administrator's request counts.
    pub shared: bool,
    pub visibility: MediaVisibility,
    pub audience: Option<UserType>,
}

/// Make a folder, or say why not: names are unique among siblings, not across the library.
pub async fn create_folder(
    actor: &User,
    settings: FolderSettings<'_>,
    request: &Request,
) -> laravel::Result<Result<ImageFolder, String>> {
    let owner_id = (!(settings.shared && actor.is_admin())).then_some(actor.id);
    let name = settings.name.trim();
    let parent_id = settings.parent.map(|parent| parent.id);

    if sibling(owner_id, parent_id, name).await?.is_some() {
        return Ok(Err(format!("There is already a folder called “{name}” here.")));
    }

    let owner = owner_id.map(|_| actor);
    let (visibility, audience) = settings.visibility.for_owner(settings.audience, owner);
    let folder = create!(ImageFolder {
        user_id: owner_id,
        parent_id,
        name,
        slug: folder_slug(name),
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::ImageFolderCreate,
        format!("Created the image folder “{name}”."),
    )
    .by(actor)
    .on("image_folder", folder.id)
    .from(request)
    .save()
    .await?;

    Ok(Ok(folder))
}

/// The folder at the end of a path such as `Holiday/Beach`, made wherever it's missing. A folder
/// already in that place under that name is reused, so importing a folder twice files into one tree.
pub async fn folder_for_path(
    actor: &User,
    segments: &[&str],
    mut parent: Option<ImageFolder>,
    settings: &FolderSettings<'_>,
    request: &Request,
) -> laravel::Result<Option<ImageFolder>> {
    let owner_id = (!(settings.shared && actor.is_admin())).then_some(actor.id);

    for name in segments {
        let parent_id = parent.as_ref().map(|folder| folder.id);

        parent = match sibling(owner_id, parent_id, name).await? {
            Some(existing) => Some(existing),
            None => {
                let created = create_folder(
                    actor,
                    FolderSettings {
                        name,
                        parent: parent.as_ref(),
                        ..*settings
                    },
                    request,
                )
                .await?;

                created.ok()
            }
        };
    }

    Ok(parent)
}

/// Rename a folder and reset who may browse it. The images inside keep their own visibility, so
/// tightening a folder never hides an image somebody was deliberately allowed to see.
pub async fn update_folder(
    actor: &User,
    folder: &mut ImageFolder,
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
        slug: folder_slug(name),
        visibility,
        visible_to_type: audience,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::ImageFolderUpdate,
        format!("Updated the image folder “{name}”."),
    )
    .by(actor)
    .on("image_folder", folder.id)
    .changes(
        original,
        json!({ "name": folder.name, "visibility": folder.visibility, "visible_to_type": folder.visible_to_type }),
    )
    .from(request)
    .save()
    .await?;

    Ok(Ok(()))
}

/// Remove a folder. Its images fall back to the root and its subfolders move up a level, both by
/// foreign key, so nothing here walks the tree.
pub async fn delete_folder(actor: &User, folder: ImageFolder, request: &Request) -> laravel::Result<()> {
    let (id, name) = (folder.id, folder.name.clone());

    folder.delete().await?;

    ActivityLog::entry(
        ActivityAction::ImageFolderDelete,
        format!("Deleted the image folder “{name}”."),
    )
    .by(actor)
    .on("image_folder", id)
    .from(request)
    .save()
    .await
    .map(drop)
}

/// The folders this account browses, flattened depth-first for a select, depth in the label.
pub async fn folder_options(viewer: &User, owner: Option<&User>) -> laravel::Result<Vec<(u64, String)>> {
    let folders = ImageFolder::query()
        .filter(ImageFolder::browsable_by(viewer, owner))
        .order_by(ImageFolder::name)
        .get()
        .await?;

    let ids: Vec<u64> = folders.iter().map(|folder| folder.id).collect();
    let mut children: BTreeMap<Option<u64>, Vec<&ImageFolder>> = BTreeMap::new();

    // A parent this account can't browse would strand its children, so they show at the top...
    for folder in &folders {
        let parent = folder.parent_id.filter(|id| ids.contains(id));
        children.entry(parent).or_default().push(folder);
    }

    let mut options = Vec::new();
    let mut stack: Vec<(&ImageFolder, usize)> = children
        .get(&None)
        .into_iter()
        .flatten()
        .rev()
        .map(|folder| (*folder, 0))
        .collect();

    // The depth guard stops a hand-edited cycle from looping forever...
    while let Some((folder, depth)) = stack.pop() {
        options.push((folder.id, format!("{}{}", "— ".repeat(depth), folder.name)));

        if depth < 10 {
            let nested = children.get(&Some(folder.id)).into_iter().flatten().rev();
            stack.extend(nested.map(|child| (*child, depth + 1)));
        }
    }

    Ok(options)
}

/// Point one field of a record at these images, in order, replacing whatever it held. The blog
/// and every other screen that embeds library images record their use through here.
pub async fn sync_usages(usable_type: &str, usable_id: u64, field: &str, image_ids: &[u64]) -> laravel::Result<()> {
    db::transaction(async |_| {
        ImageUsage::query()
            .filter(ImageUsage::usable_type.eq(usable_type))
            .filter(ImageUsage::usable_id.eq(usable_id))
            .filter(ImageUsage::field.eq(field))
            .delete()
            .await?;

        let mut seen = Vec::new();

        for id in image_ids.iter().filter(|id| **id > 0) {
            if seen.contains(id) {
                continue;
            }

            seen.push(*id);
            create!(ImageUsage {
                image_id: *id,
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

/// Take an account's images with it when the account is removed outright. The usage rows go
/// first: the guard that stops a library delete is wrong when the owner is going.
pub async fn purge(user_id: u64) -> laravel::Result<Vec<(String, String)>> {
    let images = Image::query().filter(Image::user_id.eq(user_id)).get().await?;
    let ids: Vec<u64> = images.iter().map(|image| image.id).collect();

    if ids.is_empty() {
        return Ok(Vec::new());
    }

    ImageUsage::query()
        .filter(ImageUsage::image_id.is_in(ids.clone()))
        .delete()
        .await?;
    Image::query().filter(Image::id.is_in(ids)).delete().await?;

    Ok(images.into_iter().map(|image| (image.disk, image.file_path)).collect())
}

/// Remove the files `purge` returned, once the rows are gone for good.
pub async fn delete_files(files: Vec<(String, String)>) -> laravel::Result<()> {
    for (disk, path) in files {
        storage::disk(&disk)?.delete(&path).await?;
    }

    Ok(())
}

/// A file ready to store: possibly re-encoded, measured, and named by its real format.
struct Prepared {
    bytes: Vec<u8>,
    mime_type: &'static str,
    extension: &'static str,
    width: Option<u32>,
    height: Option<u32>,
}

impl Prepared {
    /// Check the bytes are a picture we take, and convert a photo to WebP when the site says so.
    /// A conversion that fails, or comes out larger without having scaled anything, keeps the
    /// original: an upload never fails here.
    fn from_upload(bytes: Vec<u8>, convert: bool) -> Option<Prepared> {
        let format = image::guess_format(&bytes).ok()?;
        let (mime_type, extension) = describe(format)?;
        let (width, height) = ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .ok()?
            .into_dimensions()
            .ok()?;

        let original = Prepared {
            bytes,
            mime_type,
            extension,
            width: Some(width),
            height: Some(height),
        };

        if !convert {
            return Some(original);
        }

        let scale = width.max(height) > MAX_DIMENSION;

        // Re-encoding a WebP at the same size only loses quality...
        if format == ImageFormat::WebP && !scale {
            return Some(original);
        }

        let converted = decode_upright(&original.bytes).map(|picture| match scale {
            true => picture.resize(MAX_DIMENSION, MAX_DIMENSION, image::imageops::FilterType::CatmullRom),
            false => picture,
        });

        match converted.and_then(|picture| encode_webp(&picture).map(|bytes| (bytes, picture))) {
            Some((bytes, picture)) if scale || bytes.len() < original.bytes.len() => Some(Prepared {
                bytes,
                mime_type: "image/webp",
                extension: "webp",
                width: Some(picture.width()),
                height: Some(picture.height()),
            }),
            Some(_) => Some(original),
            None => {
                tracing::warn!("WebP conversion skipped: the upload could not be decoded");
                Some(original)
            }
        }
    }

    /// The box cut out of the picture, kept inside its edges, in the format it came in.
    fn cropped(bytes: &[u8], mime_type: &str, area: CropBox) -> Option<Prepared> {
        let picture = decode_upright(bytes)?;
        let (full_width, full_height) = (f64::from(picture.width()), f64::from(picture.height()));

        let left = (area.x.clamp(0.0, 1.0) * full_width).round() as u32;
        let top = (area.y.clamp(0.0, 1.0) * full_height).round() as u32;
        let width = ((area.width.clamp(0.0, 1.0) * full_width).round() as u32).min(picture.width() - left);
        let height = ((area.height.clamp(0.0, 1.0) * full_height).round() as u32).min(picture.height() - top);

        if width < MIN_CROP || height < MIN_CROP {
            return None;
        }

        let cropped = picture.crop_imm(left, top, width, height);
        let (bytes, mime_type, extension) = match mime_type {
            "image/webp" => (encode_webp(&cropped)?, "image/webp", "webp"),
            "image/png" => (encode(&cropped, ImageFormat::Png)?, "image/png", "png"),
            _ => (encode_jpeg(&cropped)?, "image/jpeg", "jpg"),
        };

        Some(Prepared {
            bytes,
            mime_type,
            extension,
            width: Some(width),
            height: Some(height),
        })
    }
}

fn describe(format: ImageFormat) -> Option<(&'static str, &'static str)> {
    match format {
        ImageFormat::Jpeg => Some(("image/jpeg", "jpg")),
        ImageFormat::Png => Some(("image/png", "png")),
        ImageFormat::WebP => Some(("image/webp", "webp")),
        _ => None,
    }
}

/// A phone records which way up a photo was taken as a tag rather than turning the pixels. A
/// re-encoded file carries no tags, so the turn is made here or the photo comes out on its side.
fn decode_upright(bytes: &[u8]) -> Option<DynamicImage> {
    let mut decoder = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_decoder()
        .ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;

    picture.apply_orientation(orientation);

    Some(picture)
}

/// Lossy WebP through libwebp; the `image` crate only writes lossless, which is larger than the
/// JPEG it would replace.
fn encode_webp(picture: &DynamicImage) -> Option<Vec<u8>> {
    let (width, height) = (picture.width(), picture.height());

    let encoded = match picture.color().has_alpha() {
        true => webp::Encoder::from_rgba(picture.to_rgba8().as_raw(), width, height).encode(WEBP_QUALITY),
        false => webp::Encoder::from_rgb(picture.to_rgb8().as_raw(), width, height).encode(WEBP_QUALITY),
    };

    Some(encoded.to_vec())
}

fn encode_jpeg(picture: &DynamicImage) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);

    DynamicImage::ImageRgb8(picture.to_rgb8())
        .write_with_encoder(encoder)
        .ok()?;

    Some(bytes)
}

fn encode(picture: &DynamicImage, format: ImageFormat) -> Option<Vec<u8>> {
    let mut bytes = Cursor::new(Vec::new());

    picture.write_to(&mut bytes, format).ok()?;

    Some(bytes.into_inner())
}

/// The title a file arrives with: its name without the extension, or "Untitled".
fn title_from(client_name: &str) -> String {
    let stem = client_name
        .rsplit_once('.')
        .map_or(client_name, |(stem, _)| stem)
        .trim();
    let title: String = stem.chars().take(255).collect();

    match title.is_empty() {
        true => "Untitled".to_owned(),
        false => title,
    }
}

fn file_stem(title: &str) -> String {
    let slug: String = title.ascii().slug().chars().take(60).collect();

    match slug.trim_matches('-') {
        "" => "image".to_owned(),
        slug => slug.to_owned(),
    }
}

fn folder_slug(name: &str) -> String {
    match name.slug() {
        slug if slug.is_empty() => name.to_lowercase(),
        slug => slug,
    }
}

async fn sibling(owner_id: Option<u64>, parent_id: Option<u64>, name: &str) -> laravel::Result<Option<ImageFolder>> {
    let owner = match owner_id {
        Some(id) => ImageFolder::user_id.eq(id),
        None => ImageFolder::user_id.is_null(),
    };
    let parent = match parent_id {
        Some(id) => ImageFolder::parent_id.eq(id),
        None => ImageFolder::parent_id.is_null(),
    };

    ImageFolder::query()
        .filter(owner & parent & ImageFolder::slug.eq(folder_slug(name)))
        .first()
        .await
}

fn snapshot(image: &Image) -> serde_json::Value {
    json!({
        "title": image.title,
        "alt_text": image.alt_text,
        "image_folder_id": image.image_folder_id,
        "visibility": image.visibility,
        "visible_to_type": image.visible_to_type,
        "width": image.width,
        "height": image.height,
        "size": image.size,
    })
}
