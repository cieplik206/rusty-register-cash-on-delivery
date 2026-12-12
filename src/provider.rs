//! The service provider a store registers to install the package.

use laravel::config::{Config, Env};
use laravel::container::{Container, Registrar};
use laravel::foundation::ServiceProvider;

use crate::{gateway, method, system_config};

/// Adds cash on delivery to checkout and to the admin panel: the gateway, its configuration
/// section and metadata, its logo and its invoice listener. The method is offered only once
/// `CASH_ON_DELIVERY_ENABLED` is set and the admin configuration has it switched on.
pub struct CashOnDeliveryServiceProvider;

impl ServiceProvider for CashOnDeliveryServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        app.discover(env!("CARGO_CRATE_NAME"));
        app.routing().assets(method::ASSETS, laravel::embed!("public"));

        gateway::register(app);
    }

    async fn boot(&self, _app: &Container) -> laravel::Result<()> {
        method::register_metadata();
        system_config::register();

        Ok(())
    }
}
