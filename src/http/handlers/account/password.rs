use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Page};
use laravel::prelude::*;

use crate::actions::passwords;
use crate::models::{ActivityAction, ActivityLog, User};

#[laravel::input]
#[validate(authenticated)]
pub struct UpdatePassword {
    #[validate(required, current_password)]
    current_password: Password,
    #[validate(required, password, confirmed)]
    password: Password,
}

pub async fn edit() -> Page {
    inertia::render("account/Security", ())
}

/// Changing the password also signs every other session out, including any an attacker holds.
pub async fn update(
    auth: Auth<User>,
    Authenticated(user): Authenticated<User>,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<UpdatePassword>().await?;

    passwords::ensure_unused(&user, &form.password).await?;
    passwords::remember_current(&user).await?;
    auth.update_password(&form.password).await?;

    ActivityLog::entry(ActivityAction::PasswordUpdate, "Changed their password.")
        .by(&user)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Password updated. Your other sessions have been signed out."))
}
