use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::subaccounts;
use crate::models::PaymentVendor;

#[laravel::query]
pub struct BankQuery {
    vendor: String,
}

/// The vendor's banks for the subaccount form, asked for whenever the provider changes. Bank
/// codes are each vendor's own, so a bank picked for one means nothing to the next.
pub async fn index(Query(query): Query<BankQuery>) -> laravel::Result<Json<Value>> {
    let vendor = PaymentVendor::from_key(&query.vendor).or_abort(404)?;

    Ok(Json(match subaccounts::banks(vendor).await? {
        Ok(banks) => json!({ "banks": banks, "error": null }),
        Err(reason) => json!({ "banks": [], "error": reason }),
    }))
}
