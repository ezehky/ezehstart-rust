use laravel::prelude::*;

use crate::actions::image_library;
use crate::http::handlers::library::images;
use crate::models::User;

#[laravel::input]
#[validate(authenticated)]
pub struct MoveForm {
    #[validate(required, min_items(1), max_items(200))]
    ids: Vec<u64>,
    /// None is the library root.
    folder_id: Option<u64>,
}

/// Refile a selection. An image is only moved where its own library shows the folder.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<MoveForm>().await?;
    let folder = images::browsable_folder(&user, form.folder_id).await?;
    let images = images::manageable(&user, &form.ids).await?;
    let selected = images.len();

    let moved = image_library::move_images(&user, images, folder.as_ref(), &request).await?;
    let destination = folder.map_or("the library root".to_owned(), |folder| folder.name);

    let status = match moved == selected {
        true => format!("{moved} image(s) moved to {destination}."),
        false => format!(
            "{moved} image(s) moved to {destination}. {} stayed put: that folder isn't in their library.",
            selected - moved
        ),
    };

    Ok(Redirect::back().with("status", status))
}
