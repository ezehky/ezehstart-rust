use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::actions::newsletter;

/// The link at the foot of every newsletter and campaign. Signed, so it works from the inbox
/// without signing in, and nobody can unsubscribe an address they merely know.
pub async fn show(Params(email): Params<String>) -> laravel::Result<Page> {
    let subscriber = newsletter::opt_out(&email).await?;

    head::merge(Head::new().title("Unsubscribed").hidden_from_robots());

    Ok(inertia::render(
        "site/Unsubscribed",
        props! { email => subscriber.email },
    ))
}

/// One-click unsubscribe (RFC 8058): the mail client posts to the List-Unsubscribe address.
pub async fn store(Params(email): Params<String>) -> laravel::Result<&'static str> {
    newsletter::opt_out(&email).await?;

    Ok("Unsubscribed.")
}
