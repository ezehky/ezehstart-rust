use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::actions::newsletter;
use crate::models::NewsletterSubscriber;

/// The link at the foot of every newsletter. Signed, so it works from the inbox without signing
/// in, and nobody can unsubscribe an address by guessing its id.
pub async fn show(mut newsletter_subscriber: NewsletterSubscriber) -> laravel::Result<Page> {
    newsletter::unsubscribe(&mut newsletter_subscriber).await?;

    head::merge(Head::new().title("Unsubscribed").hidden_from_robots());

    Ok(inertia::render(
        "site/Unsubscribed",
        props! { email => newsletter_subscriber.email },
    ))
}

/// One-click unsubscribe (RFC 8058): the mail client posts to the List-Unsubscribe address.
pub async fn store(mut newsletter_subscriber: NewsletterSubscriber) -> laravel::Result<&'static str> {
    newsletter::unsubscribe(&mut newsletter_subscriber).await?;

    Ok("Unsubscribed.")
}
