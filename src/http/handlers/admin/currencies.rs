use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::currencies;
use crate::models::{ActivityAction, ActivityLog, Currency, RATE_SCALE, SymbolPosition, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CurrencyForm {
    #[validate(required, max_length(60))]
    name: String,
    #[validate(required, regex(r"\A[A-Za-z]{3}\z"))]
    code: String,
    #[validate(required, max_length(10))]
    symbol: String,
    #[serde(default)]
    symbol_position: SymbolPosition,
    #[validate(required, max_length(30))]
    rate: String,
    #[serde(default)]
    is_active: bool,
}

pub async fn index() -> laravel::Result<Page> {
    let currencies: Vec<Value> = Currency::query()
        .order_by(Currency::is_default.desc())
        .order_by(Currency::name)
        .get()
        .await?
        .iter()
        .map(row)
        .collect();

    Ok(inertia::render("admin/Currencies", props! { currencies }))
}

pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<CurrencyForm>().await?;
    let code = checked_code(&form.code, None).await?;
    let rate = checked_rate(&form.rate)?;

    let currency = create!(Currency {
        name: form.name.trim(),
        code,
        symbol: form.symbol.trim(),
        symbol_position: form.symbol_position,
        rate,
        is_active: form.is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::CurrencyCreate,
        format!("Added the currency {}.", currency.code),
    )
    .by(&admin)
    .on("currency", currency.id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The currency has been saved."))
}

/// The default's rate is the scale by definition and it can't be switched off; both change
/// only by making another currency the default.
pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut currency: Currency,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<CurrencyForm>().await?;
    let code = checked_code(&form.code, Some(currency.id)).await?;
    let rate = if currency.is_default {
        RATE_SCALE
    } else {
        checked_rate(&form.rate)?
    };
    let is_active = currency.is_default || form.is_active;
    let original = row(&currency);

    update!(currency {
        name: form.name.trim(),
        code,
        symbol: form.symbol.trim(),
        symbol_position: form.symbol_position,
        rate,
        is_active,
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::CurrencyUpdate,
        format!("Updated the currency {}.", currency.code),
    )
    .by(&admin)
    .on("currency", currency.id)
    .changes(original, row(&currency))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "The currency has been saved."))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    currency: Currency,
    request: Request,
) -> laravel::Result<Redirect> {
    currencies::delete(&admin, currency, &request).await?;

    Ok(Redirect::back().with("status", "The currency has been deleted."))
}

fn row(currency: &Currency) -> Value {
    json!({
        "id": currency.id,
        "name": currency.name,
        "code": currency.code,
        "symbol": currency.symbol,
        "symbol_position": currency.symbol_position,
        "rate": currencies::format_rate(currency.rate),
        "is_default": currency.is_default,
        "is_active": currency.is_active,
    })
}

async fn checked_code(code: &str, ignore: Option<u64>) -> laravel::Result<String> {
    let code = code.trim().to_uppercase();
    let mut taken = Currency::query().filter(Currency::code.eq(&code));
    if let Some(id) = ignore {
        taken = taken.filter(Currency::id.ne(id));
    }

    if taken.exists().await? {
        invalid!(code => "There is already a currency with this code.");
    }

    Ok(code)
}

fn checked_rate(rate: &str) -> laravel::Result<u64> {
    match currencies::parse_rate(rate) {
        Some(rate) => Ok(rate),
        None => invalid!(rate => "Enter the rate as a number above zero, with at most eight decimal places."),
    }
}
