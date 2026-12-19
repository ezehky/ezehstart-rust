use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::{gateways, ledger};
use crate::models::{PaymentVendor, PaymentWebhook, SiteConfig, WebhookStatus};

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    status: Option<WebhookStatus>,
    #[validate(max_length(100))]
    search: Option<String>,
}

/// Which vendors are configured, each one's fee, and every webhook received. Keys are never
/// shown: only whether each vendor has them.
pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let config = SiteConfig::load().await?;
    let available = gateways::available();
    let default_vendor = gateways::keys().default_vendor;

    let vendors: Vec<_> = PaymentVendor::GATEWAYS
        .into_iter()
        .map(|vendor| {
            let terms = config.payments.fees.get(vendor.key()).copied().unwrap_or_default();

            json!({
                "key": vendor.key(),
                "label": vendor.label(),
                "configured": gateways::is_configured(vendor),
                "available": available.contains(&vendor),
                "default": vendor.key() == default_vendor,
                "webhookUrl": laravel::url::to(&format!("/webhooks/payments/{}", vendor.key())),
                "fee": {
                    "percent": format_percent(terms.percent_bps),
                    "flat": ledger::money(terms.flat as i64),
                    "cap": ledger::money(terms.cap as i64),
                },
            })
        })
        .collect();

    let mut query = PaymentWebhook::query().order_by(PaymentWebhook::id.desc());

    if let Some(status) = filters.status {
        query = query.filter(PaymentWebhook::status.eq(status));
    }

    if let Some(search) = filters
        .search
        .as_deref()
        .map(str::trim)
        .filter(|search| !search.is_empty())
    {
        query = query.filter(PaymentWebhook::reference.contains(search) | PaymentWebhook::event_name.contains(search));
    }

    let page = query.paginate(25).await?.with_query_string();
    let webhooks = page.map(|webhook| {
        json!({
            "id": webhook.id,
            "vendor": webhook.vendor.label(),
            "event_name": webhook.event_name,
            "reference": webhook.reference,
            "status": webhook.status,
            "status_label": webhook.status.label(),
            "retryable": webhook.status.is_retryable(),
            "attempts": webhook.attempts,
            "last_error": webhook.last_error,
            "created_at": webhook.created_at,
        })
    });

    Ok(inertia::render(
        "admin/Payments",
        props! {
            vendors,
            webhooks,
            filters,
            statuses => WebhookStatus::ALL.map(|status| json!({ "value": status, "label": status.label() })),
        },
    ))
}

pub fn format_percent(bps: u32) -> String {
    let whole = bps / 100;
    let fraction = bps % 100;

    match fraction {
        0 => whole.to_string(),
        fraction if fraction % 10 == 0 => format!("{whole}.{}", fraction / 10),
        fraction => format!("{whole}.{fraction:02}"),
    }
}
