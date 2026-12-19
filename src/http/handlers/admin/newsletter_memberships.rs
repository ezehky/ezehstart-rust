use laravel::prelude::*;

use crate::actions::newsletter;
use crate::models::{ActivityAction, ActivityLog, NewsletterSubscriber, User};

/// Put an address back on the list.
pub async fn store(
    Authenticated(admin): Authenticated<User>,
    newsletter_subscriber: NewsletterSubscriber,
    request: Request,
) -> laravel::Result<Redirect> {
    let subscriber = newsletter::subscribe(&newsletter_subscriber.email, None).await?;

    ActivityLog::entry(
        ActivityAction::NewsletterSubscribe,
        format!("Put {} back on the newsletter.", subscriber.email),
    )
    .by(&admin)
    .on("newsletter_subscriber", subscriber.id)
    .from(&request)
    .save()
    .await?;

    Ok(Redirect::back().with("status", format!("{} is back on the list.", subscriber.email)))
}

pub async fn destroy(
    Authenticated(admin): Authenticated<User>,
    mut newsletter_subscriber: NewsletterSubscriber,
    request: Request,
) -> laravel::Result<Redirect> {
    if newsletter::unsubscribe(&mut newsletter_subscriber).await? {
        ActivityLog::entry(
            ActivityAction::NewsletterUnsubscribe,
            format!("Took {} off the newsletter.", newsletter_subscriber.email),
        )
        .by(&admin)
        .on("newsletter_subscriber", newsletter_subscriber.id)
        .from(&request)
        .save()
        .await?;
    }

    Ok(Redirect::back().with(
        "status",
        format!("{} will not get the newsletter.", newsletter_subscriber.email),
    ))
}
