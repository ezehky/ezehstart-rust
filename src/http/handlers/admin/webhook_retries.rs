use laravel::prelude::*;

use crate::actions::payments;
use crate::models::{PaymentWebhook, User};

pub async fn store(
    Authenticated(admin): Authenticated<User>,
    webhook: PaymentWebhook,
    request: Request,
) -> laravel::Result<Redirect> {
    payments::retry_webhook(&admin, webhook, &request).await?;

    Ok(Redirect::back().with("status", "The webhook has been queued again."))
}
