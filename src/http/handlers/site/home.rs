use laravel::head::schema::Organization;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};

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

    Ok(inertia::render(
        "site/Home",
        props! {
            faqs => Faq::shown(FaqType::General).await?,
            locations => config.site.contact_locations(),
            canRegister => config.security.registration,
        },
    ))
}
