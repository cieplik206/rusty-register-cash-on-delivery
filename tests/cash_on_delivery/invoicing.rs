//! The optional invoice of an order paid on delivery: made by the package's own listener when the
//! panel asks for it, for this method only and never twice.

use laravel::model::update;
use laravel::testing::prelude::*;
use rusty_register::events::OrderSaved;
use rusty_register::models::sales::{Invoice, Order, OrderPayment};
use rusty_register_cash_on_delivery::invoices;
use serde_json::json;

use crate::support::{self, Shopper};

async fn placed_order(app: &Application) -> Order {
    let shopper = Shopper::new(app);
    let product = support::simple_product(app).await;
    let cart_id = shopper.cart_paying_on_delivery(&product).await;

    shopper.place(json!({})).await.assert_ok();

    support::orders_of_cart(cart_id).await.remove(0)
}

#[laravel::test(app = support::create)]
async fn no_invoice_unless_the_panel_asks_for_one(app: Application) -> laravel::Result<()> {
    let order = placed_order(&app).await;

    assert!(support::invoices_of(&order).await.is_empty());
    assert_eq!(
        support::fresh_order(&order).await.status.as_deref(),
        Some(Order::STATUS_PENDING)
    );

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_order_is_invoiced_once_in_the_configured_states(app: Application) -> laravel::Result<()> {
    support::store_setting("generate_invoice", "1").await;
    support::store_setting("invoice_status", "pending").await;
    support::store_setting("order_status", "processing").await;

    let order = placed_order(&app).await;

    let invoices = support::invoices_of(&order).await;
    assert_eq!(invoices.len(), 1, "one invoice");
    assert_eq!(invoices[0].state.as_deref(), Some("pending"));
    assert_eq!(invoices[0].total_qty, Some(1));
    assert_eq!(
        support::fresh_order(&order).await.status.as_deref(),
        Some(Order::STATUS_PROCESSING)
    );
    assert!(
        support::transactions_of(&order).await.is_empty(),
        "an invoice records no payment"
    );

    // The event once more, as a retried listener would see it.
    OrderSaved { order: order.clone() }.dispatch().await?;
    assert_eq!(support::invoices_of(&order).await.len(), 1);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn generating_twice_makes_one_invoice(app: Application) -> laravel::Result<()> {
    let order = placed_order(&app).await;

    invoices::generate(order.id, Some("paid"), None).await?;
    invoices::generate(order.id, Some("paid"), None).await?;

    let invoices: Vec<Invoice> = support::invoices_of(&order).await;
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].state.as_deref(), Some("paid"));

    Ok(())
}

#[laravel::test(app = support::create)]
async fn an_order_of_another_method_is_left_alone(app: Application) -> laravel::Result<()> {
    let order = placed_order(&app).await;
    support::store_setting("generate_invoice", "1").await;

    assert!(rusty_register::support::core::config::is_truthy(
        &rusty_register_cash_on_delivery::method::setting("generate_invoice").await?
    ));

    update!(OrderPayment::query().filter(OrderPayment::order_id.eq(order.id)) { method: "another_method" }).await?;

    OrderSaved { order: order.clone() }.dispatch().await?;

    assert!(support::invoices_of(&order).await.is_empty());

    Ok(())
}

/// An order placed through checkout with automatic invoicing on and the invoice status stored as
/// given (`None`: never saved), and its one automatic invoice.
async fn automatically_invoiced(app: &Application, invoice_status: Option<&str>) -> (Order, Invoice) {
    support::store_setting("generate_invoice", "1").await;
    if let Some(status) = invoice_status {
        support::store_setting("invoice_status", status).await;
    }

    let order = placed_order(app).await;

    let mut invoices = support::invoices_of(&order).await;
    assert_eq!(invoices.len(), 1, "one automatic invoice: {invoice_status:?}");

    (order, invoices.remove(0))
}

#[laravel::test(app = support::create)]
async fn an_automatic_invoice_without_a_status_is_pending_and_records_no_payment(
    app: Application,
) -> laravel::Result<()> {
    let (order, invoice) = automatically_invoiced(&app, None).await;

    assert_eq!(invoice.state.as_deref(), Some("pending"), "never paid by default");
    assert_eq!(invoice.total_qty, Some(1));
    assert!(support::transactions_of(&order).await.is_empty());
    app.assert_database_missing("order_transactions", json!({ "order_id": order.id }))
        .await;

    // The event once more, and the package's own generation once more: still the one invoice.
    OrderSaved { order: order.clone() }.dispatch().await?;
    invoices::generate(order.id, Some("paid"), None).await?;

    let invoices = support::invoices_of(&order).await;
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].id, invoice.id);
    assert_eq!(invoices[0].state.as_deref(), Some("pending"));
    assert!(support::transactions_of(&order).await.is_empty());

    Ok(())
}

#[laravel::test(app = support::create)]
async fn an_automatic_invoice_with_an_empty_status_is_pending(app: Application) -> laravel::Result<()> {
    let (order, invoice) = automatically_invoiced(&app, Some("")).await;

    assert_eq!(invoice.state.as_deref(), Some("pending"));
    assert!(support::transactions_of(&order).await.is_empty());

    Ok(())
}

#[laravel::test(app = support::create)]
async fn an_automatic_invoice_with_an_unknown_status_is_pending(app: Application) -> laravel::Result<()> {
    let (order, invoice) = automatically_invoiced(&app, Some("settled")).await;

    assert_eq!(invoice.state.as_deref(), Some("pending"));
    assert!(support::transactions_of(&order).await.is_empty());

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_administrators_explicit_paid_is_kept(app: Application) -> laravel::Result<()> {
    let (order, invoice) = automatically_invoiced(&app, Some("paid")).await;

    assert_eq!(invoice.state.as_deref(), Some("paid"));
    assert!(
        support::transactions_of(&order).await.is_empty(),
        "a paid invoice records no payment"
    );

    OrderSaved { order: order.clone() }.dispatch().await?;
    assert_eq!(support::invoices_of(&order).await.len(), 1);

    Ok(())
}

#[laravel::test(app = support::create)]
async fn the_administrators_explicit_pending_is_kept(app: Application) -> laravel::Result<()> {
    let (order, invoice) = automatically_invoiced(&app, Some("pending")).await;

    assert_eq!(invoice.state.as_deref(), Some("pending"));
    assert!(support::transactions_of(&order).await.is_empty());

    Ok(())
}

#[laravel::test(app = support::create)]
async fn generating_without_a_state_makes_a_pending_invoice_once(app: Application) -> laravel::Result<()> {
    let order = placed_order(&app).await;

    invoices::generate(order.id, None, None).await?;
    invoices::generate(order.id, None, None).await?;
    invoices::generate(order.id, Some("paid"), None).await?;

    let invoices = support::invoices_of(&order).await;
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].state.as_deref(), Some("pending"));
    assert!(support::transactions_of(&order).await.is_empty());

    Ok(())
}

#[laravel::test(app = support::create)]
async fn generating_with_an_unknown_state_makes_a_pending_invoice(app: Application) -> laravel::Result<()> {
    let order = placed_order(&app).await;

    invoices::generate(order.id, Some("settled"), None).await?;

    let invoices = support::invoices_of(&order).await;
    assert_eq!(invoices.len(), 1);
    assert_eq!(invoices[0].state.as_deref(), Some("pending"));

    Ok(())
}
