use laravel::head::schema::Organization;
use laravel::head::{self, Head};
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde_json::json;

use crate::models::{CareerOpening, EnquiryType, Faq, FaqType, SiteConfig};

/// What a link may pick for the form. Both arrive from a URL anybody can edit, so neither is
/// trusted: an unknown type is dropped, and a role only counts while it is open.
#[laravel::query]
pub struct Preselect {
    #[serde(rename = "type")]
    #[validate(max_length(40))]
    kind: Option<String>,
    #[validate(max_length(191))]
    role: Option<String>,
}

pub async fn show(Query(preselect): Query<Preselect>) -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;

    head::merge(
        Head::new()
            .title("Contact")
            .description(format!(
                "Write to {}: a question, a partnership, or a job application.",
                config.general.name
            ))
            .schema(
                Organization::new()
                    .name(&config.general.name)
                    .url(laravel::url::to("/")),
            ),
    );

    let openings = openings().await?;
    let role = preselect
        .role
        .as_deref()
        .and_then(|slug| openings.iter().find(|opening| opening.slug == slug));
    // A role in the link means an application whatever the type says: only an Apply button
    // puts one there.
    let kind = match role {
        Some(_) => Some(EnquiryType::JobApplication),
        None => preselect
            .kind
            .and_then(|kind| serde_json::from_value::<EnquiryType>(json!(kind)).ok()),
    };

    Ok(inertia::render(
        "site/Contact",
        props! {
            types => EnquiryType::ALL
                .iter()
                .map(|kind| json!({
                    "value": kind,
                    "description": kind.description(),
                    "asksForRole": kind.asks_for_role(),
                }))
                .collect::<Vec<_>>(),
            openings => openings
                .iter()
                .map(|opening| json!({ "id": opening.id, "title": opening.title }))
                .collect::<Vec<_>>(),
            selected => json!({ "type": kind, "role": role.map(|opening| opening.id) }),
            locations => config.site.contact_locations(),
            faqs => Faq::shown(FaqType::General).await?.into_iter().take(6).collect::<Vec<_>>(),
        },
    ))
}

pub async fn openings() -> laravel::Result<Vec<CareerOpening>> {
    CareerOpening::query()
        .filter(CareerOpening::active())
        .order_by(CareerOpening::flow_order)
        .order_by(CareerOpening::title)
        .get()
        .await
}
