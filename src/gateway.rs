//! `cashondelivery` in the storefront's payment gateway registry
//! (`rusty_register::payment::gateways`). Registered whenever the provider is; checkout lists it
//! only while [`method::is_available`] holds for the visitor's cart.

use std::sync::Arc;

use laravel::container::Registrar;
use rusty_register::checkout::cart::Cart;
use rusty_register::models::sales::Order;
use rusty_register::payment::gateways::{self, Gateway, GatewayFuture, Listing};
use rusty_register::product::data::to_number;
use rusty_register::support::core::config::is_truthy;
use rusty_register::support::routes;

use crate::{lang, method};

/// Adds the method to the application's registry.
pub fn register(app: &Registrar) {
    gateways::register(app, Arc::new(CashOnDeliveryGateway));
}

/// Cash on delivery as the core's checkout sees it.
pub struct CashOnDeliveryGateway;

impl Gateway for CashOnDeliveryGateway {
    fn code(&self) -> &str {
        method::CODE
    }

    fn is_available<'a>(&'a self, cart: &'a Cart) -> GatewayFuture<'a, bool> {
        Box::pin(method::is_available(cart))
    }

    fn listing(&self) -> GatewayFuture<'_, Listing> {
        Box::pin(listing())
    }

    /// The storefront's order confirmation. Nothing is paid now and no operator is called: the
    /// order waits, as placed, for the money collected on delivery.
    fn checkout_redirect<'a>(&'a self, order: &'a Order) -> GatewayFuture<'a, String> {
        Box::pin(async move {
            let paid_with = order.payment().first().await?.map(|payment| payment.method);

            if paid_with.as_deref() != Some(method::CODE) {
                return Err(laravel::Error::msg(format!(
                    "order {} is not paid with {}",
                    order.id,
                    method::CODE
                )));
            }

            success_url()
        })
    }
}

/// The storefront's standard order confirmation.
pub fn success_url() -> laravel::Result<String> {
    routes::url("shop.checkout.onepage.success", Vec::new())
}

/// The title, description, logo and sort order of the admin configuration, for the current
/// channel and locale.
pub async fn listing() -> laravel::Result<Listing> {
    let title = Some(method::setting_text("title").await?)
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| lang::get("title"));

    Ok(Listing {
        title,
        description: method::setting_text("description").await?,
        image: logo().await?,
        sort: to_number(&method::setting("sort").await?).unwrap_or_default() as i64,
    })
}

/// The logo uploaded in the admin configuration, else the bundled one.
pub async fn logo() -> laravel::Result<String> {
    let image = method::setting("image").await?;

    if is_truthy(&image) {
        return laravel::storage::url(&rusty_register::support::core::config::display(&image)).await;
    }

    Ok(laravel::url::vendor_asset(method::ASSETS, method::LOGO))
}
