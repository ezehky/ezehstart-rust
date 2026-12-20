//! Subaccounts: the payees a checkout can be split with.
//!
//! The vendor holds the subaccount and pays its share out; a `PaymentSubaccount` row is our copy
//! of what the vendor answered. A row is only written once the vendor has accepted it, so a code
//! on file is a code the vendor knows. A checkout is split by passing the row to
//! `payments::checkout`, which asks `usable_with` first.

use laravel::model::{create, update};
use laravel::prelude::*;

use crate::actions::currencies;
use crate::actions::gateways::{self, Bank, Outcome, SubaccountDetails, VendorSubaccount};
use crate::models::{PaymentSubaccount, PaymentVendor, TransactionGateway};

/// The banks a subaccount on this vendor can be settled to, sorted by name. Kept for a day once
/// the vendor has answered, since the list barely moves; a failure is never kept.
pub async fn banks(vendor: PaymentVendor) -> laravel::Result<Outcome<Vec<Bank>>> {
    if let Some(reason) = unready(vendor) {
        return Ok(Err(reason));
    }

    let currency = currencies::default_code().await?.to_uppercase();
    let key = format!("payments:subaccount-banks:{}:{currency}", vendor.key());
    if let Ok(Some(banks)) = laravel::cache::get::<Vec<Bank>>(&key).await {
        return Ok(Ok(banks));
    }

    let mut banks = match gateways::banks(vendor, &currency).await {
        Ok(banks) => banks,
        Err(reason) => return Ok(Err(reason)),
    };
    let mut seen = std::collections::HashSet::new();
    banks.retain(|bank| seen.insert(bank.code.clone()));
    banks.sort_by_key(|bank| bank.name.to_lowercase());

    if let Err(error) = laravel::cache::put(&key, &banks, 1.day()).await {
        tracing::warn!(vendor = vendor.key(), %error, "subaccount banks could not be cached");
    }

    Ok(Ok(banks))
}

/// Why a vendor can't hold a subaccount right now, or `None` when it can.
pub fn unready(vendor: PaymentVendor) -> Option<String> {
    if !vendor.splits_payments() {
        Some(format!("{} has no subaccounts.", vendor.label()))
    } else if !gateways::is_configured(vendor) {
        Some(format!("{} is not configured.", vendor.label()))
    } else {
        None
    }
}

/// Why a checkout through this vendor can't be split with this subaccount, or `None` when it can.
pub async fn usable_with(subaccount: &PaymentSubaccount, vendor: PaymentVendor) -> laravel::Result<Option<String>> {
    if !vendor.splits_payments() {
        return Ok(Some(format!(
            "{} cannot split a payment with a subaccount.",
            vendor.label()
        )));
    }

    if subaccount.vendor != vendor {
        let owner = subaccount.vendor.label();
        return Ok(Some(format!(
            "This subaccount is on {owner}, so the payment has to go through {owner}."
        )));
    }

    if subaccount.subaccount_code.is_empty() {
        return Ok(Some(format!(
            "This subaccount was never created on {}.",
            vendor.label()
        )));
    }

    if !subaccount.is_active {
        return Ok(Some("This subaccount is switched off.".into()));
    }

    // The vendor settles the share in the subaccount's own currency and the ledger charges in its
    // default; splitting across the two would be the vendor's guess at a conversion.
    let currency = currencies::default_code().await?.to_uppercase();
    if !subaccount.currency.eq_ignore_ascii_case(&currency) {
        return Ok(Some(format!(
            "This subaccount takes {}, and payments here are charged in {currency}.",
            subaccount.currency
        )));
    }

    Ok(None)
}

/// A checkout that was ever split with it keeps it on file: those payments point at it.
pub async fn is_used(subaccount: &PaymentSubaccount) -> laravel::Result<bool> {
    TransactionGateway::query()
        .filter(TransactionGateway::payment_subaccount_id.eq(subaccount.id))
        .exists()
        .await
}

