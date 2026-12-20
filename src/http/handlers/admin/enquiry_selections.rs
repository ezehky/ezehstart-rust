use laravel::prelude::*;

use crate::actions::enquiries;
use crate::http::handlers::admin::enquiries::{COLUMNS, Filters, listing};
use crate::models::{ActivityAction, ActivityLog, User};
use crate::tables::{Selection, Table, TableState};

/// Delete the ticked enquiries, each through `enquiries::delete` so senders and CVs are pruned
/// exactly as a single delete prunes them.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    Query(selection): Query<Selection>,
    request: Request,
) -> laravel::Result<Redirect> {
    let table = Table::new("enquiries", COLUMNS, state, &admin);
    let chosen = selection
        .targets(table.apply(listing(&filters), "created_at"))?
        .get()
        .await?;
    let count = chosen.len();

    for enquiry in chosen {
        enquiries::delete(enquiry).await?;
    }

    ActivityLog::entry(
        ActivityAction::EnquiryDelete,
        format!("Deleted {count} enquiries at once."),
    )
    .by(&admin)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", format!("Deleted {count} enquiries.")))
}
