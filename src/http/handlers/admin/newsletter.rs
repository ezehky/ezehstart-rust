use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::http::handlers::admin::accounts;
use crate::models::{NewsletterSubscriber, User};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("email", "Address").locked().sortable(),
    Column::new("kind", "Kind"),
    Column::new("subscribed", "Newsletter"),
    Column::new("created_at", "Added").sortable(),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Membership {
    #[default]
    Subscribed,
    Unsubscribed,
    /// Addresses with no account behind them: the mailing list proper.
    ListOnly,
    Everybody,
}

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    #[validate(max_length(100))]
    search: Option<String>,
    membership: Option<Membership>,
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let table = Table::new("newsletter", COLUMNS, state, &admin);
    let subscribers = table
        .apply(listing(&filters), "created_at")
        .paginate(20)
        .await?
        .with_query_string()
        .map(|subscriber| row(&subscriber));

    let subscribed = || NewsletterSubscriber::query().filter(NewsletterSubscriber::is_subscribed());
    let metrics = json!({
        "subscribed": subscribed().count().await?,
        "members": subscribed().filter(NewsletterSubscriber::user_id.is_not_null()).count().await?,
        "list_only": subscribed().filter(NewsletterSubscriber::user_id.is_null()).count().await?,
        "recent": subscribed()
            .filter(NewsletterSubscriber::created_at.ge(laravel::now() - 30.days()))
            .count()
            .await?,
    });

    Ok(inertia::render(
        "admin/Newsletter",
        props! { subscribers, filters, metrics, table => table.props() },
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
    let table = Table::new("newsletter", COLUMNS, state, &admin);
    let columns = table.export_columns(&options);
    let subscribers = selection
        .apply(table.apply(listing(&filters), "created_at"))
        .get()
        .await?;

    let rows = subscribers
        .iter()
        .map(|subscriber| columns.iter().map(|column| cell(subscriber, column.key)).collect())
        .collect();

    tables::export(
        &admin,
        &request,
        "newsletter subscribers",
        &columns,
        rows,
        options.format,
    )
    .await
}

fn listing(filters: &Filters) -> Builder<NewsletterSubscriber> {
    let mut query = NewsletterSubscriber::query();

    if let Some(search) = accounts::search_term(filters.search.as_deref()) {
        query = query.filter(NewsletterSubscriber::email.contains(search));
    }

    match filters.membership.unwrap_or_default() {
        Membership::Subscribed => query.filter(NewsletterSubscriber::is_subscribed()),
        Membership::Unsubscribed => query.filter(NewsletterSubscriber::unsubscribed_at.is_not_null()),
        Membership::ListOnly => query.filter(NewsletterSubscriber::user_id.is_null()),
        Membership::Everybody => query,
    }
}

fn kind(subscriber: &NewsletterSubscriber) -> &'static str {
    match subscriber.user_id {
        Some(_) => "Account",
        None => "List only",
    }
}

fn row(subscriber: &NewsletterSubscriber) -> Value {
    json!({
        "id": subscriber.id,
        "email": subscriber.email,
        "user_id": subscriber.user_id,
        "kind": kind(subscriber),
        "subscribed": subscriber.subscribed(),
        "unsubscribed_at": subscriber.unsubscribed_at,
        "created_at": subscriber.created_at,
    })
}

fn cell(subscriber: &NewsletterSubscriber, column: &str) -> String {
    match column {
        "email" => subscriber.email.clone(),
        "kind" => kind(subscriber).to_owned(),
        "subscribed" => if subscriber.subscribed() { "Yes" } else { "No" }.to_owned(),
        "created_at" => tables::date(Some(subscriber.created_at)),
        _ => String::new(),
    }
}
