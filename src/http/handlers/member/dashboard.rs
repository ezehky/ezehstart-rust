use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::User;

pub async fn show(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let has_profile = user.profile().exists().await?;

    Ok(inertia::render(
        "member/Dashboard",
        props! {
            checklist => json!([
                { "key": "verify-email", "label": "Verify your email address", "done": user.has_verified_email() },
                { "key": "complete-profile", "label": "Complete your profile", "done": has_profile },
            ]),
        },
    ))
}
