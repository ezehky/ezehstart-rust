use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::invalid;
use serde_json::{Value, json};

use crate::actions::gateways::SubaccountDetails;
use crate::actions::{gateways, subaccounts};
use crate::http::handlers::admin::payment_fees;
use crate::http::handlers::admin::payments::format_percent;
use crate::models::{ActivityAction, ActivityLog, PaymentSubaccount, PaymentVendor, TransactionGateway, User};

#[laravel::input]
#[validate(authenticated)]
pub struct SubaccountForm {
    /// Read on a create only: a subaccount stays on the vendor it was made on.
    vendor: Option<PaymentVendor>,
    #[validate(required, max_length(150))]
    business_name: String,
    #[validate(max_length(250))]
    description: Option<String>,
    #[validate(required, max_length(50))]
    bank_code: String,
    #[validate(required, digits_between(6, 20))]
    account_number: String,
    #[validate(email, max_length(190))]
    contact_email: Option<String>,
    #[validate(regex(r"\A\+?[0-9 ]{7,20}\z"), max_length(30))]
    contact_phone: Option<String>,
    #[validate(max_length(10), label = "site share")]
    platform_percentage: Option<String>,
    #[serde(default)]
    is_active: bool,
}

pub async fn index() -> laravel::Result<Page> {
    let mut rows = Vec::new();
    for subaccount in PaymentSubaccount::query()
        .order_by(PaymentSubaccount::business_name)
        .get()
        .await?
    {
        let payments = TransactionGateway::query()
            .filter(TransactionGateway::payment_subaccount_id.eq(subaccount.id))
            .count()
            .await?;
        rows.push(row(&subaccount, payments));
    }

    let vendors: Vec<Value> = PaymentVendor::SPLITTERS
        .iter()
        .map(|vendor| {
            json!({
                "value": vendor,
                "label": vendor.label(),
                "configured": gateways::is_configured(*vendor),
                "needs_email": *vendor == PaymentVendor::Monnify,
                "needs_phone": *vendor == PaymentVendor::Flutterwave,
            })
        })
        .collect();

    Ok(inertia::render(
        "admin/Subaccounts",
        props! { subaccounts => rows, vendors },
    ))
}

/// Made on the vendor first; the row is written only once the vendor accepts it.
pub async fn store(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<SubaccountForm>().await?;
    let Some(vendor) = form.vendor else {
        invalid!(vendor => "Pick a provider.");
    };
    if let Some(reason) = subaccounts::unready(vendor) {
        invalid!(vendor => reason);
    }
    let details = details(vendor, form).await?;

    let subaccount = match subaccounts::create(details).await? {
        Ok(subaccount) => subaccount,
        Err(reason) => invalid!(business_name => reason),
    };

    ActivityLog::entry(
        ActivityAction::SubaccountCreate,
        format!(
            "Created the {} subaccount “{}”.",
            vendor.label(),
            subaccount.business_name
        ),
    )
    .by(&admin)
    .on("payment_subaccount", subaccount.id)
    .changes(json!({}), snapshot(&subaccount))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", format!("Subaccount created on {}.", vendor.label())))
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    mut payment_subaccount: PaymentSubaccount,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<SubaccountForm>().await?;
    let original = snapshot(&payment_subaccount);
    let details = details(payment_subaccount.vendor, form).await?;

    if let Err(reason) = subaccounts::update(&mut payment_subaccount, details).await? {
        invalid!(business_name => reason);
    }

    ActivityLog::entry(
        ActivityAction::SubaccountUpdate,
        format!("Updated the subaccount “{}”.", payment_subaccount.business_name),
    )
    .by(&admin)
    .on("payment_subaccount", payment_subaccount.id)
    .changes(original, snapshot(&payment_subaccount))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "Subaccount updated."))
}

/// Only ours: the vendor keeps its copy, and none of them offers a delete. One a payment was
/// ever split with stays, since the payment points at it; switch it off instead.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    payment_subaccount: PaymentSubaccount,
    request: Request,
) -> laravel::Result<Redirect> {
    if subaccounts::is_used(&payment_subaccount).await? {
        return Ok(Redirect::back().with(
            "status",
            "Payments were split with this subaccount, so it stays on file. Switch it off instead.",
        ));
    }

    let (name, id) = (payment_subaccount.business_name.clone(), payment_subaccount.id);
    let original = snapshot(&payment_subaccount);
    payment_subaccount.delete().await?;

    ActivityLog::entry(
        ActivityAction::SubaccountDelete,
        format!("Deleted the subaccount “{name}”."),
    )
    .by(&admin)
    .on("payment_subaccount", id)
    .changes(original, json!({}))
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", "Subaccount deleted."))
}

/// The form as the vendor will be told it, after the checks that depend on the vendor: its own
/// bank list, and the contact detail it insists on.
async fn details(vendor: PaymentVendor, form: SubaccountForm) -> laravel::Result<SubaccountDetails> {
    let contact_email = clean(form.contact_email);
    let contact_phone = clean(form.contact_phone);
    if vendor == PaymentVendor::Monnify && contact_email.is_none() {
        invalid!(contact_email => "Monnify needs a contact email for the subaccount.");
    }
    if vendor == PaymentVendor::Flutterwave && contact_phone.is_none() {
        invalid!(contact_phone => "Flutterwave needs a contact phone for the subaccount.");
    }

    let Some(platform_bps) = payment_fees::percent(form.platform_percentage.as_deref()) else {
        invalid!(platform_percentage => "Enter a percentage from 0 to 100, with at most two decimal places.");
    };

    let banks = match subaccounts::banks(vendor).await? {
        Ok(banks) => banks,
        Err(reason) => invalid!(bank_code => reason),
    };
    let Some(bank) = banks.into_iter().find(|bank| bank.code == form.bank_code) else {
        invalid!(bank_code => "Pick a bank from the list.");
    };

    Ok(SubaccountDetails {
        vendor,
        business_name: form.business_name.trim().to_owned(),
        description: clean(form.description),
        bank_code: bank.code,
        bank_name: Some(bank.name),
        account_number: form.account_number,
        contact_email,
        contact_phone,
        platform_bps,
        is_active: form.is_active,
        ..Default::default()
    })
}

fn clean(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn snapshot(subaccount: &PaymentSubaccount) -> Value {
    json!({
        "business_name": subaccount.business_name,
        "description": subaccount.description,
        "bank": subaccount.bank_name,
        "account_number": subaccount.account_number,
        "contact_email": subaccount.contact_email,
        "contact_phone": subaccount.contact_phone,
        "site_share": format!("{}%", format_percent(subaccount.platform_bps)),
        "is_active": subaccount.is_active,
    })
}

fn row(subaccount: &PaymentSubaccount, payments: u64) -> Value {
    json!({
        "id": subaccount.id,
        "vendor": subaccount.vendor,
        "vendor_label": subaccount.vendor.label(),
        "business_name": subaccount.business_name,
        "description": subaccount.description,
        "subaccount_code": subaccount.subaccount_code,
        "bank_code": subaccount.bank_code,
        "bank_name": subaccount.bank_name,
        "account_number": subaccount.account_number,
        "account_name": subaccount.account_name,
        "contact_email": subaccount.contact_email,
        "contact_phone": subaccount.contact_phone,
        "currency": subaccount.currency,
        "platform_percentage": format_percent(subaccount.platform_bps),
        "is_active": subaccount.is_active,
        "payments": payments,
    })
}
