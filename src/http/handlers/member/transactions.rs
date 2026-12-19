use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::ledger::{self, money};
use crate::actions::{currencies, gateways, impersonation};
use crate::models::{Transaction, TransactionGroup, TransactionStatus, User};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("reference", "Reference").locked(),
    Column::new("description", "Description"),
    Column::new("amount", "Amount").sortable(),
    Column::new("balance_after", "Balance after"),
    Column::new("transaction_group", "Type").sortable(),
    Column::new("status", "Status").sortable(),
    Column::new("created_at", "Date").sortable(),
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    status: Option<TransactionStatus>,
    group: Option<TransactionGroup>,
}

pub async fn index(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    session: Session,
) -> laravel::Result<Page> {
    let table = Table::new("statement", COLUMNS, state, &user);
    // An impersonating admin sees the statement but never pays from it...
    let vendors: Vec<Value> = if impersonation::is_impersonating(&session) {
        Vec::new()
    } else {
        gateways::available()
            .into_iter()
            .map(|vendor| json!({ "key": vendor.key(), "label": vendor.label() }))
            .collect()
    };
    let page = table
        .apply(listing(&user, &filters), "created_at")
        .with(Transaction::balance)
        .paginate(20)
        .await?
        .with_query_string();
    let transactions = page.map(|transaction| row(&transaction));

    let currencies: Vec<Value> = currencies::active().await?.iter().map(currencies::to_prop).collect();

    Ok(inertia::render(
        "member/Transactions",
        props! {
            transactions,
            filters,
            balance => ledger::balance_for(user.id).await?,
            pending => Transaction::query()
                .filter(Transaction::user_id.eq(user.id))
                .filter(Transaction::status.is_in([TransactionStatus::Queued, TransactionStatus::Processing]))
                .count()
                .await?,
            currencies,
            vendors,
            statuses => TransactionStatus::ALL
                .map(|status| json!({ "value": status, "label": status.label() })),
            groups => TransactionGroup::ALL.map(|group| json!({ "value": group, "label": group.label() })),
            table => table.props(),
        },
    ))
}

pub async fn export(
    Authenticated(user): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    Query(selection): Query<Selection>,
    Query(options): Query<ExportOptions>,
    request: Request,
) -> laravel::Result<Download> {
    let table = Table::new("statement", COLUMNS, state, &user);
    let columns = table.export_columns(&options);
    let transactions = selection
        .apply(table.apply(listing(&user, &filters), "created_at"))
        .with(Transaction::balance)
        .get()
        .await?;

    let rows = transactions
        .iter()
        .map(|transaction| columns.iter().map(|column| cell(transaction, column.key)).collect())
        .collect();

    tables::export(&user, &request, "statement", &columns, rows, options.format).await
}

/// Always the account's own rows: the query starts from the user, never from an id in the URL.
fn listing(user: &User, filters: &Filters) -> Builder<Transaction> {
    let mut query = Transaction::query().filter(Transaction::user_id.eq(user.id));

    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(Transaction::reference.contains(search) | Transaction::description.contains(search));
    }

    if let Some(status) = filters.status {
        query = query.filter(Transaction::status.eq(status));
    }

    if let Some(group) = filters.group {
        query = query.filter(Transaction::transaction_group.eq(group));
    }

    query
}

fn balance_after(transaction: &Transaction) -> Option<i64> {
    transaction.balance.try_loaded().map(|balance| balance.balance_after)
}

fn row(transaction: &Transaction) -> Value {
    json!({
        "id": transaction.id,
        "reference": transaction.reference,
        "description": transaction.description,
        "amount": transaction.signed_amount(),
        "balance_after": balance_after(transaction),
        "transaction_group": transaction.transaction_group,
        "group_label": transaction.transaction_group.label(),
        "status": transaction.status,
        "status_label": transaction.status.label(),
        "created_at": transaction.created_at,
    })
}

fn cell(transaction: &Transaction, column: &str) -> String {
    match column {
        "reference" => transaction.reference.clone(),
        "description" => transaction.description.clone(),
        "amount" => money(transaction.signed_amount()),
        "balance_after" => balance_after(transaction).map(money).unwrap_or_default(),
        "transaction_group" => transaction.transaction_group.label().to_owned(),
        "status" => transaction.status.label().to_owned(),
        "created_at" => tables::date(Some(transaction.created_at)),
        _ => String::new(),
    }
}
