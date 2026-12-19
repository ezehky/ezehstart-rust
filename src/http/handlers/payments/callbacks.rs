use laravel::prelude::*;

use crate::actions::payments;
use crate::models::{PaymentVendor, Transaction, TransactionGateway, TransactionStatus, User};

const STATEMENT: &str = "/app/transactions";

#[laravel::query]
pub struct Cancelled {
    cancelled: Option<u8>,
}

/// Where the vendor sends the customer back. Nothing it carries is believed: the vendor is
/// asked, and the flash only reports what the ledger now says.
pub async fn show(
    Params((vendor, reference)): Params<(String, String)>,
    Query(query): Query<Cancelled>,
    request: Request,
) -> laravel::Result<Redirect> {
    let vendor = PaymentVendor::from_key(&vendor).or_abort(404)?;
    let transaction = Transaction::first_where(Transaction::reference.eq(&reference))
        .await?
        .or_abort(404)?;
    let same_vendor = TransactionGateway::query()
        .filter(TransactionGateway::transaction_id.eq(transaction.id))
        .filter(TransactionGateway::vendor.eq(vendor))
        .exists()
        .await?;
    laravel::abort_unless(same_vendor, 404)?;

    let result = payments::verify(&transaction).await?;

    // Somebody else's reference gets the same redirect as a stranger, and no word about it...
    let viewer: Option<User> = request.user().await?;
    if viewer.is_none_or(|viewer| viewer.id != transaction.user_id) {
        return Ok(Redirect::to(STATEMENT));
    }

    let message = match result {
        Err(_) => format!(
            "We could not confirm payment {reference} with {} yet. It will update on its own once they confirm it.",
            vendor.label()
        ),
        Ok(current) => match current.status {
            TransactionStatus::Confirmed => format!("Your payment {reference} has been confirmed."),
            TransactionStatus::Failed => format!("Your payment {reference} did not go through."),
            TransactionStatus::Cancelled => format!("Your payment {reference} was cancelled."),
            TransactionStatus::ConfirmedButNotLogged => under_review(&reference),
            _ if gateway_holds(&current).await? => under_review(&reference),
            _ if query.cancelled == Some(1) => {
                format!("You left the checkout before paying. Payment {reference} has not been taken.")
            }
            _ => format!("Your payment {reference} is still processing. It will update on its own once confirmed."),
        },
    };

    Ok(Redirect::to(STATEMENT).with("status", message))
}

fn under_review(reference: &str) -> String {
    format!(
        "Your payment {reference} has been received and is being reviewed. We will let you know once it is settled."
    )
}

async fn gateway_holds(transaction: &Transaction) -> laravel::Result<bool> {
    Ok(
        TransactionGateway::first_where(TransactionGateway::transaction_id.eq(transaction.id))
            .await?
            .is_some_and(|gateway| gateway.failure_reason.is_some()),
    )
}
