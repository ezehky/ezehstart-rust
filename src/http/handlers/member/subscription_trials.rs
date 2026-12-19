use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::subscriptions;
use crate::models::{SubscriptionPlan, User};

#[laravel::input]
#[validate(authenticated)]
pub struct TrialForm {
    #[validate(required, exists(SubscriptionPlan::id))]
    plan_id: u64,
}

pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<TrialForm>().await?;
    let plan = SubscriptionPlan::find_or_fail(form.plan_id).await?;

    match subscriptions::start_trial(&user, &plan).await? {
        Ok(_) => Ok(Redirect::back().with(
            "status",
            format!("Your {}-day free trial of {} has started.", plan.trial_days, plan.name),
        )),
        Err(reason) => invalid!(plan_id => reason),
    }
}
