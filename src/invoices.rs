//! The invoice of an order paid on delivery, when the admin configuration asks for one
//! (`generate_invoice`): the package's port of `Webkul\Payment\Listeners\GenerateInvoice`, for this
//! method only.
//!
//! Nothing is paid when the order is placed, so the invoice is `pending` unless the administrator
//! chose `paid` explicitly. A missing, empty or unknown invoice status never falls through to the
//! core's own default (`paid`).

use laravel::db;
use laravel::event::{Event, listener};
use rusty_register::events::OrderSaved;
use rusty_register::models::sales::{Invoice, Order};
use rusty_register::sales::invoices::{self, NewInvoice, NewInvoiceItems};
use rusty_register::support::core::config::{display, is_truthy};

use crate::method;

/// The invoice states the admin configuration offers.
pub const INVOICE_STATE_PENDING: &str = "pending";
pub const INVOICE_STATE_PAID: &str = "paid";

/// The state an automatic invoice is created in: the administrator's explicit `pending` or `paid`,
/// anything else (unset, empty, unknown) `pending`.
pub fn invoice_state(configured: Option<&str>) -> &'static str {
    match configured.map(str::trim) {
        Some(INVOICE_STATE_PAID) => INVOICE_STATE_PAID,
        _ => INVOICE_STATE_PENDING,
    }
}

/// Invoices a cash on delivery order once it is placed, in the configured order state and in the
/// invoice state [`invoice_state`] settles on. It runs after the order is committed; an order that
/// already has an invoice (from an earlier run or another listener) is left as it is, so it is
/// never invoiced twice.
#[listener]
pub async fn generate_invoice_on_order_saved(event: Event<OrderSaved>) -> laravel::Result<()> {
    let order = &event.order;

    let Some(payment) = order.payment().first().await? else {
        return Ok(());
    };

    if payment.method != method::CODE || !is_truthy(&method::setting("generate_invoice").await?) {
        return Ok(());
    }

    let configured_state = display(&method::setting("invoice_status").await?);
    let order_state = Some(display(&method::setting("order_status").await?)).filter(|state| !state.is_empty());

    generate(order.id, Some(&configured_state), order_state.as_deref()).await
}

/// Invoices what is left to invoice of the order, unless it has an invoice already, in the state
/// [`invoice_state`] makes of `configured_state`: `pending` unless `paid` is asked for. The order's
/// row stays locked meanwhile, so two runs for one order make one invoice.
pub async fn generate(order_id: u32, configured_state: Option<&str>, order_state: Option<&str>) -> laravel::Result<()> {
    db::transaction(async |_| {
        let order = Order::query()
            .filter(Order::id.eq(order_id))
            .lock_for_update()
            .first_or_fail()
            .await?;

        if Invoice::query()
            .filter(Invoice::order_id.eq(Some(order_id)))
            .exists()
            .await?
        {
            return Ok(());
        }

        // The top level items, as the core's listener took them: a composite item invoices its
        // children itself.
        let items: Vec<(u32, i32)> = order
            .items()
            .get()
            .await?
            .iter()
            .map(|item| (item.id, item.qty_to_invoice()))
            .filter(|(_, qty)| *qty > 0)
            .collect();

        if items.is_empty() {
            return Ok(());
        }

        invoices::create(
            NewInvoice {
                order_id,
                invoice: NewInvoiceItems { items },
            },
            Some(invoice_state(configured_state)),
            order_state,
        )
        .await?;

        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invoice_is_pending_unless_paid_is_chosen() {
        assert_eq!(invoice_state(Some("paid")), "paid");
        assert_eq!(invoice_state(Some("pending")), "pending");

        for configured in [None, Some(""), Some("   "), Some("settled"), Some("PAID"), Some("1")] {
            assert_eq!(invoice_state(configured), "pending", "{configured:?}");
        }
    }
}
