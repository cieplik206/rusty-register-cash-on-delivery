//! Placing an order paid on delivery: one order per cart, nothing paid and no operator called, the
//! shopper sent to the storefront's confirmation, again for a repeated submission and a buy now.

use laravel::testing::prelude::*;
use rusty_register::checkout::cart::{buy_now_token, parse_buy_now_token};
use rusty_register::models::checkout::Cart as CartModel;
use rusty_register::models::sales::{Order, OrderPayment};
use rusty_register::support::routes;
use rusty_register_cash_on_delivery::gateway;
use rusty_register_cash_on_delivery::method::CODE;
use serde_json::json;

use crate::support::{self, Shopper};

fn redirect_of(response: &laravel::testing::TestResponse) -> String {
    response.json()["data"]["redirect_url"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[laravel::test(app = support::create)]
async fn places_one_pending_order_and_confirms_it_without_a_payment(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = support::simple_product(&app).await;
    let cart_id = shopper.cart_paying_on_delivery(&product).await;

    let placed = shopper.place(json!({})).await;
    placed.assert_ok();
    placed.assert_json_path("data.redirect", true);
    assert_eq!(redirect_of(&placed), gateway::success_url()?);

    let orders = support::orders_of_cart(cart_id).await;
    assert_eq!(orders.len(), 1);
    let order = &orders[0];

    assert_eq!(order.status.as_deref(), Some(Order::STATUS_PENDING));
    let payment = OrderPayment::query()
        .filter(OrderPayment::order_id.eq(order.id))
        .first_or_fail()
        .await?;
    assert_eq!(payment.method, CODE);
    assert_eq!(payment.method_title.as_deref(), Some("Cash On Delivery"));

    assert!(support::transactions_of(order).await.is_empty(), "nothing is paid yet");
    assert!(
        support::invoices_of(order).await.is_empty(),
        "no invoice unless the panel asks"
    );
    app.assert_database_has("cart", json!({ "id": cart_id, "is_active": false }))
        .await;

    Ok(())
}

#[laravel::test(app = support::create)]
async fn a_repeated_submission_places_no_second_order(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = support::simple_product(&app).await;
    let cart_id = shopper.cart_paying_on_delivery(&product).await;

    let (first, second) = tokio::join!(shopper.place(json!({})), shopper.place(json!({})));

    let success = gateway::success_url()?;
    let cart_page = routes::url("shop.checkout.cart.index", Vec::new())?;
    for response in [&first, &second] {
        response.assert_ok();
        let url = redirect_of(response);
        assert!(url == success || url == cart_page, "{url}");
    }

    // The emptied cart once more, as from a page left open.
    let again = shopper.place(json!({})).await;
    again.assert_ok();
    assert_ne!(redirect_of(&again), success);

    let orders = support::orders_of_cart(cart_id).await;
    assert_eq!(orders.len(), 1, "one cart, one order");
    assert!(support::transactions_of(&orders[0]).await.is_empty());

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_confirmation_shows_the_order_placed(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let product = support::simple_product(&app).await;
    let cart_id = shopper.cart_paying_on_delivery(&product).await;

    let placed = shopper.place(json!({})).await;
    placed.assert_ok();
    assert_eq!(redirect_of(&placed), gateway::success_url()?);

    let order = support::orders_of_cart(cart_id).await.remove(0);

    shopper
        .get("/checkout/onepage/success")
        .await
        .assert_ok()
        .assert_see(&order.increment_id);

    // The confirmation is shown once: the order id was flashed for that visit only.
    shopper.get("/checkout/onepage/success").await.assert_redirect();

    Ok(())
}

#[laravel::test(app = support::create)]
async fn a_buy_now_is_placed_on_its_own_cart_and_keeps_the_basket(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let kept = support::simple_product(&app).await;
    let bought = support::simple_product(&app).await;

    let basket_id = shopper.add(&kept, 1, false).await;
    let buy_now_id = shopper.add(&bought, 1, true).await;
    assert_ne!(basket_id, buy_now_id);

    let token = json!({ "buy_now": buy_now_token(buy_now_id)? });
    let offered = shopper.address_and_ship(token.clone()).await;
    assert!(offered.contains(&CODE.to_owned()), "{offered:?}");
    shopper.choose(CODE, token.clone()).await.assert_ok();

    let placed = shopper.place(token.clone()).await;
    placed.assert_ok();

    let redirect = redirect_of(&placed);
    let (url, query) = redirect.split_once("?buy_now=").expect("the buy now token is carried");
    assert_eq!(url, gateway::success_url()?);
    assert_eq!(parse_buy_now_token(Some(&routes::urldecode(query))), Some(buy_now_id));

    let orders = support::orders_of_cart(buy_now_id).await;
    assert_eq!(orders.len(), 1);
    assert!(support::orders_of_cart(basket_id).await.is_empty());
    assert!(support::transactions_of(&orders[0]).await.is_empty());

    let basket = CartModel::find_or_fail(basket_id).await?;
    assert_eq!(basket.is_active, Some(true), "the basket stays the shopper's");

    // Submitting the buy now again ends on the same order.
    shopper.place(token).await.assert_ok();
    assert_eq!(support::orders_of_cart(buy_now_id).await.len(), 1);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn a_buy_now_confirmation_shows_its_order(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let bought = support::simple_product(&app).await;
    let buy_now_id = shopper.add(&bought, 1, true).await;

    let token = json!({ "buy_now": buy_now_token(buy_now_id)? });
    shopper.address_and_ship(token.clone()).await;
    shopper.choose(CODE, token.clone()).await.assert_ok();
    let placed = shopper.place(token).await;
    placed.assert_ok();

    let order = support::orders_of_cart(buy_now_id).await.remove(0);

    shopper
        .get(redirect_of(&placed))
        .await
        .assert_ok()
        .assert_see(&order.increment_id);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn checkout_refuses_the_method_on_a_cart_that_became_mixed(app: Application) -> laravel::Result<()> {
    let shopper = Shopper::new(&app);
    let shipped = support::simple_product(&app).await;
    let digital = support::virtual_product(&app).await;
    let cart_id = shopper.cart_paying_on_delivery(&shipped).await;

    // A virtual product added in another tab once the method was chosen.
    shopper.add(&digital, 1, false).await;

    shopper.place(json!({})).await.assert_status(500);
    assert!(support::orders_of_cart(cart_id).await.is_empty());

    Ok(())
}
