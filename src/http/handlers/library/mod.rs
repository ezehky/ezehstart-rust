//! The image library, the same screens in both workspaces: the rows decide what each account sees,
//! so nothing here is workspace-specific except the gate in front of the admin routes.

pub mod image_crops;
pub mod image_folders;
pub mod image_moves;
pub mod images;

use laravel::db::Builder;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::image_library;
use crate::models::{GateAccess, Image, ImageFolder, MediaVisibility, SiteConfig, User, UserType};

pub const GATE: &str = "content.image-library";
const PER_PAGE: u64 = 24;

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    folder: Option<u64>,
    sort: Option<String>,
}

#[derive(Serialize)]
struct ImageSummary {
    id: u64,
    title: String,
    alt_text: Option<String>,
    url: String,
    preview_url: String,
    mime_type: String,
    size: u64,
    width: Option<u32>,
    height: Option<u32>,
    image_folder_id: Option<u64>,
    visibility: MediaVisibility,
    visible_to_type: Option<UserType>,
    can_crop: bool,
    created_at: laravel::time::Timestamp,
}

/// The library screen. `owner` is one account's library, opened by an administrator from the
/// member's page; `None` is the viewer's own library, or the site's for an administrator.
pub async fn page(viewer: &User, owner: Option<&User>, filters: Filters) -> laravel::Result<Page> {
    let folders = ImageFolder::query()
        .filter(ImageFolder::browsable_by(viewer, owner))
        .order_by(ImageFolder::name)
        .get()
        .await?;
    let current = filters
        .folder
        .and_then(|id| folders.iter().find(|folder| folder.id == id).cloned());

    let page = listing(viewer, owner, current.as_ref(), &filters)
        .paginate(PER_PAGE)
        .await?
        .with_query_string();

    let mut urls = Vec::with_capacity(page.items().len());

    for image in page.items() {
        urls.push((image.url().await?, image.preview_url().await?));
    }

    let mut urls = urls.into_iter();
    let images = page.map(|image| {
        let (url, preview_url) = urls.next().unwrap_or_default();

        ImageSummary {
            can_crop: image.can_crop(),
            id: image.id,
            title: image.title,
            alt_text: image.alt_text,
            url,
            preview_url,
            mime_type: image.mime_type,
            size: image.size,
            width: image.width,
            height: image.height,
            image_folder_id: image.image_folder_id,
            visibility: image.visibility,
            visible_to_type: image.visible_to_type,
            created_at: image.created_at,
        }
    });

    let options = image_library::folder_options(viewer, owner).await?;
    let folder_list: Vec<_> = options
        .iter()
        .filter_map(|(id, label)| {
            let folder = folders.iter().find(|folder| folder.id == *id)?;

            Some(json!({
                "id": folder.id,
                "label": label,
                "name": folder.name,
                "parent_id": folder.parent_id,
                "shared": folder.is_shared(),
                "visibility": folder.visibility,
                "visible_to_type": folder.visible_to_type,
            }))
        })
        .collect();

    let uploads = SiteConfig::load().await?.uploads;
    let can = |access| async move {
        match viewer.is_admin() {
            true => viewer.can_access(GATE, access).await,
            false => Ok(true),
        }
    };

    Ok(inertia::render(
        "library/Images",
        props! {
            images,
            folders => folder_list,
            current => current.map(|folder| folder.id),
            filters,
            owner => owner.map(|owner| json!({ "id": owner.id, "name": owner.name })),
            remaining => image_library::remaining_for(viewer).await?,
            maxSize => uploads.max_image_kilobytes(),
            base => viewer.user_type.dashboard_path(),
            abilities => json!({
                "upload": owner.is_none() && can(GateAccess::Create).await?,
                "import": owner.is_none() && viewer.is_admin() && can(GateAccess::Create).await?,
                "modify": can(GateAccess::Modify).await?,
                "delete": can(GateAccess::Full).await?,
            }),
        },
    ))
}

/// The images this account may manage out of a list of ids it sent. Anything else is dropped
/// silently: an id the grid never showed is not one to report on.
pub async fn manageable(user: &User, ids: &[u64]) -> laravel::Result<Vec<Image>> {
    let images = Image::query().filter(Image::id.is_in(ids.to_vec())).get().await?;

    Ok(images
        .into_iter()
        .filter(|image| image.is_manageable_by(user))
        .collect())
}

/// A folder this account may file into or under, or a 404: one it can't browse doesn't exist for it.
pub async fn browsable_folder(user: &User, id: Option<u64>) -> laravel::Result<Option<ImageFolder>> {
    let Some(id) = id else {
        return Ok(None);
    };

    let folder = ImageFolder::query()
        .filter(ImageFolder::id.eq(id) & ImageFolder::browsable_by(user, None))
        .first()
        .await?;

    Ok(Some(folder.or_abort(404)?))
}

fn listing(viewer: &User, owner: Option<&User>, folder: Option<&ImageFolder>, filters: &Filters) -> Builder<Image> {
    let mut query = Image::query().filter(Image::visible_to(viewer, owner));

    if let Some(folder) = folder {
        query = query.filter(Image::image_folder_id.eq(folder.id));
    }

    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(Image::title.contains(search));
    }

    // An order nobody offered falls through to newest, so a hand-typed sort can't leave the grid unordered...
    match filters.sort.as_deref() {
        Some("oldest") => query.order_by(Image::created_at).order_by(Image::id),
        Some("name") => query.order_by(Image::title).order_by(Image::id),
        Some("largest") => query.order_by(Image::size.desc()).order_by(Image::id.desc()),
        _ => query.order_by(Image::created_at.desc()).order_by(Image::id.desc()),
    }
}
