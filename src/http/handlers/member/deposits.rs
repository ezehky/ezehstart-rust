use laravel::inertia::{self, HttpResponse};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::gateways;
use crate::actions::ledger::{self, NewTransaction};
use crate::actions::payments;
use crate::models::{PaymentVendor, TransactionGroup, User};

#[laravel::input]
#[validate(authenticated)]
pub struct DepositForm {
    #[validate(required, max_length(20))]
    amount: String,
    #[validate(required, max_length(40))]
    vendor: String,
}

/// The most one top-up may be, in minor units: a typo shouldn't open a hundred-million checkout.
const MAX_DEPOSIT: u64 = 100_000_000 * 100;

/// Add funds: write the deposit as processing and send the member to the vendor. The balance
/// moves only once the vendor confirms it, through the callback, a webhook or the sweep.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<HttpResponse> {
    let form = request.validate::<DepositForm>().await?;

    let Some(vendor) = PaymentVendor::from_key(&form.vendor).filter(|vendor| gateways::available().contains(vendor))
    else {
        invalid!(vendor => "Choose one of the payment methods offered.");
    };

    let amount = match ledger::parse_amount(&form.amount) {
        Some(amount) if (100..=MAX_DEPOSIT).contains(&amount) => amount,
        _ => invalid!(amount => "Enter an amount of at least 1.00, with at most two decimal places."),
    };

    let entry = NewTransaction::credit(user.id, TransactionGroup::Deposit, amount, "Wallet top-up");

    match payments::checkout(&user, vendor, entry, None).await? {
        Ok(started) => inertia::location(&started.url),
        Err(reason) => invalid!(amount => reason),
    }
}
