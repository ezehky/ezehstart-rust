use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::ledger;
use crate::models::{TransactionType, User, UserType};

#[laravel::input]
#[validate(authenticated)]
pub struct AdjustmentForm {
    #[validate(required, exists(User::id))]
    user_id: u64,
    transaction_type: TransactionType,
    #[validate(required, max_length(20))]
    amount: String,
    #[validate(required, max_length(255))]
    reason: String,
}

/// Only a member has a balance; an adjustment on an admin or a deleted account is refused.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<AdjustmentForm>().await?;
    let member = User::find_or_fail(form.user_id).await?;

    if member.user_type != UserType::User || member.deleted_at.is_some() {
        invalid!(user_id => "Adjustments are for live member accounts.");
    }

    let Some(amount) = ledger::parse_amount(&form.amount) else {
        invalid!(amount => "Enter an amount above zero, with at most two decimal places.");
    };

    let transaction = ledger::adjust(
        &admin,
        &member,
        form.transaction_type,
        amount,
        form.reason.trim(),
        &request,
    )
    .await?;

    Ok(Redirect::back().with("status", format!("Recorded adjustment {}.", transaction.reference)))
}
