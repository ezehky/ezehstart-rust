use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;

use crate::models::{ActivityAction, ActivityLog};

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    action: Option<ActivityAction>,
}

pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let mut query = ActivityLog::query().with(ActivityLog::user);

    if let Some(action) = filters.action {
        query = query.filter(ActivityLog::action.eq(action));
    }

    let logs = query
        .latest(ActivityLog::created_at)
        .order_by(ActivityLog::id.desc())
        .paginate(25)
        .await?;

    Ok(inertia::render("admin/activity/Index", props! { logs, filters }))
}
