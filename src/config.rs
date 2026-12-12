//! The `CASH_ON_DELIVERY_*` settings. The method's title, description, logo, instructions, sort
//! order and invoicing stay in the admin configuration (`sales.payment_methods.cashondelivery`),
//! where stores already keep them; the environment only decides whether the package offers it.

use laravel::config::Section;

/// Whether the store offers cash on delivery at all, and the instructions it shows by default.
#[derive(Clone, Debug, Section)]
pub struct CashOnDeliveryConfig {
    /// Offer the method. Off by default, so a store can install the package before offering it;
    /// the admin configuration's own status switch applies on top of it.
    #[env("CASH_ON_DELIVERY_ENABLED", default = false)]
    pub enabled: bool,

    /// The instructions shown with the method (on the order page and in its emails) while the
    /// admin configuration has none of its own.
    #[env("CASH_ON_DELIVERY_INSTRUCTIONS")]
    pub instructions: Option<String>,
}

impl CashOnDeliveryConfig {
    /// The current application's settings.
    pub fn current() -> Self {
        laravel::config().section::<Self>().clone()
    }

    /// The default instructions, when they hold more than whitespace.
    pub fn default_instructions(&self) -> Option<&str> {
        self.instructions
            .as_deref()
            .map(str::trim)
            .filter(|instructions| !instructions.is_empty())
    }
}
