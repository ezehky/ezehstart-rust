use laravel::prelude::*;

use crate::actions::video_library;
use crate::http::handlers::library::videos;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct MoveForm {
    #[validate(required, min_items(1), max_items(200))]
    ids: Vec<u64>,
    /// None is the library root.
    folder_id: Option<u64>,
}

/// Refile a selection. A video is only moved where its own library shows the folder.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<MoveForm>().await?;
    let folder = videos::browsable_folder(&user, form.folder_id).await?;
    let selected = videos::manageable(&user, &form.ids).await?;
    let count = selected.len();

    let moved = video_library::move_videos(&user, selected, folder.as_ref(), &request).await?;
    let destination = folder.map_or("the library root".to_owned(), |folder| folder.name);

    let status = match moved == count {
        true => format!("{moved} video(s) moved to {destination}."),
        false => format!(
            "{moved} video(s) moved to {destination}. {} stayed put: that folder isn't in their library.",
            count - moved
        ),
    };

    Ok(Redirect::back().with("status", status))
}
