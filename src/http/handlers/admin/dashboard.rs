use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::{Timestamp, today};
use serde::Serialize;
use serde_json::json;

use crate::models::{
    ActivityLog, GateAccess, GateMap, Role, Transaction, TransactionStatus, User, UserStatus, UserType,
};
use crate::models::{PaymentWebhook, WebhookStatus};

/// Months the trends cover, this one included.
const MONTHS: i8 = 6;

#[derive(Serialize)]
struct Point {
    /// "2026-12", for keys.
    period: String,
    /// "Dec 2026", for tooltips.
    label: String,
    /// "Dec", for the axis.
    short: String,
    total: u64,
}

#[derive(db::FromRow)]
struct DailySignups {
    day: Date,
    user_type: UserType,
    total: i64,
}

/// One entry in "Waiting on you": a queue that stays until the records behind it are dealt
/// with, read live rather than from notifications.
#[derive(Serialize)]
struct Pending {
    key: &'static str,
    label: &'static str,
    message: String,
    href: &'static str,
    since: Option<Timestamp>,
}

pub async fn show(Authenticated(admin): Authenticated<User>) -> laravel::Result<Page> {
    let live = || User::query().filter(User::is_live());
    let accounts = live().count().await?;
    let members = live().filter(User::user_type.eq(UserType::User)).count().await?;
    let admins = live().filter(User::user_type.eq(UserType::Admin)).count().await?;
    let stranded = stranded_admins().count().await?;
    let unverified = live().filter(User::email_verified_at.is_null()).count().await?;
    let suspended = live().filter(User::status.eq(UserStatus::Suspended)).count().await?;

    let (all, member, admin_trend) = signup_trends().await?;

    let recent_activity = ActivityLog::query()
        .with(ActivityLog::user)
        .latest(ActivityLog::created_at)
        .order_by(ActivityLog::id.desc())
        .limit(8)
        .get()
        .await?;

    let metrics = json!([
        { "key": "accounts", "label": "Total accounts", "value": accounts, "note": "Every account on the books", "trend": all },
        { "key": "members", "label": "Members", "value": members, "note": "Accounts in the member workspace", "trend": member },
        { "key": "admins", "label": "Admins", "value": admins, "note": "Accounts with workspace access", "trend": admin_trend },
        { "key": "stranded", "label": "Admins without a role", "value": stranded, "note": "No live role, so nothing is reachable", "attention": stranded > 0 },
        { "key": "unverified", "label": "Unverified email", "value": unverified, "note": "Never confirmed their address", "attention": unverified > 0 },
        { "key": "suspended", "label": "Suspended", "value": suspended, "note": "Blocked from signing in" },
    ]);

    Ok(inertia::render(
        "admin/Dashboard",
        props! {
            metrics,
            signups => all,
            pending => pending_for(&admin.gate_map().await?).await?,
            recentActivity => recent_activity,
        },
    ))
}

fn stranded_admins() -> laravel::db::Builder<User> {
    User::query()
        .filter(User::user_type.eq(UserType::Admin) & User::is_live())
        .filter(!User::roles.exists_where(Role::is_active.eq(true)))
}

/// Sign-ups a month, all accounts and split by workspace, off one grouped read. Every month in
/// the window is present whether anybody signed up or not: a gap would draw a line through
/// months that never happened.
async fn signup_trends() -> laravel::Result<(Vec<Point>, Vec<Point>, Vec<Point>)> {
    let months = window();
    let from = months[0].at(0, 0, 0, 0).in_tz("UTC")?;

    let rows: Vec<DailySignups> = db::table("users")
        .select((
            col("created_at").date().alias("day"),
            "user_type",
            col("*").count().alias("total"),
        ))
        .filter(col("deleted_at").is_null() & col("created_at").ge(from))
        .group_by([col("created_at").date(), col("user_type")])
        .get()
        .await?;

    let series = |only: Option<UserType>| -> Vec<Point> {
        months
            .iter()
            .map(|month| Point {
                period: month.strftime("%Y-%m").to_string(),
                label: month.strftime("%b %Y").to_string(),
                short: month.strftime("%b").to_string(),
                total: rows
                    .iter()
                    .filter(|row| row.day.year() == month.year() && row.day.month() == month.month())
                    .filter(|row| only.is_none_or(|kind| row.user_type == kind))
                    .map(|row| row.total.max(0) as u64)
                    .sum(),
            })
            .collect()
    };

    Ok((
        series(None),
        series(Some(UserType::User)),
        series(Some(UserType::Admin)),
    ))
}

/// The first day of each month in the window, oldest first.
fn window() -> Vec<Date> {
    let this_month = today().first_of_month();

    (0..MONTHS)
        .rev()
        .map(|back| this_month.saturating_sub((back as i64).months()))
        .collect()
}

/// Only the queues this admin's gates reach, longest waiting first.
async fn pending_for(gates: &GateMap) -> laravel::Result<Vec<Pending>> {
    let reaches = |gate: &str| gates.get(gate).is_some_and(|access| access.covers(GateAccess::View));
    let mut items = Vec::new();

    if reaches("users.admins") {
        let count = stranded_admins().count().await?;
        if count > 0 {
            items.push(Pending {
                key: "stranded-admins",
                label: "Admins without a role",
                message: format!(
                    "{} can't reach anything until a live role is assigned.",
                    plural(count, "admin account", "admin accounts")
                ),
                href: "/app-splash/admins?role=none",
                since: stranded_admins()
                    .oldest(User::created_at)
                    .value(User::created_at)
                    .await?,
            });
        }
    }

    if reaches("finance.transactions") {
        for (status, key, label, href, message) in [
            (
                TransactionStatus::ConfirmedButNotLogged,
                "unlogged-transactions",
                "Money moved without a record",
                "/app-splash/transactions?status=confirmed_but_not_logged",
                "the gateway confirmed but the ledger row couldn't be written.",
            ),
            (
                TransactionStatus::Queued,
                "queued-transactions",
                "Transactions to review",
                "/app-splash/transactions?status=queued",
                "waiting on an administrator.",
            ),
        ] {
            let query = Transaction::query().filter(Transaction::status.eq(status));
            let count = query.clone().count().await?;
            if count > 0 {
                items.push(Pending {
                    key,
                    label,
                    message: format!("{}: {message}", plural(count, "transaction", "transactions")),
                    href,
                    since: query
                        .oldest(Transaction::created_at)
                        .value(Transaction::created_at)
                        .await?,
                });
            }
        }
    }

    if reaches("finance.payments") {
        let query = PaymentWebhook::query().filter(PaymentWebhook::status.eq(WebhookStatus::Failed));
        let count = query.clone().count().await?;
        if count > 0 {
            items.push(Pending {
                key: "failed-webhooks",
                label: "Payment webhooks that failed",
                message: format!(
                    "{} the queue gave up on. Retry them from Payments.",
                    plural(count, "webhook", "webhooks")
                ),
                href: "/app-splash/payments?status=failed",
                since: query
                    .oldest(PaymentWebhook::created_at)
                    .value(PaymentWebhook::created_at)
                    .await?,
            });
        }
    }

    items.sort_by_key(|item| item.since);

    Ok(items)
}

fn plural(count: u64, one: &str, many: &str) -> String {
    match count {
        1 => format!("1 {one}"),
        _ => format!("{count} {many}"),
    }
}
