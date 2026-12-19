use laravel::prelude::*;

use crate::actions::ledger;
use crate::models::{Transaction, TransactionStatus, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SettlementForm {
    status: TransactionStatus,
    #[validate(max_length(500))]
    note: Option<String>,
}

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    transaction: Transaction,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<SettlementForm>().await?;
    let settled = ledger::settle(&admin, &transaction, form.status, form.note.as_deref(), &request).await?;

    Ok(Redirect::back().with(
        "status",
        format!(
            "Transaction {} is now {}.",
            settled.reference,
            settled.status.label().to_lowercase()
        ),
    ))
}
