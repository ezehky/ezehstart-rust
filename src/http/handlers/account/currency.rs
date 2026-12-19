use laravel::prelude::*;

use crate::actions::currencies;
use crate::models::{Currency, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CurrencyForm {
    #[validate(exists(Currency::id))]
    currency_id: Option<u64>,
}

/// The display currency only: amounts stay recorded in the default, whatever is picked here.
pub async fn update(Authenticated(mut user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<CurrencyForm>().await?;
    let currency = match form.currency_id {
        Some(id) => Some(Currency::find_or_fail(id).await?),
        None => None,
    };

    currencies::set_for_user(&mut user, currency.as_ref()).await?;

    Ok(Redirect::back().with("status", "Your display currency has been saved."))
}
