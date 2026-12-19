use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::image_library::{self, CropBox};
use crate::models::{Image, User};

/// The box as fractions of the picture, the way the crop panel draws it.
#[laravel::input]
#[validate(authenticated)]
pub struct CropForm {
    #[validate(required, between(0, 1))]
    x: f64,
    #[validate(required, between(0, 1))]
    y: f64,
    #[validate(required, between(0, 1))]
    width: f64,
    #[validate(required, between(0, 1))]
    height: f64,
}

/// Cut the file in place, so its address, and every page already using it, stays put.
pub async fn update(
    Authenticated(user): Authenticated<User>,
    mut image: Image,
    request: Request,
) -> laravel::Result<Redirect> {
    laravel::abort_unless(image.is_manageable_by(&user), 404)?;

    let form = request.validate::<CropForm>().await?;

    if !image.can_crop() {
        invalid!(width => "Only JPEG, PNG and WebP images can be cropped.");
    }

    let area = CropBox {
        x: form.x,
        y: form.y,
        width: form.width,
        height: form.height,
    };

    if !image_library::crop(&user, &mut image, area, &request).await? {
        invalid!(width => "That crop could not be made. Try a larger box.");
    }

    Ok(Redirect::back().with("status", "Image cropped. Its address hasn't changed."))
}
