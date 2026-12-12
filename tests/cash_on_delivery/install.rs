//! What installing the package adds: the gateway, its metadata, its admin configuration section,
//! its logo, and settings that read the store's values before the registered defaults.

use laravel::testing::prelude::*;
use rusty_register::payment::gateways;
use rusty_register::support::core::{self, config};
use rusty_register_cash_on_delivery::method::{self, CODE, INSTRUCTIONS_TITLE, SETTINGS_KEY};
use rusty_register_cash_on_delivery::{CashOnDeliveryConfig, gateway};
use serde_json::json;

use crate::support::{self, DEFAULT_INSTRUCTIONS};

#[laravel::test(app = support::create_default)]
async fn the_package_ships_switched_off(_app: Application) -> laravel::Result<()> {
    assert!(!CashOnDeliveryConfig::current().enabled);
    assert!(!method::is_enabled().await?);
    assert!(gateways::find(CODE).is_some(), "registered, only not offered");

    Ok(())
}

#[laravel::test(app = support::create)]
async fn registers_the_gateway_and_its_offline_metadata(_app: Application) -> laravel::Result<()> {
    let gateway = gateways::find(CODE).expect("the gateway is registered");
    assert_eq!(gateway.code(), CODE);
    assert_eq!(
        gateways::all().iter().filter(|gateway| gateway.code() == CODE).count(),
        1
    );

    let metadata = config::get(&format!("payment_methods.{CODE}")).expect("the metadata is registered");
    assert_eq!(metadata["offline"], true);
    assert_eq!(metadata["instructions_field"], "instructions");
    assert_eq!(metadata["instructions_title"], INSTRUCTIONS_TITLE);
    assert_eq!(metadata["title"], "Cash On Delivery");
    assert!(
        metadata.get("class").is_none(),
        "the core's built-in method stays out: {metadata}"
    );
    assert!(
        metadata.get("instructions").is_none(),
        "no default instructions unless set"
    );

    Ok(())
}

#[laravel::test(app = support::create)]
async fn declares_one_admin_configuration_section(_app: Application) -> laravel::Result<()> {
    let sections = config::get("core")
        .and_then(|core| core.as_array())
        .expect("the configuration tree")
        .iter()
        .filter(|entry| entry["key"] == SETTINGS_KEY)
        .count();
    assert_eq!(sections, 1);

    let tree = core::system_config::SystemConfig::load().await?;
    let fields: Vec<String> = tree
        .fields()
        .into_iter()
        .map(|field| field.name_key())
        .filter(|key| key.starts_with(SETTINGS_KEY))
        .collect();

    for field in [
        "active",
        "title",
        "description",
        "image",
        "instructions",
        "generate_invoice",
        "sort",
    ] {
        assert!(
            fields.contains(&format!("{SETTINGS_KEY}.{field}")),
            "{field}: {fields:?}"
        );
    }

    // The core reads a channel or locale based value by the field's declaration.
    let title = config::field(&format!("{SETTINGS_KEY}.title")).expect("the title field is declared");
    assert_eq!(title["channel_based"], true);
    assert_eq!(title["locale_based"], true);
    let active = config::field(&format!("{SETTINGS_KEY}.active")).expect("the status field is declared");
    assert_eq!(active["locale_based"], false);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_admin_configuration_page_shows_the_section(app: Application) -> laravel::Result<()> {
    let admin = support::admin().await;

    app.get("/admin/configuration/sales/payment_methods")
        .with_session(support::admin_session(&admin))
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = support::create)]
async fn serves_its_bundled_logo(app: Application) -> laravel::Result<()> {
    let logo = gateway::logo().await?;
    assert!(
        logo.contains("/vendor/cashondelivery/images/cash-on-delivery.png"),
        "{logo}"
    );

    let path = logo
        .split_once("/vendor/")
        .map(|(_, path)| format!("/vendor/{path}"))
        .unwrap();
    app.get(path)
        .await
        .assert_ok()
        .assert_header_contains("content-type", "image/png");

    Ok(())
}

#[laravel::test(app = support::create)]
async fn settings_fall_back_to_the_registered_defaults(_app: Application) -> laravel::Result<()> {
    let core = core::load().await?;

    assert_eq!(core.config_data(&format!("{SETTINGS_KEY}.title")), "Cash On Delivery");
    assert_eq!(
        core.config_data(&format!("{SETTINGS_KEY}.description")),
        "Cash On Delivery"
    );
    assert_eq!(core.config_data(&format!("{SETTINGS_KEY}.active")), true);
    assert_eq!(core.config_data(&format!("{SETTINGS_KEY}.generate_invoice")), false);
    assert_eq!(core.config_data(&format!("{SETTINGS_KEY}.sort")), 7);
    assert_eq!(
        core.config_data(&format!("{SETTINGS_KEY}.instructions")),
        serde_json::Value::Null
    );

    Ok(())
}

#[laravel::test(app = support::create_with_instructions)]
async fn instructions_come_from_the_store_then_from_the_package_default(app: Application) -> laravel::Result<()> {
    let field = format!("{SETTINGS_KEY}.instructions");

    assert_eq!(core::load().await?.config_data(&field), DEFAULT_INSTRUCTIONS);
    assert_eq!(
        rusty_register::payment::additional_details(CODE).await?,
        json!({ "title": "Instructions", "value": DEFAULT_INSTRUCTIONS })
    );

    support::configure_in_panel(&app, json!({ "active": 1, "instructions": "Pay the courier in cash." })).await;

    app.assert_database_has(
        "core_config",
        json!({ "code": field, "value": "Pay the courier in cash." }),
    )
    .await;

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_panel_saves_the_method_under_its_own_codes(app: Application) -> laravel::Result<()> {
    support::configure_in_panel(
        &app,
        json!({ "active": 1, "title": "Pay the courier", "description": "Cash or card at the door", "sort": 3 }),
    )
    .await;

    for (field, value) in [
        ("title", "Pay the courier"),
        ("description", "Cash or card at the door"),
        ("sort", "3"),
    ] {
        app.assert_database_has(
            "core_config",
            json!({ "code": format!("{SETTINGS_KEY}.{field}"), "value": value }),
        )
        .await;
    }

    Ok(())
}
