use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::invalid;

use crate::actions::{captcha, newsletter};
use crate::models::SiteConfig;

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[transform(lowercase)]
    #[validate(required, email, max_length(190))]
    email: String,
    #[serde(default)]
    captcha: Option<String>,
}

/// The footer and popup form. The switch is checked here rather than trusted to the page: a tab
/// opened while sign-ups were on still carries a working form after they're turned off.
pub async fn store(request: Request) -> laravel::Result<Redirect> {
    if !SiteConfig::load().await?.newsletter.enabled {
        invalid!(email => "The newsletter is not accepting sign-ups at the moment.");
    }

    let form = request.validate::<SignUp>().await?;
    captcha::check(form.captcha.as_deref(), &request).await?;

    if rate_limit::attempt(&format!("newsletter:{}", request.ip()), Limit::per(5, 1.minutes()))
        .await?
        .is_err()
    {
        invalid!(email => "Too many sign-ups from here. Please try again in a minute.");
    }

    newsletter::subscribe(&form.email, Some(&request.ip().to_string())).await?;

    Ok(Redirect::back().with("status", "You are on the list. Thank you!"))
}
