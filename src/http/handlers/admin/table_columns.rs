use laravel::model::update;
use laravel::prelude::*;

use crate::models::{Preferences, User};

#[laravel::input]
#[validate(authenticated)]
pub struct HiddenColumns {
    #[serde(default)]
    #[validate(max_items(30), each(max_length(50)))]
    hidden: Vec<String>,
}

/// Which columns this account hides on one listing. Its own preference, so no gate: the
/// listing's route already decides whether it may see the rows at all.
pub async fn update(
    Authenticated(mut user): Authenticated<User>,
    Params(table): Params<String>,
    Valid(form): Valid<HiddenColumns>,
) -> laravel::Result<Redirect> {
    laravel::abort_if(table.len() > 50, 404)?;

    let mut preferences: Preferences = user.preferences.as_ref().map(|json| json.0.clone()).unwrap_or_default();

    match form.hidden.is_empty() {
        true => preferences.hidden_columns.remove(&table),
        false => preferences.hidden_columns.insert(table, form.hidden),
    };

    update!(user { preferences }).await?;

    Ok(Redirect::back())
}
