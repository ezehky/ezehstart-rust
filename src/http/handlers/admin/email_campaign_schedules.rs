use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::invalid;

use crate::actions::email_campaigns;
use crate::models::{EmailCampaign, User};

#[laravel::input]
#[validate(authenticated)]
pub struct ScheduleForm {
    /// Empty sends on the sweep's next run, within the minute.
    scheduled_at: Option<Timestamp>,
}

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    mut campaign: EmailCampaign,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<ScheduleForm>().await?;
    let now = laravel::now().timestamp();
    let at = form.scheduled_at.unwrap_or(now);
    if form.scheduled_at.is_some() && at < now {
        invalid!(scheduled_at => "Pick a moment in the future, or send it now.");
    }

    email_campaigns::schedule(&admin, &mut campaign, at, &request).await?;

    Ok(Redirect::to("/app-splash/campaigns").with(
        "status",
        if form.scheduled_at.is_some() {
            "The campaign has been scheduled."
        } else {
            "The campaign is on its way. It starts within the minute."
        },
    ))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    campaign: EmailCampaign,
    request: Request,
) -> laravel::Result<Redirect> {
    let message = match email_campaigns::unschedule(&admin, &campaign, &request).await? {
        true => "The campaign is a draft again.",
        false => "The campaign has already started sending.",
    };

    Ok(Redirect::back().with("status", message))
}
