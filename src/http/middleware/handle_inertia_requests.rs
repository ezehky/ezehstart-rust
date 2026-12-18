use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{SiteConfig, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let site = SiteConfig::load().await?.general;

        // The sidebar shows only what this account's gates reach; the routes check again...
        let gates = match &user {
            Some(user) => user.gate_map().await?,
            None => Default::default(),
        };

        Ok(props! {
            name => site.name,
            auth => json!({ "user": user, "gates": gates }),
            status => request.session().ok().and_then(|session| session.get::<String>("status")),
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
