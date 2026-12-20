use laravel::prelude::*;

use crate::actions::email_campaigns;
use crate::http::handlers::admin::email_campaigns::{COLUMNS, Filters, listing};
use crate::models::{CampaignStatus, EmailCampaign, User};
use crate::tables::{Selection, Table, TableState};

/// Delete the ticked campaigns through `email_campaigns::delete`, which logs each one. A campaign
/// that is sending is left out rather than failing the rest.
pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    Query(filters): Query<Filters>,
    Query(state): Query<TableState>,
    Query(selection): Query<Selection>,
    request: Request,
) -> laravel::Result<Redirect> {
    let table = Table::new("email_campaigns", COLUMNS, state, &admin);
    let chosen = selection
        .targets(table.apply(listing(&filters), "created_at"))?
        .filter(EmailCampaign::status.ne(CampaignStatus::Sending))
        .get()
        .await?;
    let count = chosen.len();

    for campaign in chosen {
        email_campaigns::delete(&admin, campaign, &request).await?;
    }

    Ok(Redirect::back().with("status", format!("Deleted {count} campaign(s).")))
}
