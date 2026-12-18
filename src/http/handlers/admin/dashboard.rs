use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{ActivityLog, User, UserType};

pub async fn show() -> laravel::Result<Page> {
    let members = User::query().filter(User::user_type.eq(UserType::User)).count().await?;
    let admins = User::query()
        .filter(User::user_type.eq(UserType::Admin))
        .count()
        .await?;
    let unverified = User::query()
        .filter(User::user_type.eq(UserType::User) & User::email_verified_at.is_null())
        .count()
        .await?;
    let joined_this_week = User::query()
        .filter(User::user_type.eq(UserType::User))
        .filter(User::created_at.gt(laravel::now() - 7.days()))
        .count()
        .await?;

    let recent_activity = ActivityLog::query()
        .with(ActivityLog::user)
        .latest(ActivityLog::created_at)
        .order_by(ActivityLog::id.desc())
        .limit(8)
        .get()
        .await?;

    Ok(inertia::render(
        "admin/Dashboard",
        props! {
            stats => props! { members, admins, unverified, joinedThisWeek => joined_this_week },
            recentActivity => recent_activity,
        },
    ))
}
