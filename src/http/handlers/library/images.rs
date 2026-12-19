use laravel::http::UploadedFile;
use laravel::inertia::{self, Page};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::image_library::{self, FolderSettings, ImageChanges, Placement, Stored};
use crate::http::handlers::library::{self, Filters};
use crate::models::{Image, MediaVisibility, User, UserType};

/// One batch of an upload: ten files at most, because the browser sends a long upload in turns
/// rather than one request that would outlive its time limit.
#[laravel::input]
#[validate(authenticated)]
pub struct UploadForm {
    #[validate(required, min_items(1), max_items(10))]
    files: Vec<UploadedFile>,
    /// For a folder import, where each file sat on disk, in the order the files were sent.
    #[serde(default)]
    #[validate(max_items(10))]
    paths: Vec<String>,
    folder_id: Option<u64>,
    #[serde(default)]
    visibility: MediaVisibility,
    #[validate(required_if(visibility, "type"))]
    visible_to_type: Option<UserType>,
    /// Folders an import creates belong to the site rather than to the administrator.
    #[serde(default)]
    shared: bool,
}

#[laravel::input]
#[validate(authenticated)]
pub struct ImageForm {
    #[validate(required, max_length(255))]
    title: String,
    #[validate(max_length(500))]
    alt_text: Option<String>,
    image_folder_id: Option<u64>,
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

pub async fn index(Authenticated(user): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    library::page(&user, None, filters).await
}

/// Store a batch and report what became of it in the flash, so the browser can add up a long
/// upload across its batches and open the folder an import brought in.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<UploadForm>().await?;

    // Folder import rebuilds a tree of folders, which is how the site's media arrives, not a member's...
    laravel::abort_if(!form.paths.is_empty() && !user.is_admin(), 403)?;

    let parent = library::browsable_folder(&user, form.folder_id).await?;
    let settings = FolderSettings {
        name: "",
        parent: parent.as_ref(),
        shared: form.shared,
        visibility: form.visibility,
        audience: form.visible_to_type,
    };

    let (mut stored, mut skipped, mut rejected) = (Vec::new(), 0, 0);
    let mut top_folders = Vec::new();

    for (index, file) in form.files.iter().enumerate() {
        let segments = folder_segments(form.paths.get(index).map(String::as_str));
        let folder = match segments.as_slice() {
            [] => parent.clone(),
            [first, rest @ ..] => {
                let top = image_library::folder_for_path(&user, &[*first], parent.clone(), &settings, &request).await?;
                top_folders.extend(top.as_ref().map(|top| top.id));

                image_library::folder_for_path(&user, rest, top, &settings, &request).await?
            }
        };

        let placement = Placement {
            folder: folder.as_ref(),
            visibility: form.visibility,
            audience: form.visible_to_type,
        };

        match image_library::store(&user, file, &placement, &request).await? {
            Stored::Image(image) => stored.push(image.id),
            Stored::QuotaFull => skipped += 1,
            Stored::Rejected => rejected += 1,
        }
    }

    top_folders.sort_unstable();
    top_folders.dedup();

    inertia::flash(
        "upload",
        json!({ "stored": stored, "skipped": skipped, "rejected": rejected, "folders": top_folders }),
    )?;

    Ok(Redirect::back())
}

/// The title, description, folder and audience change; the stored path never does.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut image: Image,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(image.is_manageable_by(&user), 404)?;

    let form = request.validate::<ImageForm>().await?;
    let owner: User = image.user().first_or_fail().await?;
    let folder = library::browsable_folder(&user, form.image_folder_id).await?;

    if let Some(folder) = &folder
        && !folder.accepts(&owner).await?
    {
        invalid!(image_folder_id => "That folder isn't in this image's library.");
    }

    image_library::update(
        &user,
        &mut image,
        ImageChanges {
            title: &form.title,
            alt_text: form.alt_text.as_deref(),
            folder: folder.as_ref(),
            visibility: form.visibility,
            audience: form.visible_to_type,
        },
        &request,
    )
    .await?;

    Ok(Redirect::back().with("status", "Image saved. Its address hasn't changed."))
}

/// Delete a selection. An image something is using stays, and the message says which.
pub async fn destroy(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<Selection>().await?;
    let images = library::manageable(&user, &form.ids).await?;
    let (mut deleted, mut refused) = (0, Vec::new());

    for image in images {
        match image_library::delete(&user, image, &request).await? {
            Ok(()) => deleted += 1,
            Err(reason) => refused.push(reason),
        }
    }

    let status = match refused.is_empty() {
        true => format!("{deleted} image(s) deleted."),
        false => format!("{deleted} image(s) deleted. {}", refused.join(" ")),
    };

    Ok(Redirect::back().with("status", status))
}

/// The folders above a file on somebody's computer: `Holiday/Beach/sea.jpg` gives Holiday, Beach.
fn folder_segments(path: Option<&str>) -> Vec<&str> {
    let Some(path) = path else {
        return Vec::new();
    };

    let mut segments: Vec<&str> = path
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|segment| !segment.is_empty() && *segment != "." && *segment != "..")
        .collect();

    segments.pop();
    segments.truncate(10);
    segments.retain(|segment| segment.chars().count() <= 255);

    segments
}

#[cfg(test)]
mod tests {
    use super::folder_segments;

    #[test]
    fn a_path_becomes_the_folders_above_the_file() {
        assert_eq!(folder_segments(Some("Holiday/Beach/sea.jpg")), ["Holiday", "Beach"]);
        assert_eq!(folder_segments(Some("../a/./b.png")), ["a"]);
        assert!(folder_segments(Some("loose.png")).is_empty());
        assert!(folder_segments(None).is_empty());
    }
}
