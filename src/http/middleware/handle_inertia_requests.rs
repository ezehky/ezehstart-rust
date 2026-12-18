use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::impersonation;
use crate::models::{SiteConfig, User};

pub struct HandleInertiaRequests;

impl inertia::Middleware for HandleInertiaRequests {
    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user: Option<User> = request.user().await?;
        let config = SiteConfig::load().await?;

        // The sidebar shows only what this account's gates reach; the routes check again...
        let gates = match &user {
            Some(user) => user.gate_map().await?,
            None => Default::default(),
        };

        let session = request.session().ok();

        let impersonating = match session {
            Some(session) if impersonation::is_impersonating(session) => Some(json!({
                "minutesRemaining": impersonation::minutes_remaining(session),
            })),
            _ => None,
        };

        Ok(props! {
            name => config.general.name,
            auth => json!({ "user": user, "gates": gates }),
            status => session.and_then(|session| session.get::<String>("status")),
            impersonating,
            accountDeletion => config.accounts.deletion,
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
