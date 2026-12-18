use laravel::model::update;
use laravel::prelude::*;

use crate::models::{ActivityAction, ActivityLog, Faq, User};

#[laravel::input]
#[validate(authenticated)]
pub struct FaqOrder {
    /// Every question's id, in the order they should be shown...
    #[validate(required, max_items(500))]
    ids: Vec<u64>,
}

/// Number the questions in the order given. An id that isn't a question is ignored.
pub async fn update(Authenticated(admin): Authenticated<User>, request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<FaqOrder>().await?;

    laravel::db::transaction(async |_| {
        for (position, id) in form.ids.iter().enumerate() {
            update!(Faq::query().filter(Faq::id.eq(*id)) {
                flow_order: position as u32,
            })
            .await?;
        }

        Ok(())
    })
    .await?;

    ActivityLog::entry(ActivityAction::FaqUpdate, "Reordered the questions.")
        .by(&admin)
        .from(&request)
        .save()
        .await?;

    Ok(Redirect::back().with("status", "Order saved."))
}
