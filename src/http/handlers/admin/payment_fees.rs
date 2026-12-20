use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::ledger;
use crate::http::handlers::admin::payments::format_percent;
use crate::models::{ActivityAction, ActivityLog, FeeTerms, PaymentVendor, SiteConfig, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FeeForm {
    #[validate(max_length(10))]
    percent: Option<String>,
    #[validate(max_length(20))]
    flat: Option<String>,
    #[validate(max_length(20))]
    cap: Option<String>,
}

/// A vendor's processing fee. Logged with both sides: a fee is money taken from customers, and
/// who changed it and from what is the first question anybody asks.
pub async fn update(
    Authenticated(admin): Authenticated<User>,
    Params(vendor): Params<String>,
    request: Request,
) -> laravel::Result<Redirect> {
    let vendor = PaymentVendor::from_key(&vendor).or_abort(404)?;
    let form = request.validate::<FeeForm>().await?;

    let Some(percent_bps) = percent(form.percent.as_deref()) else {
        invalid!(percent => "Enter a percentage from 0 to 100, with at most two decimal places.");
    };
    let Some(flat) = money_or_zero(form.flat.as_deref()) else {
        invalid!(flat => "Enter an amount, with at most two decimal places.");
    };
    let Some(cap) = money_or_zero(form.cap.as_deref()) else {
        invalid!(cap => "Enter an amount, with at most two decimal places.");
    };

    let terms = FeeTerms { percent_bps, flat, cap };
    let mut config = SiteConfig::load().await?;
    let before = config.payments.fees.get(vendor.key()).copied().unwrap_or_default();

    // Saving the same terms again isn't a change, and not a log line...
    if before == terms {
        return Ok(Redirect::back().with("status", "Nothing changed."));
    }

    config.payments.fees.insert(vendor.key().to_owned(), terms);
    config.save().await?;

    ActivityLog::entry(
        ActivityAction::PaymentFeeUpdate,
        format!("Updated the {} processing fee.", vendor.label()),
    )
    .by(&admin)
    .changes(describe(before), describe(terms))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", format!("The {} fee has been saved.", vendor.label())))
}

fn describe(terms: FeeTerms) -> serde_json::Value {
    json!({
        "percent": format_percent(terms.percent_bps),
        "flat": ledger::money(terms.flat as i64),
        "cap": ledger::money(terms.cap as i64),
    })
}

fn blank(input: Option<&str>) -> Option<&str> {
    input.map(str::trim).filter(|input| !input.is_empty())
}

fn money_or_zero(input: Option<&str>) -> Option<u64> {
    match blank(input) {
        None => Some(0),
        Some(input)
            if input
                .trim_start_matches('0')
                .trim_start_matches('.')
                .trim_matches('0')
                .is_empty() =>
        {
            Some(0)
        }
        Some(input) => ledger::parse_amount(input),
    }
}

/// Hundredths of a percent, so "1.5" is 150.
pub(crate) fn percent(input: Option<&str>) -> Option<u32> {
    let Some(input) = blank(input) else {
        return Some(0);
    };
    let (whole, fraction) = input.split_once('.').unwrap_or((input, ""));

    if fraction.len() > 2 || !whole.chars().chain(fraction.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }

    let whole: u32 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
    let bps = whole.checked_mul(100)? + format!("{fraction:0<2}").parse::<u32>().ok()?;

    (bps <= 10_000).then_some(bps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fee_inputs_parse() {
        assert_eq!(percent(Some("1.5")), Some(150));
        assert_eq!(percent(Some("")), Some(0));
        assert_eq!(percent(Some("100.01")), None);
        assert_eq!(money_or_zero(Some("0.00")), Some(0));
        assert_eq!(money_or_zero(Some("100")), Some(10_000));
        assert_eq!(format_percent(150), "1.5");
        assert_eq!(format_percent(125), "1.25");
    }
}
