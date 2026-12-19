use laravel::inertia::{self, HttpResponse};
use laravel::prelude::*;
use laravel::validation::invalid;

use crate::actions::subscriptions;
use crate::models::{PaymentVendor, SubscriptionPlanPrice, User};

#[laravel::input]
#[validate(authenticated)]
pub struct CheckoutForm {
    #[validate(required, exists(SubscriptionPlanPrice::id))]
    price_id: u64,
    #[validate(required, max_length(40))]
    vendor: String,
}

/// Open the vendor's checkout for a plan's first period. The subscription starts only once the
/// vendor confirms that payment.
pub async fn store(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<HttpResponse> {
    let form = request.validate::<CheckoutForm>().await?;

    let Some(vendor) = PaymentVendor::from_key(&form.vendor) else {
        invalid!(vendor => "Choose one of the payment methods offered.");
    };
    let price = SubscriptionPlanPrice::find_or_fail(form.price_id).await?;

    match subscriptions::subscribe(&user, &price, vendor).await? {
        Ok(started) => inertia::location(&started.url),
        Err(reason) => invalid!(price_id => reason),
    }
}
