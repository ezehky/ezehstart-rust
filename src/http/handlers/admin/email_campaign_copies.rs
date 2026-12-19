use laravel::prelude::*;

use crate::actions::email_campaigns;
use crate::models::{EmailCampaign, User};

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    campaign: EmailCampaign,
    request: Request,
) -> laravel::Result<Redirect> {
    let copy = email_campaigns::duplicate(&admin, &campaign, &request).await?;

    Ok(Redirect::to(format!("/app-splash/campaigns/{}/edit", copy.id))
        .with("status", "A new draft has been made from it."))
}
