use laravel::config::app::Environment;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::{gateways, payments};
use crate::models::PaymentVendor;

/// A vendor's server-to-server notice. Checked, stored and queued here; worked off the request
/// cycle, so the vendor gets its 200 straight away.
pub async fn store(Params(vendor): Params<String>, request: Request) -> laravel::Result<Response> {
    // Unknown or unconfigured is a 404, not a 401: there's nothing here to authenticate against...
    let vendor = PaymentVendor::from_key(&vendor)
        .filter(|vendor| gateways::is_configured(*vendor))
        .or_abort(404)?;
    let body = request.content().map(|body| body.to_vec()).unwrap_or_default();

    if must_verify() && !gateways::verify_webhook(vendor, &body, &request).await {
        tracing::warn!(vendor = vendor.key(), "payment webhook refused: invalid signature");

        return Ok((StatusCode::UNAUTHORIZED, Json(json!({ "status": "refused" }))).into_response());
    }

    let payload: Value = serde_json::from_slice(&body).unwrap_or_default();

    if !payload.as_object().is_some_and(|object| !object.is_empty()) {
        return Ok((StatusCode::BAD_REQUEST, Json(json!({ "status": "empty" }))).into_response());
    }

    let webhook = payments::receive_webhook(vendor, &body, payload).await?;

    Ok(Json(json!({ "status": if webhook.is_some() { "queued" } else { "duplicate" } })).into_response())
}

/// Switching verification off is honoured only locally or under test; anywhere else it is
/// ignored, because an unsigned webhook is anybody telling the ledger they paid.
fn must_verify() -> bool {
    if gateways::keys().verify_webhook_signature {
        return true;
    }

    let environment = &laravel::config().app.env;
    if matches!(environment, Environment::Local | Environment::Testing) {
        return false;
    }

    tracing::error!("PAYMENTS_WEBHOOK_VERIFY_SIGNATURE is off outside local/testing; signatures are still checked.");

    true
}
