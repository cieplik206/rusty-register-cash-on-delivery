//! The method's section of the admin configuration (`sales.payment_methods.cashondelivery`): its
//! status, title, description, logo, instructions, invoicing and sort order, as the core's
//! built-in method declared them, so the values stores already saved keep their codes.

use std::sync::LazyLock;

use rusty_register::support::core::config;
use serde_json::Value;

use crate::method;

/// The section, in the shape of the core's `config('core')` entries.
pub static SECTION: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../resources/data/system_config.json"))
        .expect("the package's configuration section parses")
});

/// Adds the section to the running application's `config('core')`, unless the core still declares
/// one under the same key.
pub fn register() {
    let mut entries = match config::get("core") {
        Some(Value::Array(entries)) => entries.clone(),
        _ => Vec::new(),
    };

    if entries
        .iter()
        .any(|entry| entry["key"].as_str() == Some(method::SETTINGS_KEY))
    {
        return;
    }

    entries.push(SECTION.clone());
    config::set("core", Value::Array(entries));
}

/// The section's fields, by name.
pub fn field(name: &str) -> Option<&'static Value> {
    SECTION["fields"]
        .as_array()?
        .iter()
        .find(|field| field["name"].as_str() == Some(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declares_the_built_in_fields_under_the_method_key() {
        assert_eq!(SECTION["key"], method::SETTINGS_KEY);

        for name in [
            "active",
            "title",
            "description",
            "image",
            "instructions",
            "generate_invoice",
            "invoice_status",
            "order_status",
            "sort",
        ] {
            assert!(field(name).is_some(), "{name}");
        }

        assert_eq!(field("title").unwrap()["locale_based"], true);
        assert_eq!(field("instructions").unwrap()["type"], "textarea");
    }

    #[test]
    fn declares_no_secret() {
        for field in SECTION["fields"].as_array().unwrap() {
            assert_ne!(field["type"], "password", "{field}");
        }
    }
}