/// Create the subaccount on its vendor, then write the row with what the vendor answered.
pub async fn create(mut details: SubaccountDetails) -> laravel::Result<Outcome<PaymentSubaccount>> {
    if let Some(reason) = unready(details.vendor) {
        return Ok(Err(reason));
    }

    details.currency = currencies::default_code().await?.to_uppercase();
    let answer = match gateways::create_subaccount(&details).await {
        Ok(answer) => answer,
        Err(reason) => return Ok(Err(reason)),
    };
    let details = with_answer(details, answer).await?;

    let subaccount = create!(PaymentSubaccount {
        vendor: details.vendor,
        business_name: details.business_name,
        description: details.description,
        subaccount_code: details.subaccount_code,
        vendor_record_id: details.vendor_record_id,
        bank_code: details.bank_code,
        bank_name: details.bank_name,
        account_number: details.account_number,
        account_name: details.account_name,
        contact_email: details.contact_email,
        contact_phone: details.contact_phone,
        currency: details.currency,
        platform_bps: details.platform_bps,
        is_active: details.is_active,
    })
    .await?;

    Ok(Ok(subaccount))
}

/// Send the changes to the vendor, then save them. An edit that touches nothing the vendor holds
/// is saved without a call. The vendor and currency never change: moving a payee is a new one.
pub async fn update(subaccount: &mut PaymentSubaccount, changes: SubaccountDetails) -> laravel::Result<Outcome<()>> {
    let current = SubaccountDetails::from(&*subaccount);
    let mut details = SubaccountDetails {
        vendor: current.vendor,
        currency: current.currency.clone(),
        subaccount_code: current.subaccount_code.clone(),
        vendor_record_id: current.vendor_record_id.clone(),
        account_name: current.account_name.clone(),
        bank_name: changes.bank_name.or(current.bank_name.clone()),
        ..changes
    };

    if vendor_fields(&details) != vendor_fields(&current) {
        if let Some(reason) = unready(details.vendor) {
            return Ok(Err(reason));
        }

        // A different bank account is somebody the vendor has to name again.
        if details.bank_code != current.bank_code || details.account_number != current.account_number {
            details.account_name = None;
        }

        let answer = match gateways::update_subaccount(&details).await {
            Ok(answer) => answer,
            Err(reason) => return Ok(Err(reason)),
        };
        details = with_answer(details, answer).await?;
    }

    update!(subaccount {
        business_name: details.business_name,
        description: details.description,
        subaccount_code: details.subaccount_code,
        vendor_record_id: details.vendor_record_id,
        bank_code: details.bank_code,
        bank_name: details.bank_name,
        account_number: details.account_number,
        account_name: details.account_name,
        contact_email: details.contact_email,
        contact_phone: details.contact_phone,
        platform_bps: details.platform_bps,
        is_active: details.is_active,
    })
    .await?;

    Ok(Ok(()))
}

type VendorFields<'a> = (
    &'a str,
    Option<&'a str>,
    &'a str,
    &'a str,
    Option<&'a str>,
    Option<&'a str>,
    u32,
    bool,
);

/// What the vendor is told; everything else on the row is ours alone.
fn vendor_fields(details: &SubaccountDetails) -> VendorFields<'_> {
    (
        &details.business_name,
        details.description.as_deref(),
        &details.bank_code,
        &details.account_number,
        details.contact_email.as_deref(),
        details.contact_phone.as_deref(),
        details.platform_bps,
        details.is_active,
    )
}

/// The vendor's answer over what was sent, naming the bank from the vendor's own list when the
/// answer left it out.
async fn with_answer(mut details: SubaccountDetails, answer: VendorSubaccount) -> laravel::Result<SubaccountDetails> {
    details.subaccount_code = answer.subaccount_code;
    details.vendor_record_id = answer.vendor_record_id.or(details.vendor_record_id);
    details.account_name = answer.account_name.or(details.account_name);
    details.bank_name = match answer.bank_name.or(details.bank_name) {
        Some(name) => Some(name),
        None => banks(details.vendor)
            .await?
            .ok()
            .and_then(|banks| banks.into_iter().find(|bank| bank.code == details.bank_code))
            .map(|bank| bank.name),
    };

    Ok(details)
}
