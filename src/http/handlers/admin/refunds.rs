use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::{ledger, refunds};
use crate::models::{Transaction, User};

#[laravel::input]
#[validate(authenticated)]
pub struct RefundForm {
    #[validate(required, max_length(20))]
    amount: String,
    #[validate(required, max_length(255))]
    reason: String,
}

/// Partial or full. Sent through the vendor that took the money, or recorded by hand for a
/// bank transfer.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    transaction: Transaction,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<RefundForm>().await?;
    let Some(amount) = ledger::parse_amount(&form.amount) else {
        invalid!(amount => "Enter an amount above zero, with at most two decimal places.");
    };

    match refunds::refund(&admin, &transaction, amount, form.reason.trim(), &request).await? {
        Ok(refund) => Ok(Redirect::back().with(
            "status",
            format!(
                "Refund {} is {}.",
                refund.reference,
                refund.status.label().to_lowercase()
            ),
        )),
        Err(reason) => invalid!(amount => reason),
    }
}
