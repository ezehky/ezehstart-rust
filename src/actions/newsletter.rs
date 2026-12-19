//! The mailing list. Signing up records an address, never an account, and links it to a member
//! when one has that address. Unsubscribing keeps the row so a later sign-up brings the same
//! row back, and the signed link in every newsletter unsubscribes without signing in. The link
//! names the address rather than a row, so a campaign can carry it to somebody who never signed
//! up: following it records the opt-out, which every campaign audience then respects.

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

pub fn unsubscribe_url(email: &str) -> laravel::Result<String> {
    Ok(url::signed_route(newsletter_unsubscribe::show, normalize(email))?.to_string())
}

/// The opt-out behind the link: the row is made, already unsubscribed, when there was none.
pub async fn opt_out(email: &str) -> laravel::Result<NewsletterSubscriber> {
    let email = normalize(email);

    let mut subscriber = match find(&email).await? {
        Some(subscriber) => subscriber,
        None => {
            let user_id = member_id(&email).await?;
            match create!(NewsletterSubscriber {
                email: &email,
                user_id,
                unsubscribed_at: Some(laravel::now()),
            })
            .await
            {
                Ok(subscriber) => return Ok(subscriber),
                Err(error) => find(&email).await?.ok_or(error)?,
            }
        }
    };

    unsubscribe(&mut subscriber).await?;

    Ok(subscriber)
}

/// Addresses that asked to hear nothing more, for leaving them out of a campaign.
pub async fn opted_out() -> laravel::Result<std::collections::HashSet<String>> {
    Ok(NewsletterSubscriber::query()
        .filter(NewsletterSubscriber::unsubscribed_at.is_not_null())
        .pluck(NewsletterSubscriber::email)
        .await?
        .into_iter()
        .collect())
}

/// An erased account takes its address off the list with it, linked or not.
pub async fn forget(user: &User) -> laravel::Result<()> {
    NewsletterSubscriber::query()
        .filter(NewsletterSubscriber::user_id.eq(user.id) | NewsletterSubscriber::email.eq(normalize(&user.email)))
        .delete()
        .await?;

    Ok(())
}
