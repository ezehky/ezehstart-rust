use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::admin::accounts;
use crate::models::{User, UserStatus, UserType};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("name", "Member").locked().sortable(),
    Column::new("email", "Email"),
    Column::new("phone_number", "Phone"),
    Column::new("status", "Status").sortable(),
    Column::new("last_seen_at", "Last seen").sortable(),
    Column::new("created_at", "Joined").sortable(),
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    status: Option<UserStatus>,
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("members", COLUMNS, state, &admin);
    let members = table
        .apply(listing(&filters), "created_at")
        .paginate(20)
        .await?
        .with_query_string();

    Ok(inertia::render(
        "admin/members/Index",
        props! { members, filters, table => table.props() },
    ))
}

/// The listing as a file: the same filters and sort, narrowed to the selection if there is one.
pub async fn export(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    Query(selection): Query<Selection>,
    Query(options): Query<ExportOptions>,
    request: Request,
) -> laravel::Result<Download> {
    let table = Table::new("members", COLUMNS, state, &admin);
    let columns = table.export_columns(&options);
    let members = selection
        .apply(table.apply(listing(&filters), "created_at"))
        .get()
        .await?;

    let rows = members
        .iter()
        .map(|member| columns.iter().map(|column| cell(member, column.key)).collect())
        .collect();

    tables::export(&admin, &request, "members", &columns, rows, options.format).await
}

pub async fn show(user: User) -> laravel::Result<Page> {
    accounts::page(user, UserType::User).await
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    accounts::save(admin, user, UserType::User, request).await
}

fn listing(filters: &Filters) -> Builder<User> {
    let mut query = User::query().filter(User::user_type.eq(UserType::User) & User::is_live());

    if let Some(search) = accounts::search_term(filters.search.as_deref()) {
        query = query.filter(User::name.contains(search) | User::email.contains(search));
    }

    if let Some(status) = filters.status {
        query = query.filter(User::status.eq(status));
    }

    query
}

fn cell(member: &User, column: &str) -> String {
    match column {
        "name" => member.name.clone(),
        "email" => member.email.clone(),
        "phone_number" => member.phone_number.clone().unwrap_or_default(),
        "status" => accounts::status_label(member.status).to_owned(),
        "last_seen_at" => tables::date(member.last_seen_at),
        "created_at" => tables::date(Some(member.created_at)),
        _ => String::new(),
    }
}
