use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::admin::accounts;
use crate::models::{Role, User, UserStatus, UserType};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("name", "Admin").locked().sortable(),
    Column::new("email", "Email"),
    Column::new("phone_number", "Phone"),
    Column::new("roles", "Roles"),
    Column::new("status", "Status").sortable(),
    Column::new("last_seen_at", "Last seen").sortable(),
    Column::new("created_at", "Added").sortable(),
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    status: Option<UserStatus>,
    /// A role id, or `none` for administrators no live role reaches.
    #[validate(max_length(20))]
    role: Option<String>,
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("admins", COLUMNS, state, &admin);
    let admins = table
        .apply(listing(&filters), "created_at")
        .with(User::roles)
        .paginate(20)
        .await?
        .with_query_string();

    let roles = Role::query().order_by(Role::name).get().await?;

    // Signed in to an empty sidebar until somebody gives them a live role...
    let stranded = User::query()
        .filter(User::user_type.eq(UserType::Admin) & User::is_live() & without_live_role())
        .count()
        .await?;

    Ok(inertia::render(
        "admin/admins/Index",
        props! { admins, roles, filters, stranded, table => table.props() },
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
    let table = Table::new("admins", COLUMNS, state, &admin);
    let columns = table.export_columns(&options);
    let admins = selection
        .apply(table.apply(listing(&filters), "created_at"))
        .with(User::roles)
        .get()
        .await?;

    let rows = admins
        .iter()
        .map(|account| columns.iter().map(|column| cell(account, column.key)).collect())
        .collect();

    tables::export(&admin, &request, "administrators", &columns, rows, options.format).await
}

pub async fn show(user: User) -> laravel::Result<Page> {
    accounts::page(user, UserType::Admin).await
}

pub async fn update(
    Authenticated(admin): Authenticated<User>,
    user: User,
    request: Request,
) -> laravel::Result<Redirect> {
    accounts::save(admin, user, UserType::Admin, request).await
}

fn listing(filters: &Filters) -> Builder<User> {
    let mut query = User::query().filter(User::user_type.eq(UserType::Admin) & User::is_live());

    if let Some(search) = accounts::search_term(filters.search.as_deref()) {
        query = query.filter(User::name.contains(search) | User::email.contains(search));
    }

    if let Some(status) = filters.status {
        query = query.filter(User::status.eq(status));
    }

    match filters.role.as_deref() {
        Some("none") => query.filter(without_live_role()),
        Some(role) => match role.parse::<u64>() {
            Ok(id) => query.filter(User::roles.exists_where(Role::id.eq(id))),
            Err(_) => query,
        },
        None => query,
    }
}

fn without_live_role() -> laravel::db::Condition {
    !User::roles.exists_where(Role::is_active.eq(true))
}

fn cell(account: &User, column: &str) -> String {
    match column {
        "name" => account.name.clone(),
        "email" => account.email.clone(),
        "phone_number" => account.phone_number.clone().unwrap_or_default(),
        "roles" => account
            .roles
            .try_loaded()
            .map(|roles| {
                roles
                    .iter()
                    .map(|role| role.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        "status" => accounts::status_label(account.status).to_owned(),
        "last_seen_at" => tables::date(account.last_seen_at),
        "created_at" => tables::date(Some(account.created_at)),
        _ => String::new(),
    }
}
