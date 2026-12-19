use laravel::inertia::{self, Props, props};
use laravel::prelude::*;
use serde_json::json;

use crate::actions::{brand_colour, currencies, impersonation, policies};
use crate::models::{Announcement, PolicyType, SiteConfig, User};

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

        // Only the public pages show the popup and the footer form; a workspace never asks.
        let public = !request.path().starts_with("/app");
        let newsletter = config.newsletter.clone();
        let footer_newsletter = public && newsletter.shows_footer();
        let popup = match public {
            true => popup(&config).await?,
            false => None,
        };

        // Read by the root view, which only renders on a full page load; generated from a
        // normalised hex, so it holds nothing a visitor typed.
        laravel::view::share("brand_styles", brand_colour::styles(&config.brand));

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
            footerNewsletter => footer_newsletter,
            popup,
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

/// The latest live announcement, or failing one the plain newsletter sign-up while its own popup
/// switch is on. A form that refuses every address is worse than none, so the announcement only
/// carries the form while sign-ups are open.
async fn popup(config: &SiteConfig) -> laravel::Result<Option<serde_json::Value>> {
    let newsletter = &config.newsletter;
    let delay = newsletter.popup_delay();

    let Some(announcement) = Announcement::current().await? else {
        return Ok(newsletter
            .shows_popup()
            .then(|| json!({ "key": "newsletter", "delay": delay, "newsletter": true, "layout": "stacked" })));
    };

    let image = match announcement.image_id {
        Some(id) => match crate::models::Image::find(id).await? {
            Some(image) => Some(json!({ "url": image.url().await?, "alt": image.alt_text.unwrap_or(image.title) })),
            None => None,
        },
        None => None,
    };
    let shows_newsletter = announcement.show_newsletter && newsletter.enabled;

    Ok(Some(json!({
        "key": announcement.dismiss_key(),
        "delay": delay,
        "title": announcement.title,
        "body": announcement.body,
        "image": image,
        "icon": if image.is_none() { announcement.icon.clone() } else { None },
        "link_url": announcement.link_url,
        "link_label": announcement.link_label,
        "newsletter": shows_newsletter,
        "layout": announcement.layout,
    })))
}
