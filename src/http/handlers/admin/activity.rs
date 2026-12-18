use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::admin::accounts;
use crate::models::{ActivityAction, ActivityLog, User};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("user", "User").locked(),
    Column::new("action", "Action").sortable(),
    Column::new("description", "Description"),
    Column::new("origin", "Origin"),
    Column::new("created_at", "When").sortable(),
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    action: Option<ActivityAction>,
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("activity", COLUMNS, state, &admin);
    let logs = table
        .apply(listing(&filters), "created_at")
        .with(ActivityLog::user)
        .paginate(25)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/activity/Index",
        props! { logs, filters, table => table.props() },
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
    let table = Table::new("activity", COLUMNS, state, &admin);
    let columns = table.export_columns(&options);
    let logs = selection
        .apply(table.apply(listing(&filters), "created_at"))
        .with(ActivityLog::user)
        .get()
        .await?;

    let rows = logs
        .iter()
        .map(|log| columns.iter().map(|column| cell(log, column.key)).collect())
        .collect();

    tables::export(&admin, &request, "activity", &columns, rows, options.format).await
}

fn listing(filters: &Filters) -> Builder<ActivityLog> {
    let mut query = ActivityLog::query();

    if let Some(search) = accounts::search_term(filters.search.as_deref()) {
        query = query.filter(ActivityLog::description.contains(search));
    }

    if let Some(action) = filters.action {
        query = query.filter(ActivityLog::action.eq(action));
    }

    query
}

fn cell(log: &ActivityLog, column: &str) -> String {
    match column {
        "user" => log
            .user
            .try_loaded()
            .and_then(|user| user.as_ref())
            .map_or_else(|| "System".to_owned(), |user| format!("{} <{}>", user.name, user.email)),
        "action" => serde_json::to_value(log.action)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default(),
        "description" => log.description.clone(),
        "origin" => [log.ip_address.as_deref(), log.user_agent.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
        "created_at" => tables::date(Some(log.created_at)),
        _ => String::new(),
    }
}
