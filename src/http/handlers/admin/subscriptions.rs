use laravel::db::Builder;
use laravel::http::Download;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::{Value, json};

use crate::actions::ledger::money;
use crate::actions::subscriptions::Catalog;
use crate::models::{Subscription, SubscriptionStatus, User};
use crate::tables::{self, Column, ExportOptions, Selection, Table, TableState};

const COLUMNS: &[Column] = &[
    Column::new("user", "Member").locked(),
    Column::new("plan", "Plan"),
    Column::new("amount", "Price").sortable(),
    Column::new("vendor", "Billed by"),
    Column::new("status", "Status").sortable(),
    Column::new("current_period_ends_at", "Period ends").sortable(),
    Column::new("created_at", "Started").sortable(),
];

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    status: Option<SubscriptionStatus>,
}

pub async fn index(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
) -> laravel::Result<Page> {
    let catalog = Catalog::load().await?;
    let table = Table::new("subscriptions", COLUMNS, state, &admin);
    let page = table
        .apply(listing(&filters), "created_at")
        .with(Subscription::user)
        .paginate(20)
        .await?
        .with_query_string();
    let subscriptions = page.map(|subscription| row(&catalog, &subscription));

    let metrics = json!({
        "active": Subscription::query()
            .filter(Subscription::status.is_in([SubscriptionStatus::Active, SubscriptionStatus::PastDue]))
            .count()
            .await?,
        "trialing": Subscription::query()
            .filter(Subscription::status.eq(SubscriptionStatus::Trialing))
            .count()
            .await?,
        "past_due": Subscription::query()
            .filter(Subscription::status.eq(SubscriptionStatus::PastDue))
            .count()
            .await?,
    });

    Ok(inertia::render(
        "admin/Subscriptions",
        props! {
            subscriptions,
            filters,
            metrics,
            statuses => SubscriptionStatus::ALL
                .map(|status| json!({ "value": status, "label": status.label() })),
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
    let catalog = Catalog::load().await?;
    let table = Table::new("subscriptions", COLUMNS, state, &admin);
    let columns = table.export_columns(&options);
    let subscriptions = selection
        .apply(table.apply(listing(&filters), "created_at"))
        .with(Subscription::user)
        .get()
        .await?;

    let rows = subscriptions
        .iter()
        .map(|subscription| {
            columns
                .iter()
                .map(|column| cell(&catalog, subscription, column.key))
                .collect()
        })
        .collect();

    tables::export(&admin, &request, "subscriptions", &columns, rows, options.format).await
}

fn listing(filters: &Filters) -> Builder<Subscription> {
    let mut query = Subscription::query();

    if let Some(status) = filters.status {
        query = query.filter(Subscription::status.eq(status));
    }

    query
}

fn plan_name(catalog: &Catalog, subscription: &Subscription) -> String {
    catalog
        .plan(subscription.subscription_plan_id)
        .map(|plan| plan.name.clone())
        .unwrap_or_default()
}

fn row(catalog: &Catalog, subscription: &Subscription) -> Value {
    let user = subscription.user.try_loaded();

    json!({
        "id": subscription.id,
        "user": user.map(|user| json!({ "id": user.id, "name": user.name, "email": user.email })),
        "plan": plan_name(catalog, subscription),
        "amount": subscription.amount,
        "currency": subscription.currency,
        "per_label": subscription.billing_interval.map(|interval| interval.per_label()),
        "vendor": subscription.vendor.map(|vendor| vendor.label()),
        "status": subscription.status,
        "status_label": subscription.status.label(),
        "current_period_ends_at": subscription.current_period_ends_at,
        "created_at": subscription.created_at,
        "can_cancel": subscription.can_be_cancelled(),
        "can_resume": subscription.can_be_resumed(),
    })
}

fn cell(catalog: &Catalog, subscription: &Subscription, column: &str) -> String {
    match column {
        "user" => subscription
            .user
            .try_loaded()
            .map(|user| format!("{} <{}>", user.name, user.email))
            .unwrap_or_default(),
        "plan" => plan_name(catalog, subscription),
        "amount" => match subscription.billing_interval {
            Some(interval) => format!(
                "{} {} / {}",
                subscription.currency,
                money(subscription.amount as i64),
                interval.per_label()
            ),
            None => "Free trial".to_owned(),
        },
        "vendor" => subscription
            .vendor
            .map(|vendor| vendor.label())
            .unwrap_or("Trial")
            .to_owned(),
        "status" => subscription.status.label().to_owned(),
        "current_period_ends_at" => tables::date(subscription.current_period_ends_at),
        "created_at" => tables::date(Some(subscription.created_at)),
        _ => String::new(),
    }
}
