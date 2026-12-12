//! Which carts checkout offers the method to: only while it is switched on, in the environment
//! and in the panel, and only for carts whose every product ships.

use laravel::model::create;
use laravel::testing::prelude::*;
use rusty_register::checkout::cart::{Cart, CartSession};
use rusty_register::models::checkout::{Cart as CartModel, CartItem};
use rusty_register::models::product::Product;
use rusty_register::payment::gateways;
use rusty_register_cash_on_delivery::method::{self, CODE};
use serde_json::json;

use crate::support::{self, Shopper, entry};

#[laravel::test(app = support::create_default)]
async fn a_store_that_has_not_switched_it_on_neither_lists_nor_accepts_it(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = support::simple_product(&app).await;

    shopper.add(&product, 1, false).await;
    let offered = shopper.address_and_ship(json!({})).await;

    assert!(!offered.contains(&CODE.to_owned()), "{offered:?}");
    shopper.choose(CODE, json!({})).await.assert_status(403);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn a_cart_of_shipped_products_is_offered_it_once_as_the_panel_lists_it(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = support::simple_product(&app).await;

    let cart_id = shopper.add(&product, 1, false).await;
    let offered = shopper.address_and_ship(json!({})).await;
    assert_eq!(offered.iter().filter(|code| *code == CODE).count(), 1, "{offered:?}");

    let methods = shopper
        .post_json(
            "/api/checkout/onepage/shipping-methods",
            json!({ "shipping_method": "free_free" }),
        )
        .await
        .json();
    let listed = entry(&methods, CODE).expect("the method is listed");
    assert_eq!(listed["method_title"], "Cash On Delivery");
    assert_eq!(listed["description"], "Cash On Delivery");
    assert_eq!(listed["sort"], 7);
    assert!(
        listed["image"]
            .as_str()
            .unwrap_or_default()
            .contains("/vendor/cashondelivery/images/cash-on-delivery.png"),
        "{listed}"
    );

    shopper.choose(CODE, json!({})).await.assert_ok();
    app.assert_database_has("cart_payment", json!({ "cart_id": cart_id, "method": CODE }))
        .await;

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_panel_title_reaches_checkout(app: Application) -> laravel::Result<()> {
    support::configure_in_panel(&app, json!({ "active": 1, "title": "Pay the courier", "sort": 2 })).await;

    let shopper = Shopper::new(&app);
    let product = support::simple_product(&app).await;
    shopper.add(&product, 1, false).await;
    shopper.address_and_ship(json!({})).await;

    let methods = shopper
        .post_json(
            "/api/checkout/onepage/shipping-methods",
            json!({ "shipping_method": "free_free" }),
        )
        .await
        .json();
    let listed = entry(&methods, CODE).expect("the method is listed");
    assert_eq!(listed["method_title"], "Pay the courier");
    assert_eq!(listed["sort"], 2);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_panel_switch_turns_it_off(app: Application) -> laravel::Result<()> {
    support::store_setting("active", "0").await;

    let shopper = Shopper::new(&app);
    let product = support::simple_product(&app).await;

    shopper.add(&product, 1, false).await;
    let offered = shopper.address_and_ship(json!({})).await;

    assert!(!offered.contains(&CODE.to_owned()), "{offered:?}");
    shopper.choose(CODE, json!({})).await.assert_status(403);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn a_cart_of_a_virtual_product_is_not_offered_it(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = support::virtual_product(&app).await;

    shopper.add(&product, 1, false).await;
    let offered = shopper.address_and_ship(json!({})).await;

    assert!(!offered.contains(&CODE.to_owned()), "{offered:?}");
    shopper.choose(CODE, json!({})).await.assert_status(403);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn a_mixed_cart_is_not_offered_it(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let shipped = support::simple_product(&app).await;
    let digital = support::virtual_product(&app).await;

    shopper.add(&shipped, 1, false).await;
    shopper.add(&digital, 1, false).await;
    let offered = shopper.address_and_ship(json!({})).await;

    assert!(!offered.contains(&CODE.to_owned()), "{offered:?}");
    shopper.choose(CODE, json!({})).await.assert_status(403);

    Ok(())
}

/// A cart holding one item of each product, as the facade checkout reads.
async fn cart_of(products: &[&Product]) -> laravel::Result<(CartModel, Cart)> {
    let model = create!(CartModel::factory() { is_active: true }).await?;

    for product in products {
        create!(CartItem::factory() {
            cart_id: model.id,
            product_id: product.id,
            sku: product.sku.clone(),
            r#type: Some(product.r#type.clone()),
        })
        .await?;
    }

    let facade = Cart::new(CartSession::default(), None);
    facade.set_cart(model.clone()).await?;

    Ok((model, facade))
}

#[laravel::test(app = support::create)]
async fn digital_booking_mixed_and_empty_carts_are_refused(_app: Application) -> laravel::Result<()> {
    let simple = Product::factory().simple().create().await?;
    let downloadable = Product::factory().downloadable().create().await?;
    let booking = Product::factory()
        .state(|product, _| product.r#type("booking".to_owned()))
        .create()
        .await?;
    let gateway = gateways::find(CODE).expect("the gateway is registered");

    for (products, accepted) in [
        (vec![&simple], true),
        (vec![&downloadable], false),
        (vec![&booking], false),
        (vec![&simple, &downloadable], false),
        (vec![&simple, &booking], false),
        (vec![], false),
    ] {
        let types: Vec<&str> = products.iter().map(|product| product.r#type.as_str()).collect();
        let (model, facade) = cart_of(&products).await?;

        assert_eq!(method::accepts(&model).await?, accepted, "{types:?}");
        assert_eq!(gateway.is_available(&facade).await?, accepted, "{types:?}");
    }

    Ok(())
}

#[laravel::test(app = support::create_default)]
async fn a_cart_it_would_accept_is_refused_while_the_package_is_off(_app: Application) -> laravel::Result<()> {
    let simple = Product::factory().simple().create().await?;
    let (model, facade) = cart_of(&[&simple]).await?;

    assert!(method::accepts(&model).await?);
    assert!(!gateways::find(CODE).unwrap().is_available(&facade).await?);

    Ok(())
}
