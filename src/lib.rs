//! Cash on delivery for Rusty Register: the `cashondelivery` payment method, offered only for
//! carts whose every item ships, with its instructions, its section of the admin configuration
//! and the optional invoice of the orders it takes. Off until `CASH_ON_DELIVERY_ENABLED` is set.
//!
//! ```no_run
//! # use laravel::Application;
//! Application::configure().with_providers(|providers| {
//!     providers.add(rusty_register::RustyRegisterServiceProvider);
//!     providers.add(rusty_register_cash_on_delivery::CashOnDeliveryServiceProvider);
//! });
//! ```
//!
//! The method is offline: no operator is called, and placing an order records no payment. The
//! shopper lands on the storefront's order confirmation, and the money is collected on delivery.

pub mod config;
pub mod gateway;
pub mod invoices;
pub mod lang;
pub mod method;
pub mod system_config;

mod provider;

pub use config::CashOnDeliveryConfig;
pub use provider::CashOnDeliveryServiceProvider;
