//! Display currencies. The ledger is written in the default currency; every other currency is
//! a rate against it, used only to show amounts.

use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::models::{ActivityAction, ActivityLog, Currency, RATE_SCALE, SymbolPosition, User};

pub async fn active() -> laravel::Result<Vec<Currency>> {
    Currency::query()
        .filter(Currency::is_active.eq(true))
        .order_by(Currency::is_default.desc())
        .order_by(Currency::name)
        .get()
        .await
}

/// The code the ledger is kept in, and what a vendor is asked to charge in.
pub async fn default_code() -> laravel::Result<String> {
    Ok(Currency::query()
        .filter(Currency::is_default.eq(true))
        .first()
        .await?
        .map_or_else(|| "NGN".to_owned(), |currency| currency.code))
}

/// The viewer's currency as the frontend formats with it: the account's pick when it is still
/// switched on, otherwise the default. The default is stored as no pick at all, so a later
/// change of default carries the account along.
pub fn for_user(active: &[Currency], user: Option<&User>) -> Value {
    let picked = user
        .and_then(|user| user.currency_id)
        .and_then(|id| active.iter().find(|currency| currency.id == id));

    match picked.or_else(|| active.iter().find(|currency| currency.is_default)) {
        Some(currency) => to_prop(currency),
        None => fallback(),
    }
}

pub fn to_prop(currency: &Currency) -> Value {
    json!({
        "id": currency.id,
        "name": currency.name,
        "code": currency.code,
        "symbol": currency.symbol,
        "symbolPosition": currency.symbol_position,
        "rate": currency.rate,
    })
}

/// What an install with no currency rows reads amounts in, so a fresh clone looks the same
/// before and after it is seeded.
fn fallback() -> Value {
    json!({
        "id": null,
        "name": "Naira",
        "code": "NGN",
        "symbol": "₦",
        "symbolPosition": SymbolPosition::Before,
        "rate": RATE_SCALE,
    })
}

/// Point an account at a currency, or back at the default. A switched-off currency is refused.
pub async fn set_for_user(user: &mut User, currency: Option<&Currency>) -> laravel::Result<()> {
    if currency.is_some_and(|currency| !currency.is_active) {
        invalid!(currency_id => "That currency isn't available.");
    }

    let currency_id = currency
        .filter(|currency| !currency.is_default)
        .map(|currency| currency.id);

    update!(user { currency_id }).await?;

    Ok(())
}

/// Make this currency the one the ledger is read in, rebasing every rate so it becomes exactly
/// the scale and every other currency keeps its real value. The ledger's amounts are not
/// converted, which is why the screen asks first: this is for a site still being set up.
pub async fn make_default(admin: &User, currency: &Currency, request: &Request) -> laravel::Result<()> {
    let old = Currency::query().filter(Currency::is_default.eq(true)).first().await?;

    if old.as_ref().is_some_and(|old| old.id == currency.id) {
        return Ok(());
    }

    let base = u128::from(currency.rate.max(1));

    db::transaction(async |_| {
        for mut row in Currency::query().get().await? {
            let is_new_default = row.id == currency.id;
            let rate = if is_new_default {
                RATE_SCALE
            } else {
                (u128::from(row.rate) * u128::from(RATE_SCALE) / base).max(1) as u64
            };

            // A default nobody may pick would leave the site reading money in a hidden currency...
            let is_active = is_new_default || row.is_active;

            update!(row {
                rate,
                is_default: is_new_default,
                is_active,
            })
            .await?;
        }

        User::query()
            .filter(User::currency_id.eq(currency.id))
            .update()
            .currency_id(None::<u64>)
            .await?;

        Ok(())
    })
    .await?;

    let description = match old {
        Some(old) => format!("Changed the default currency from {} to {}.", old.code, currency.code),
        None => format!("Made {} the default currency.", currency.code),
    };

    ActivityLog::entry(ActivityAction::CurrencyDefault, description)
        .by(admin)
        .from(request)
        .on("currency", currency.id)
        .save()
        .await?;

    Ok(())
}

/// The default is never deleted: the ledger would have nothing to be read in.
pub async fn delete(admin: &User, currency: Currency, request: &Request) -> laravel::Result<()> {
    if currency.is_default {
        invalid!(currency => "The default currency can't be deleted. Make another currency the default first.");
    }

    let code = currency.code.clone();

    db::transaction(async |_| {
        User::query()
            .filter(User::currency_id.eq(currency.id))
            .update()
            .currency_id(None::<u64>)
            .await?;
        currency.delete().await?;

        Ok(())
    })
    .await?;

    ActivityLog::entry(ActivityAction::CurrencyDelete, format!("Deleted the currency {code}."))
        .by(admin)
        .from(request)
        .save()
        .await?;

    Ok(())
}

/// Parse a rate typed as a decimal ("0.00065") into whole hundred-millionths, refusing anything
/// finer than the scale can hold rather than rounding it silently.
pub fn parse_rate(input: &str) -> Option<u64> {
    let input = input.trim();
    let (whole, fraction) = input.split_once('.').unwrap_or((input, ""));

    if whole.is_empty() && fraction.is_empty()
        || fraction.len() > 8
        || !whole.chars().chain(fraction.chars()).all(|c| c.is_ascii_digit())
    {
        return None;
    }

    let whole: u64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let fraction: u64 = format!("{fraction:0<8}").parse().ok()?;
    let rate = whole.checked_mul(RATE_SCALE)?.checked_add(fraction)?;

    (rate > 0).then_some(rate)
}

pub fn format_rate(rate: u64) -> String {
    let fraction = format!("{:08}", rate % RATE_SCALE);
    let fraction = fraction.trim_end_matches('0');

    if fraction.is_empty() {
        (rate / RATE_SCALE).to_string()
    } else {
        format!("{}.{fraction}", rate / RATE_SCALE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_round_trip_through_text() {
        assert_eq!(parse_rate("1"), Some(RATE_SCALE));
        assert_eq!(parse_rate("0.00065"), Some(65_000));
        assert_eq!(parse_rate(".5"), Some(50_000_000));
        assert_eq!(parse_rate("0.000000001"), None);
        assert_eq!(parse_rate("0"), None);
        assert_eq!(parse_rate("abc"), None);
        assert_eq!(format_rate(65_000), "0.00065");
        assert_eq!(format_rate(2 * RATE_SCALE), "2");
    }
}
