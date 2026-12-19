use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::ledger::money;
use crate::actions::refunds;
use crate::models::{Transaction, TransactionGroup, TransactionStatus, User};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("reference", "Reference").locked(),
    Column::new("user", "Member"),
    Column::new("amount", "Amount").sortable(),
    Column::new("transaction_group", "Type").sortable(),
    Column::new("via", "Via"),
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
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("transactions", COLUMNS, state, &admin);
    let page = table
        .apply(listing(&filters), "created_at")
        .with(Transaction::user)
        .paginate(20)
        .await?
        .with_query_string();
    // What each row may still return, worked out before mapping: the map can't await...
    let mut refundable = std::collections::HashMap::new();
    for transaction in page.items() {
        if refunds::is_refundable(transaction).await? {
            refundable.insert(transaction.id, refunds::refundable_amount(transaction).await?);
        }
    }

    let transactions = page.map(|transaction| {
        let mut row = row(&transaction);
        row["refundable"] = json!(refundable.get(&transaction.id));
        row
    });

    let metrics = json!({
        "queued": Transaction::query()
            .filter(Transaction::status.eq(TransactionStatus::Queued))
            .count()
            .await?,
        "deposits": Transaction::query()
            .filter(Transaction::transaction_group.eq(TransactionGroup::Deposit))
            .filter(Transaction::status.eq(TransactionStatus::Confirmed))
            .sum::<i64>(Transaction::amount)
            .await?
            .unwrap_or(0),
        "all": Transaction::query().count().await?,
    });

    Ok(inertia::render(
        "admin/Transactions",
        props! {
            transactions,
            filters,
            metrics,
            statuses => TransactionStatus::ALL
                .map(|status| json!({ "value": status, "label": status.label() })),
            groups => TransactionGroup::ALL.map(|group| json!({ "value": group, "label": group.label() })),
            table => table.props(),
        },
    ))
}

pub async fn export(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    Query(selection): Query<Selection>,
    Query(options): Query<ExportOptions>,
    request: Request,
) -> laravel::Result<Download> {
    let table = Table::new("transactions", COLUMNS, state, &admin);
    let columns = table.export_columns(&options);
    let transactions = selection
        .apply(table.apply(listing(&filters), "created_at"))
        .with(Transaction::user)
        .get()
        .await?;

    let rows = transactions
        .iter()
        .map(|transaction| columns.iter().map(|column| cell(transaction, column.key)).collect())
        .collect();

    tables::export(&admin, &request, "transactions", &columns, rows, options.format).await
}

pub fn row(transaction: &Transaction) -> Value {
    let user = transaction.user.try_loaded();

    json!({
        "id": transaction.id,
        "reference": transaction.reference,
        "user": user.map(|user| json!({ "id": user.id, "name": user.name, "email": user.email })),
        "description": transaction.description,
        "amount": transaction.signed_amount(),
        "transaction_group": transaction.transaction_group,
        "group_label": transaction.transaction_group.label(),
        "via": transaction.via.label(),
        "status": transaction.status,
        "status_label": transaction.status.label(),
        "is_pending": transaction.status.is_pending(),
        "created_at": transaction.created_at,
    })
}

fn listing(filters: &Filters) -> Builder<Transaction> {
    let mut query = Transaction::query();

    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(
            Transaction::reference.contains(search)
                | Transaction::description.contains(search)
                | Transaction::user.exists_where(User::email.contains(search) | User::name.contains(search)),
        );
    }

    if let Some(status) = filters.status {
        query = query.filter(Transaction::status.eq(status));
    }

    if let Some(group) = filters.group {
        query = query.filter(Transaction::transaction_group.eq(group));
    }

    query
}

fn cell(transaction: &Transaction, column: &str) -> String {
    match column {
        "reference" => transaction.reference.clone(),
        "user" => transaction
            .user
            .try_loaded()
            .map(|user| user.email.clone())
            .unwrap_or_default(),
        "amount" => money(transaction.signed_amount()),
        "transaction_group" => transaction.transaction_group.label().to_owned(),
        "via" => transaction.via.label().to_owned(),
        "status" => transaction.status.label().to_owned(),
        "created_at" => tables::date(Some(transaction.created_at)),
        _ => String::new(),
    }
}
