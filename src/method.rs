//! The `cashondelivery` method: its metadata in the core's `payment_methods` configuration, its
//! settings from the admin configuration, and which carts it accepts.

use rusty_register::checkout::cart::Cart;
use rusty_register::models::checkout::Cart as CartModel;
use rusty_register::models::product::Product;
use rusty_register::product::types;
use rusty_register::support::core::{self, config};
use serde_json::{Map, Value, json};

use crate::CashOnDeliveryConfig;

/// The code carts and orders store; unchanged from the core's built-in method, so the orders it
/// took keep their method.
pub const CODE: &str = "cashondelivery";

/// The package's asset namespace (`/vendor/cashondelivery/...`).
pub const ASSETS: &str = "cashondelivery";

/// The bundled logo, under `public/`.
pub const LOGO: &str = "images/cash-on-delivery.png";

/// The admin configuration's group of the method.
pub const SETTINGS_KEY: &str = "sales.payment_methods.cashondelivery";

/// The field of the instructions, and the title they are shown under.
pub const INSTRUCTIONS_FIELD: &str = "instructions";
pub const INSTRUCTIONS_TITLE: &str = "admin::app.configuration.index.sales.payment-methods.instructions";

/// The settings of the core's former built-in method that fall back to a default while the store
/// has none of its own.
const DEFAULT_KEYS: [&str; 6] = ["code", "title", "description", "active", "generate_invoice", "sort"];

/// The built-in method's defaults (`config('payment_methods.cashondelivery')`).
fn default_value(key: &str) -> Value {
    match key {
        "code" => json!(CODE),
        "title" | "description" => json!("Cash On Delivery"),
        "active" => json!(true),
        "generate_invoice" => json!(false),
        "sort" => json!(7),
        _ => Value::Null,
    }
}

/// `payment_methods.cashondelivery` as the package registers it: what the application already
/// holds there merged with the method's defaults, marked offline and naming its instructions,
/// never with a `class` (the core's built-in method stays out of checkout) and never a secret.
pub fn metadata(existing: Option<&Value>, config: &CashOnDeliveryConfig) -> Value {
    let mut metadata = match existing {
        Some(Value::Object(existing)) => existing.clone(),
        _ => Map::new(),
    };

    metadata.remove("class");

    for key in DEFAULT_KEYS {
        if metadata.get(key).is_none_or(Value::is_null) {
            metadata.insert(key.to_owned(), default_value(key));
        }
    }

    metadata.insert("code".to_owned(), json!(CODE));
    metadata.insert("offline".to_owned(), json!(true));
    metadata.insert("instructions_field".to_owned(), json!(INSTRUCTIONS_FIELD));
    metadata.insert("instructions_title".to_owned(), json!(INSTRUCTIONS_TITLE));

    if let Some(instructions) = config.default_instructions() {
        metadata.insert(INSTRUCTIONS_FIELD.to_owned(), json!(instructions));
    }

    Value::Object(metadata)
}

/// Registers the metadata in the running application's configuration.
pub fn register_metadata() {
    let path = format!("payment_methods.{CODE}");
    let merged = metadata(config::get(&path), &CashOnDeliveryConfig::current());

    config::set(&path, merged);
}

/// `core()->getConfigData('sales.payment_methods.cashondelivery.{field}')`: the store's value for
/// the current channel and locale, else the registered default.
pub async fn setting(field: &str) -> laravel::Result<Value> {
    Ok(core::load().await?.config_data(&format!("{SETTINGS_KEY}.{field}")))
}

/// [`setting`] as text, empty when unset.
pub async fn setting_text(field: &str) -> laravel::Result<String> {
    Ok(config::display(&setting(field).await?))
}

/// Whether the store offers the method: switched on in the environment and in the admin
/// configuration of the current channel.
pub async fn is_enabled() -> laravel::Result<bool> {
    Ok(CashOnDeliveryConfig::current().enabled && config::is_truthy(&setting("active").await?))
}

/// Whether the visitor's cart may be paid on delivery: the method is enabled and the cart holds
/// only products that ship.
pub async fn is_available(cart: &Cart) -> laravel::Result<bool> {
    if !is_enabled().await? {
        return Ok(false);
    }

    match cart.get_cart().await? {
        Some(model) => accepts(&model).await,
        None => Ok(false),
    }
}

/// Port of `Cart::hasOnlyStockableItems` as the built-in method read it, stricter on what it
/// cannot see: an empty cart, an item whose product is gone, and any downloadable, virtual or
/// booking product (a digital or mixed cart) are refused.
pub async fn accepts(cart: &CartModel) -> laravel::Result<bool> {
    let items = cart.items().get().await?;

    if items.is_empty() {
        return Ok(false);
    }

    for item in items {
        let Some(product) = Product::find(item.product_id).await? else {
            return Ok(false);
        };

        let item_type = item.r#type.as_deref().unwrap_or(&product.r#type);

        if !types::is_stockable(&product.r#type) || !types::is_stockable(item_type) {
            return Ok(false);
        }
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enabled(instructions: Option<&str>) -> CashOnDeliveryConfig {
        CashOnDeliveryConfig {
            enabled: true,
            instructions: instructions.map(str::to_owned),
        }
    }

    #[test]
    fn metadata_is_offline_names_its_instructions_and_has_no_class() {
        let metadata = metadata(None, &enabled(None));

        assert_eq!(metadata["code"], CODE);
        assert_eq!(metadata["title"], "Cash On Delivery");
        assert_eq!(metadata["description"], "Cash On Delivery");
        assert_eq!(metadata["active"], true);
        assert_eq!(metadata["generate_invoice"], false);
        assert_eq!(metadata["sort"], 7);
        assert_eq!(metadata["offline"], true);
        assert_eq!(metadata["instructions_field"], "instructions");
        assert_eq!(metadata["instructions_title"], INSTRUCTIONS_TITLE);
        assert!(metadata.get("class").is_none());
        assert!(metadata.get("instructions").is_none());
    }

    #[test]
    fn metadata_keeps_what_the_application_set_and_drops_the_built_in_class() {
        let existing = json!({
            "class": "Webkul\\Payment\\Payment\\CashOnDelivery",
            "code": "cashondelivery",
            "title": "Pobranie",
            "sort": 2,
            "offline": false,
        });

        let metadata = metadata(Some(&existing), &enabled(Some("  Pay the courier.  ")));

        assert!(metadata.get("class").is_none());
        assert_eq!(metadata["title"], "Pobranie");
        assert_eq!(metadata["sort"], 2);
        assert_eq!(metadata["offline"], true);
        assert_eq!(metadata["instructions"], "Pay the courier.");
    }

    #[test]
    fn blank_default_instructions_are_not_registered() {
        let metadata = metadata(None, &enabled(Some("   ")));

        assert!(metadata.get("instructions").is_none());
    }
}
