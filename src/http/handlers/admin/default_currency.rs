use laravel::prelude::*;

use crate::actions::currencies;
use crate::models::{Currency, User};

#[laravel::input]
#[validate(authenticated)]
pub struct DefaultCurrencyForm {
    #[validate(required, exists(Currency::id))]
    currency_id: u64,
}

pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<DefaultCurrencyForm>().await?;
    let currency = Currency::find_or_fail(form.currency_id).await?;

    currencies::make_default(&admin, &currency, &request).await?;

    Ok(Redirect::back().with("status", format!("{} is now the default currency.", currency.code)))
}
