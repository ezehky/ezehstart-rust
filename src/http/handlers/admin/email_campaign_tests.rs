use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::email_campaigns::{self, MAX_TEST};
use crate::models::{EmailCampaign, User};

#[laravel::input]
#[validate(authenticated)]
pub struct TestForm {
    #[validate(required, max_length(1000))]
    emails: String,
}

/// Sends the saved campaign, so save before testing.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    campaign: EmailCampaign,
    request: Request,
) -> laravel::Result<Redirect> {
    let form = request.validate::<TestForm>().await?;
    let emails: Vec<String> = form
        .emails
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|email| !email.is_empty())
        .map(str::to_owned)
        .collect();
    let valid = email_campaigns::valid_emails(&emails);
    if valid.is_empty() {
        invalid!(emails => "Enter at least one valid address.");
    }
    if valid.len() > MAX_TEST {
        invalid!(emails => format!("A test goes to at most {MAX_TEST} addresses."));
    }

    let sent = email_campaigns::send_test(&admin, &campaign, &valid, &request).await?;

    Ok(Redirect::back().with(
        "status",
        match sent {
            0 => "The test could not be sent. Check Email settings > Delivery.".to_owned(),
            1 => "The test has been sent.".to_owned(),
            n => format!("The test has been sent to {n} addresses."),
        },
    ))
}
