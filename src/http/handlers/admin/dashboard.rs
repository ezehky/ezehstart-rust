use laravel::db::{self, col};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::civil::Date;
use laravel::time::today;
use serde::Serialize;
use serde_json::json;

use crate::actions::admin_queue;
use crate::models::{ActivityLog, User, UserStatus, UserType};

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

pub async fn show(Authenticated(admin): Authenticated<User>) -> laravel::Result<Page> {
    let live = || User::query().filter(User::is_live());
    let accounts = live().count().await?;
    let members = live().filter(User::user_type.eq(UserType::User)).count().await?;
    let admins = live().filter(User::user_type.eq(UserType::Admin)).count().await?;
    let stranded = admin_queue::stranded_admins().count().await?;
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
            pending => admin_queue::pending_for(&admin.gate_map().await?).await?,
            recentActivity => recent_activity,
        },
    ))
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
