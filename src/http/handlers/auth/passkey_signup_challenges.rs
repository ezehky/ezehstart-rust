use laravel::prelude::*;
use serde_json::Value;

use crate::actions::{captcha, passkeys};
use crate::http::handlers::auth::passkey_registrations::ensure_open;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignupDetails {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[serde(default)]
    #[validate(accepted.message("Please accept our policies to create an account."))]
    agreed_to_terms: bool,
    #[serde(default)]
    captcha: Option<String>,
}

/// The challenge for a new account's key, once its details check out. The captcha is spent
/// here: the device's answer can't carry a second token, and the challenge it has to sign only
/// exists once this step has passed.
pub async fn store(session: Session, request: Request) -> laravel::Result<Json<Value>> {
    ensure_open().await?;
    let form = request.validate::<SignupDetails>().await?;
    captcha::check(form.captcha.as_deref(), &request).await?;

    Ok(Json(passkeys::signup_options(&form.name, &form.email, &session).await?))
}
