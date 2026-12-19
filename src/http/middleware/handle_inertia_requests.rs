use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{currencies, impersonation, policies};
use crate::models::{PolicyType, SiteConfig, User};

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

        // A member owes consent again after a new version is published; impersonation never accepts for them...
        let outstanding_policies: Vec<_> = match &user {
            Some(user) if !user.is_admin() && impersonating.is_none() => policies::outstanding_for(user)
                .await?
                .into_iter()
                .map(|policy| json!({ "title": policy.title, "href": policy.url(), "version": policy.version }))
                .collect(),
            _ => Vec::new(),
        };

        // The tag never runs in a workspace (only the public layouts mount it) or during an impersonation...
        let analytics = match &impersonating {
            None => config.site.measurement_id(),
            Some(_) => None,
        };
        let cookie_banner = config
            .site
            .cookie_banner
            .then(|| json!({ "consent": config.site.asks_for_consent() }));

        let active_currencies = currencies::active().await?;
        let currency = currencies::for_user(&active_currencies, user.as_ref());

        Ok(props! {
            name => config.general.name,
            auth => json!({ "user": user, "gates": gates }),
            currency,
            status => session.and_then(|session| session.get::<String>("status")),
            impersonating,
            accountDeletion => config.accounts.deletion,
            outstandingPolicies => outstanding_policies,
            analytics,
            cookieBanner => cookie_banner,
            legalPages => PolicyType::ALL
                .map(|policy_type| json!({ "label": policy_type.default_title(), "href": policy_type.path() })),
        })
    }

    fn configure(&self, config: inertia::Config) -> inertia::Config {
        config.encrypt_history(true)
    }

    fn error_page(&self) -> Option<&str> {
        Some("Error")
    }
}
