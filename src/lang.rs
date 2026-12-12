//! The package's own strings in the storefront's locales, taken from the translations of the
//! core's admin configuration (`admin::app.configuration.index.sales.payment-methods.*`).

use std::collections::HashMap;
use std::sync::LazyLock;

use serde_json::Value;

macro_rules! catalogs {
    ($($locale:literal),* $(,)?) => {
        [$(($locale, include_str!(concat!("../resources/lang/", $locale, ".json")))),*]
    };
}

static CATALOGS: LazyLock<HashMap<&'static str, HashMap<String, String>>> = LazyLock::new(|| {
    catalogs!(
        "ar", "bn", "ca", "de", "en", "es", "fa", "fr", "he", "hi_IN", "id", "it", "ja", "nl", "pl", "pt_BR", "ro",
        "ru", "sin", "sw", "tr", "uk", "zh_CN",
    )
    .into_iter()
    .map(|(locale, json)| {
        let strings: HashMap<String, Value> = serde_json::from_str(json).expect("the package's translations parse");
        let strings = strings
            .into_iter()
            .filter_map(|(key, value)| value.as_str().map(|line| (key, line.to_owned())))
            .collect();

        (locale, strings)
    })
    .collect()
});

/// The locales the package speaks.
pub fn locales() -> Vec<&'static str> {
    let mut locales: Vec<_> = CATALOGS.keys().copied().collect();
    locales.sort_unstable();
    locales
}

/// The string under `key` in `locale`, else in English, else the key itself.
pub fn get_in(key: &str, locale: &str) -> String {
    CATALOGS
        .get(locale)
        .and_then(|catalog| catalog.get(key))
        .or_else(|| CATALOGS["en"].get(key))
        .cloned()
        .unwrap_or_else(|| key.to_owned())
}

/// The string under `key` in the storefront's current locale.
pub fn get(key: &str) -> String {
    get_in(key, &rusty_register::support::translator::locale())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_has_the_english_strings() {
        let mut english: Vec<_> = CATALOGS["en"].keys().collect();
        english.sort();

        for locale in locales() {
            let mut keys: Vec<_> = CATALOGS[locale].keys().collect();
            keys.sort();
            assert_eq!(keys, english, "{locale}");
        }
    }

    #[test]
    fn falls_back_to_english_and_then_to_the_key() {
        assert_eq!(get_in("title", "pl"), "Płatność przy odbiorze");
        assert_eq!(get_in("title", "xx"), "Cash On Delivery");
        assert_eq!(get_in("missing", "en"), "missing");
    }
}
