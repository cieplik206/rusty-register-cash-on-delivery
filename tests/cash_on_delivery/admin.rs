//! The admin panel: an administrator places a customer's order paid on delivery, offered only
//! while the method is available for that cart.

use laravel::model::create;
use laravel::testing::prelude::*;
use rusty_register::models::checkout::CartPayment;
use rusty_register::models::sales::Order;
use rusty_register_cash_on_delivery::method::CODE;
use serde_json::json;

use crate::support::{self, admin_json};

#[laravel::test(app = support::create)]
async fn an_administrator_places_an_order_paid_on_delivery(app: Application) -> laravel::Result<()> {
    let admin = support::admin().await;
    let (customer, cart) = support::admin_cart().await;
    let product = support::simple_product(&app).await;

    let offered = support::admin_cart_ready(&app, &admin, &cart, &product).await;
    assert!(offered.contains(&CODE.to_owned()), "{offered:?}");

    admin_json(
        app.post(format!("/admin/sales/cart/{}/payment-methods", cart.id)),
        &admin,
    )
    .json(json!({ "payment": { "method": CODE } }))
    .await
    .assert_ok();

    let placed = admin_json(app.post(format!("/admin/sales/orders/create/{}", cart.id)), &admin)
        .json(json!({}))
        .await;
    placed.assert_ok().assert_json_path("data.redirect", true);

    let order = Order::query()
        .filter(Order::cart_id.eq(Some(cart.id as i32)))
        .first_or_fail()
        .await?;
    assert!(
        placed.json()["data"]["redirect_url"]
            .as_str()
            .unwrap_or_default()
            .ends_with(&format!("/admin/sales/orders/view/{}", order.id))
    );
    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PENDING));
    assert_eq!(order.customer_id, Some(customer.id));
    app.assert_database_has("order_payment", json!({ "order_id": order.id, "method": CODE }))
        .await;
    app.assert_database_missing("cart", json!({ "id": cart.id })).await;
    assert!(support::transactions_of(&order).await.is_empty());

    // The order page names the method.
    admin_json(app.get(format!("/admin/sales/orders/view/{}", order.id)), &admin)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test(app = support::create_with_instructions)]
async fn the_order_page_shows_the_instructions(app: Application) -> laravel::Result<()> {
    let admin = support::admin().await;
    let (_, cart) = support::admin_cart().await;
    let product = support::simple_product(&app).await;

    support::admin_cart_ready(&app, &admin, &cart, &product).await;
    admin_json(
        app.post(format!("/admin/sales/cart/{}/payment-methods", cart.id)),
        &admin,
    )
    .json(json!({ "payment": { "method": CODE } }))
    .await
    .assert_ok();
    admin_json(app.post(format!("/admin/sales/orders/create/{}", cart.id)), &admin)
        .json(json!({}))
        .await
        .assert_ok();

    let order = Order::query()
        .filter(Order::cart_id.eq(Some(cart.id as i32)))
        .first_or_fail()
        .await?;

    app.get(format!("/admin/sales/orders/view/{}", order.id))
        .with_session(support::admin_session(&admin))
        .await
        .assert_ok()
        .assert_see(support::DEFAULT_INSTRUCTIONS);

    Ok(())
}

#[laravel::test(app = support::create_default)]
async fn the_panel_neither_offers_nor_places_it_while_it_is_off(app: Application) -> laravel::Result<()> {
    let admin = support::admin().await;
    let (_, cart) = support::admin_cart().await;
    let product = support::simple_product(&app).await;

    let offered = support::admin_cart_ready(&app, &admin, &cart, &product).await;
    assert!(!offered.contains(&CODE.to_owned()), "{offered:?}");

    // A stale form cannot save a disabled method.
    admin_json(
        app.post(format!("/admin/sales/cart/{}/payment-methods", cart.id)),
        &admin,
    )
    .json(json!({ "payment": { "method": CODE } }))
    .await
    .assert_forbidden();
    app.assert_database_missing("cart_payment", json!({ "cart_id": cart.id }))
        .await;

    // Even a choice persisted before the method was disabled cannot place an order.
    create!(CartPayment {
        method: CODE.to_owned(),
        method_title: Some("Cash On Delivery".to_owned()),
        cart_id: Some(cart.id),
    })
    .await?;

    admin_json(app.post(format!("/admin/sales/orders/create/{}", cart.id)), &admin)
        .json(json!({}))
        .await
        .assert_status(400)
        .assert_json_path(
            "message",
            rusty_register::support::translator::trans("admin::app.sales.orders.create.payment-not-supported", &[]),
        );

    app.assert_database_missing("orders", json!({ "cart_id": cart.id }))
        .await;

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_panel_does_not_offer_it_for_a_virtual_product(app: Application) -> laravel::Result<()> {
    let admin = support::admin().await;
    let (_, cart) = support::admin_cart().await;
    let product = support::virtual_product(&app).await;

    let offered = support::admin_cart_ready(&app, &admin, &cart, &product).await;
    assert!(!offered.contains(&CODE.to_owned()), "{offered:?}");

    Ok(())
}
