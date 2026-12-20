use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{ActivityAction, ActivityLog, Country, Region, User, UserProfile};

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
    country_id: Option<u64>,
    region_id: Option<u64>,
}

/// The country whose regions the picker should list: the one just picked, else the saved one.
#[laravel::query]
pub struct RegionsOf {
    country: Option<u64>,
}

pub async fn edit(
    Authenticated(user): Authenticated<User>,
    Query(regions_of): Query<RegionsOf>,
) -> laravel::Result<Page> {
    let profile = user.profile().first().await?;
    let country = regions_of
        .country
        .or_else(|| profile.as_ref().and_then(|profile| profile.country_id));

    let countries: Vec<Value> = Country::query()
        .filter(Country::active())
        .order_by(Country::name)
        .get()
        .await?
        .iter()
        .map(|country| json!({ "id": country.id, "label": country.label() }))
        .collect();
    let regions = match country {
        Some(country) => regions_in(country).await?,
        None => Vec::new(),
    };

    Ok(inertia::render(
        "account/Profile",
        props! { profile, countries, regions },
    ))
}

async fn regions_in(country_id: u64) -> laravel::Result<Vec<Value>> {
    Ok(Region::query()
        .filter(Region::country_id.eq(country_id) & Region::active())
        .order_by(Region::name)
        .get()
        .await?
        .into_iter()
        .map(|region| json!({ "id": region.id, "name": region.name }))
        .collect())
}

pub async fn update(Authenticated(mut user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<EditProfile>().await?;

    if let Some(country_id) = form.country_id
        && !Country::query()
            .filter(Country::id.eq(country_id) & Country::active())
            .exists()
            .await?
    {
        invalid!(country_id => "Pick a country from the list.");
    }
    // A region only means something inside the country it belongs to...
    if let Some(region_id) = form.region_id
        && !Region::query()
            .filter(Region::id.eq(region_id) & Region::country_id.eq(form.country_id.unwrap_or(0)) & Region::active())
            .exists()
            .await?
    {
        invalid!(region_id => "Pick a state or region in the country you chose.");
    }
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
                country_id: form.country_id,
                region_id: form.region_id,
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
                country_id: form.country_id,
                region_id: form.region_id,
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
