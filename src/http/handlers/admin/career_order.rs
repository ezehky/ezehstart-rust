use laravel::model::update;
use laravel::prelude::*;

use crate::models::{ActivityAction, ActivityLog, CareerOpening, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CareerOrder {
    /// Every role's id, in the order /careers should show them.
    #[validate(required, max_items(500))]
    ids: Vec<u64>,
}

/// Number the roles in the order given, from scratch every time: two rows with the same number
/// would otherwise never come apart. An id that isn't a role is ignored.
pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<CareerOrder>().await?;

    laravel::db::transaction(async |_| {
        for (position, id) in form.ids.iter().enumerate() {
            update!(CareerOpening::query().filter(CareerOpening::id.eq(*id)) {
                flow_order: position as u32,
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    ActivityLog::entry(ActivityAction::CareerUpdate, "Reordered the roles.")
        .by(&admin)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Order saved."))
}
