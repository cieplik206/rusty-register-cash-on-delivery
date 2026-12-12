# Notices

This package is part of [Rusty Register](https://github.com/cieplik206/rusty-register), an independent Rust port of [Bagisto](https://bagisto.com) 2.5.1. It is not affiliated with or endorsed by Webkul Software.

## Bagisto

The following are derived from Bagisto 2.5.1, © 2010–2025 Webkul Software, MIT licensed (see `LICENSE-BAGISTO.md`), by way of Rusty Register:

- the behaviour of the cash on delivery method (`Webkul\Payment\Payment\CashOnDelivery`, its availability for carts of stockable items only, and `Webkul\Payment\Listeners\GenerateInvoice`);
- the method's admin configuration section, `resources/data/system_config.json` (from `Webkul/Admin/src/Config/system.php`);
- the translations under `resources/lang` (from the admin package's language files);
- the logo `public/images/cash-on-delivery.png` (from the shop theme's images).

## Rusty Register

The code is adapted from Rusty Register's built-in cash on delivery method, MIT licensed.
