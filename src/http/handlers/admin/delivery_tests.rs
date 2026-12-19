use laravel::inertia;
use laravel::prelude::*;
use serde_json::json;

use crate::actions::mail_delivery;
use crate::models::{MailProvider, SiteConfig};

#[laravel::input]
#[validate(authenticated)]
pub struct TestForm {
    provider: MailProvider,
    #[transform(lowercase)]
    #[validate(required, email, max_length(190))]
    to: String,
}

/// Sends through the provider on screen, saved or not, and hands back the provider's answer.
pub async fn store(request: Request) -> laravel::Result<Redirect> {
    let form = request.validate::<TestForm>().await?;
    let config = SiteConfig::load().await?;
    let outcome = mail_delivery::send_test(&config, form.provider, &form.to).await;

    inertia::flash(
        "deliveryTest",
        json!({
            "provider": form.provider,
            "ok": outcome.is_ok(),
            "message": match outcome {
                Ok(()) => format!("Sent to {} through {}. Check the inbox, and the spam folder.", form.to, form.provider.label()),
                Err(error) => error,
            },
        }),
    )?;

    Ok(Redirect::back())
}
