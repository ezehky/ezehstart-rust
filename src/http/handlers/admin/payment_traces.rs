use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use serde::Serialize;
use serde_json::json;

use crate::actions::payment_traces;
use crate::models::{PaymentTrace, PaymentVendor, TraceStep, Transaction};

#[laravel::query]
#[derive(Serialize)]
pub struct Filters {
    vendor: Option<PaymentVendor>,
    step: Option<TraceStep>,
    #[serde(default)]
    failed: bool,
}

/// Every call made to a vendor while tracing is on, newest first, already redacted.
pub async fn index(Query(filters): Query<Filters>) -> laravel::Result<Page> {
    let mut query = PaymentTrace::query()
        .order_by(PaymentTrace::created_at.desc())
        .order_by(PaymentTrace::id.desc());

    if let Some(vendor) = filters.vendor {
        query = query.filter(PaymentTrace::vendor.eq(vendor));
    }
    if let Some(step) = filters.step {
        query = query.filter(PaymentTrace::step.eq(step));
    }
    if filters.failed {
        query = query.filter(PaymentTrace::succeeded.eq(false));
    }

    let page = query.paginate(25).await?.with_query_string();
    let mut references = std::collections::HashMap::new();
    for id in page.items().iter().filter_map(|trace| trace.transaction_id) {
        if let std::collections::hash_map::Entry::Vacant(entry) = references.entry(id) {
            entry.insert(Transaction::find(id).await?.map(|transaction| transaction.reference));
        }
    }

    let traces = page.map(|trace| {
        json!({
            "id": trace.id,
            "vendor": trace.vendor.label(),
            "step": trace.step.label(),
            "method": trace.method,
            "endpoint": trace.endpoint,
            "http_status": trace.http_status,
            "duration_ms": trace.duration_ms,
            "succeeded": trace.succeeded,
            "message": trace.message,
            "reference": trace.transaction_id.and_then(|id| references.get(&id).cloned().flatten()),
            "context": trace.context.map(|context| context.0),
            "created_at": trace.created_at,
        })
    });

    Ok(inertia::render(
        "admin/PaymentTraces",
        props! {
            traces,
            filters,
            enabled => payment_traces::enabled(),
            retentionDays => payment_traces::retention_days(),
            vendors => PaymentVendor::GATEWAYS.map(|vendor| json!({ "value": vendor, "label": vendor.label() })),
            steps => [
                TraceStep::Authenticate, TraceStep::Initialize, TraceStep::Verify, TraceStep::Webhook,
                TraceStep::Refund, TraceStep::Subscription, TraceStep::Subaccount, TraceStep::Health,
            ]
            .map(|step| json!({ "value": step, "label": step.label() })),
        },
    ))
}
