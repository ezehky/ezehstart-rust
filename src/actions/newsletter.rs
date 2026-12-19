//! The mailing list. Signing up records an address, never an account, and links it to a member
//! when one has that address. Unsubscribing keeps the row so a later sign-up brings the same
//! row back, and the signed link in every newsletter unsubscribes without signing in.

use laravel::model::{create, update};
use laravel::time::Timestamp;
use laravel::url;

use crate::http::handlers::site::newsletter_unsubscribe;
use crate::models::{NewsletterSubscriber, User};

pub fn normalize(email: &str) -> String {
    email.trim().to_lowercase()
}

pub async fn find(email: &str) -> laravel::Result<Option<NewsletterSubscriber>> {
    NewsletterSubscriber::first_where(NewsletterSubscriber::email.eq(normalize(email))).await
}

async fn member_id(email: &str) -> laravel::Result<Option<u64>> {
    User::query()
        .filter(User::email.eq(email) & User::is_live())
        .value(User::id)
        .await
}

pub async fn subscribe(email: &str, ip_address: Option<&str>) -> laravel::Result<NewsletterSubscriber> {
    let email = normalize(email);

    if let Some(subscriber) = find(&email).await? {
        return resubscribe(subscriber).await;
    }

    let user_id = member_id(&email).await?;
    let created = create!(NewsletterSubscriber {
        email: &email,
        user_id,
        ip_address: ip_address.map(str::to_owned),
    })
    .await;

    // Two sign-ups from the same address at once: the unique index lets one in, and the other
    // finds the row it made.
    match created {
        Ok(subscriber) => Ok(subscriber),
        Err(error) => match find(&email).await? {
            Some(subscriber) => resubscribe(subscriber).await,
            None => Err(error),
        },
    }
}

async fn resubscribe(mut subscriber: NewsletterSubscriber) -> laravel::Result<NewsletterSubscriber> {
    let user_id = match subscriber.user_id {
        Some(id) => Some(id),
        None => member_id(&subscriber.email).await?,
    };

    if !subscriber.subscribed() || user_id != subscriber.user_id {
        update!(subscriber {
            unsubscribed_at: None::<Timestamp>,
            user_id,
        })
        .await?;
    }

    Ok(subscriber)
}

/// Whether anything changed: unsubscribing twice is not a second event.
pub async fn unsubscribe(subscriber: &mut NewsletterSubscriber) -> laravel::Result<bool> {
    if !subscriber.subscribed() {
        return Ok(false);
    }

    update!(subscriber {
        unsubscribed_at: Some(laravel::now()),
    })
    .await?;

    Ok(true)
}

pub fn unsubscribe_url(subscriber: &NewsletterSubscriber) -> laravel::Result<String> {
    Ok(url::signed_route(newsletter_unsubscribe::show, subscriber)?.to_string())
}

/// An erased account takes its address off the list with it, linked or not.
pub async fn forget(user: &User) -> laravel::Result<()> {
    NewsletterSubscriber::query()
        .filter(NewsletterSubscriber::user_id.eq(user.id) | NewsletterSubscriber::email.eq(normalize(&user.email)))
        .delete()
        .await?;

    Ok(())
}
