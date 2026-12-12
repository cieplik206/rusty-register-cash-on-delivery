# rusty-register-cash-on-delivery

Cash on delivery for [Rusty Register](https://github.com/cieplik206/rusty-register) storefronts on Laravel for Rust and PostgreSQL.

The package adds the `cashondelivery` payment method to checkout and to the admin panel's order creation. It is an **offline** method: no payment operator is called, placing an order records no payment and no transaction, and the shopper lands on the storefront's standard order confirmation. The money is collected when the order is delivered.

It is **off by default**.

## When checkout offers it

The method is listed, and accepted when a cart chooses it, only when all of these hold:

- `CASH_ON_DELIVERY_ENABLED` is on;
- the method's **Status** is on in the admin configuration (*Configuration › Sales › Payment Methods › Cash On Delivery*) for the current channel;
- the cart has at least one item, and **every** item is a product that ships. Downloadable, virtual and booking products are refused, and so is a mixed cart that holds any of them.

Availability is checked before the method is shown, again when it is chosen, and again when the order is placed, so a cart that changes in another tab cannot be placed with it.

## What it keeps from the core's built-in method

- **The code** `cashondelivery`. Carts and orders placed with the built-in method keep working, and the store's saved settings keep their codes (`sales.payment_methods.cashondelivery.*`).
- **The admin configuration section**: status, title, description, logo, instructions, invoice generation with the invoice and order states, and sort order. The package declares it itself when the core no longer does.
- **The instructions**, shown under the method on the order page and in the order emails. They come from the admin configuration, else from `CASH_ON_DELIVERY_INSTRUCTIONS`.
- **Ordering in the admin panel**: an administrator can place a customer's order paid on delivery, for a cart the method accepts.
- **The optional invoice**: with *Generate Invoice* on, the order is invoiced once it is placed, in the configured order state. The invoice is `pending`, because nothing has been paid when the order is placed. It is created as `paid` only when an administrator explicitly sets *Set Invoice Status* to `paid`, a bookkeeping choice of the store: it records no payment and no transaction, and it does not mean that a carrier has confirmed collecting the money. A missing, empty or unknown invoice status counts as `pending`. The package's own listener does this for its own orders only, and never invoices an order twice.
- **The logo**, served from the package at `/vendor/cashondelivery/images/cash-on-delivery.png` unless the admin configuration uploads another.
- **The translations** of the method's name, description and instructions label, in the 23 locales of the core.

## Installing

1. Add the crate next to the core:

   ```toml
   [dependencies]
   rusty-register = { git = "https://github.com/cieplik206/rusty-register.git", branch = "main" }
   rusty-register-cash-on-delivery = { git = "https://github.com/cieplik206/rusty-register-cash-on-delivery.git", branch = "main" }
   ```

   Then run `cargo check` to update the application's lockfile.

2. Register the provider after the core's in `src/app.rs`:

   ```rust
   .with_providers(|providers| {
       providers.add(rusty_register::RustyRegisterServiceProvider);
       providers.add(rusty_register_cash_on_delivery::CashOnDeliveryServiceProvider);
   })
   ```

3. Migrate as usual. The package has **no migrations of its own**: it stores nothing beyond the core's carts, orders, invoices and configuration, so the core's migrations are all it needs:

   ```bash
   cargo run --locked -- migrate
   ```

4. Turn it on in the application's environment (see [`.env.example`](.env.example)):

   ```dotenv
   CASH_ON_DELIVERY_ENABLED=true
   # Optional: instructions shown until the admin configuration sets its own.
   CASH_ON_DELIVERY_INSTRUCTIONS="Please have the exact amount ready for the courier."
   ```

   Nothing in the configuration is a secret.

5. Review the method's section in the admin panel: *Configuration › Sales › Payment Methods › Cash On Delivery*.

## Configuration

| Setting | Where | Default |
|---|---|---|
| Offered at all | `CASH_ON_DELIVERY_ENABLED` | `false` |
| Default instructions | `CASH_ON_DELIVERY_INSTRUCTIONS` | none |
| Status | admin configuration, per channel | on |
| Title, description | admin configuration, per channel and locale | `Cash On Delivery` |
| Logo | admin configuration, per channel | the bundled logo |
| Instructions | admin configuration, per channel and locale | `CASH_ON_DELIVERY_INSTRUCTIONS` |
| Generate invoice | admin configuration, per channel | off |
| Invoice state of an automatic invoice | admin configuration, per channel | `pending` (also when unset, empty or unknown) |
| Order state after an automatic invoice | admin configuration, per channel | the state the core derives |
| Sort order | admin configuration, per channel | `7` |

## How it plugs into the core

The provider:

- registers a `rusty_register::payment::gateways::Gateway` under `cashondelivery`. Its `is_available` applies the rules above, `listing` reads the admin configuration, and `checkout_redirect` returns the standard order confirmation URL (`shop.checkout.onepage.success`) without touching the order. No public endpoint takes an order id;
- at boot, merges the method's metadata into `config('payment_methods.cashondelivery')` with `rusty_register::support::core::config::set`: the defaults above, `offline: true`, `instructions_field: "instructions"` and `instructions_title`, and no `class`. `core()->getConfigData('sales.payment_methods.cashondelivery.<field>')` therefore reads the store's value, else these defaults;
- at boot, adds the admin configuration section to `config('core')` unless the core still declares it;
- listens to `OrderSaved` for the optional invoice;
- serves its logo under `/vendor/cashondelivery`.

Placing the order is the core's work: checkout places one order per cart under a row lock, so a double click, a second tab or a repeated submission ends on the same order. The core flashes the order id for an offline gateway's order, so the confirmation page shows it.

### Core compatibility

Use a core that supports offline payment providers and has removed its built-in payment methods. The core confirms orders through the checkout session and checks availability for manual orders in the admin panel. This plugin handles automatic invoicing for its own orders.

Older versions of the core have a second invoice listener that may mark a new invoice as paid when no status is set. Upgrade the core and the plugin together before enabling automatic invoicing.

## Tests

```bash
TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/cod_testing cargo test --locked
```

Every test goes through the real providers on an isolated PostgreSQL database seeded by the core's installer. No test calls an operator or needs a credential.

| Module | Covers |
|---|---|
| `install` | Off by default, gateway and metadata registration, the admin configuration section and page, the logo, settings and instructions read from the store before the defaults. |
| `availability` | Disabled package, panel switch, listing and selection, panel title and sort, virtual, downloadable, booking, mixed and empty carts. |
| `checkout` | One pending order without payment or transaction, the confirmation, a repeated and concurrent submission, buy now on its own cart, a cart that became mixed. |
| `invoicing` | No invoice by default; an automatic invoice `pending` when no, an empty or an unknown invoice status is set, with no transaction; the administrator's explicit `pending` or `paid`; never twice; other methods' orders left alone. |
| `admin` | Placing an order from the admin panel, the instructions on the order page, refusal while the method is off or for a virtual product. |

CI runs `cargo fmt --check`, Clippy with `-D warnings`, the tests against a PostgreSQL service, and `cargo package --list`.

## License

MIT, see [`LICENSE`](LICENSE). Parts are derived from Bagisto (MIT, © Webkul Software): see [`NOTICE.md`](NOTICE.md) and [`LICENSE-BAGISTO.md`](LICENSE-BAGISTO.md).
