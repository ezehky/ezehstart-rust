use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{ActivityAction, ActivityLog, User, UserProfile};

#[laravel::input]
#[validate(authenticated)]
pub struct EditProfile {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(max_length(20))]
    phone_number: Option<String>,
    #[validate(one_of(["male", "female", "other"]))]
    gender: Option<String>,
    #[validate(max_length(255))]
    city: Option<String>,
    #[validate(max_length(255))]
    work: Option<String>,
    #[validate(max_length(2000))]
    bio: Option<String>,
}

pub async fn edit(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let profile = user.profile().first().await?;

    Ok(inertia::render("account/Profile", props! { profile }))
}

pub async fn update(Authenticated(mut user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<EditProfile>().await?;
    let original = json!({ "name": user.name, "phone_number": user.phone_number });

    update!(user {
        name: &form.name,
        phone_number: form.phone_number.clone(),
    })
    .await?;

    match user.profile().first().await? {
        Some(mut profile) => {
            update!(profile {
                gender: form.gender.clone(),
                city: form.city.clone(),
                work: form.work.clone(),
                bio: form.bio.clone(),
            })
            .await?;
        }
        None => {
            create!(UserProfile {
                user_id: user.id,
                gender: form.gender.clone(),
                city: form.city.clone(),
                work: form.work.clone(),
                bio: form.bio.clone(),
            })
            .await?;
        }
    }

    ActivityLog::entry(ActivityAction::ProfileUpdate, "Updated their profile.")
        .by(&user)
        .changes(
            original,
            json!({ "name": user.name, "phone_number": user.phone_number }),
        )
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Profile saved."))
}
