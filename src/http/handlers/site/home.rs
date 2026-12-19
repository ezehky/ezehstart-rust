use laravel::head::schema::Organization;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

use crate::actions::blog;
use crate::http::handlers::site;
use crate::models::{Faq, FaqType, SiteConfig};

/// The front page. Each section renders nothing when handed nothing, so an untouched install
/// shows no empty accordion.
pub async fn show() -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;

    head::merge(
        Head::new().schema(
            Organization::new()
                .name(&config.general.name)
                .url(laravel::url::to("/")),
        ),
    );

    let mut latest = Vec::new();
    for post in blog::published().limit(3).get().await? {
        latest.push(site::blog::card(&post, &config.general.name).await?);
    }

    Ok(inertia::render(
        "site/Home",
        props! {
            faqs => Faq::shown(FaqType::General).await?,
            locations => config.site.contact_locations(),
            canRegister => config.security.registration,
            latestPosts => latest,
        },
    ))
}
