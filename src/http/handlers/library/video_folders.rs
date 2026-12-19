use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::video_library::{self, FolderSettings};
use crate::http::handlers::library::videos;
use crate::models::{MediaVisibility, User, UserType, VideoFolder};

#[laravel::input]
#[validate(authenticated)]
pub struct FolderForm {
    #[validate(required, max_length(100))]
    name: String,
    parent_id: Option<u64>,
    /// A folder owned by the site rather than the administrator making it.
    #[serde(default)]
    shared: bool,
    #[serde(default)]
    visibility: MediaVisibility,
    #[validate(required_if(visibility, "type"))]
    visible_to_type: Option<UserType>,
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<FolderForm>().await?;
    let parent = videos::browsable_folder(&user, form.parent_id).await?;
    let shared = form.shared && user.is_admin();

    // A tree has one owner, or a folder could sit under one nobody who owns it can see...
    if let Some(parent) = &parent
        && parent.is_shared() != shared
    {
        invalid!(parent_id => match shared {
            true => "A shared folder can only go inside another shared folder.",
            false => "Your own folders can't go inside a shared folder.",
        });
    }

    let created = video_library::create_folder(
        &user,
        FolderSettings {
            name: &form.name,
            parent: parent.as_ref(),
            shared,
            visibility: form.visibility,
            audience: form.visible_to_type,
        },
        &request,
    )
    .await?;

    match created {
        Ok(folder) => Ok(Redirect::to(format!(
            "{}/videos?folder={}",
            user.user_type.dashboard_path(),
            folder.id
        ))
        .with("status", "Folder created.")),
        Err(reason) => invalid!(name => reason),
    }
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut video_folder: VideoFolder,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(is_manageable(&video_folder, &user), 404)?;

    let form = request.validate::<FolderForm>().await?;
    let saved = video_library::update_folder(
        &user,
        &mut video_folder,
        &form.name,
        form.visibility,
        form.visible_to_type,
        &request,
    )
    .await?;

    match saved {
        Ok(()) => Ok(Redirect::back().with("status", "Folder saved.")),
        Err(reason) => invalid!(name => reason),
    }
}

/// Its videos go back to the root and its subfolders move up; nothing inside is deleted.
pub async fn destroy(
    Authenticated(user): Authenticated<User>,
    video_folder: VideoFolder,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(is_manageable(&video_folder, &user), 404)?;

    video_library::delete_folder(&user, video_folder, &request).await?;

    Ok(Redirect::to(format!("{}/videos", user.user_type.dashboard_path()))
        .with("status", "Folder deleted. Its videos moved to the library root."))
}

fn is_manageable(folder: &VideoFolder, user: &User) -> bool {
    user.is_admin() || folder.user_id == Some(user.id)
}
