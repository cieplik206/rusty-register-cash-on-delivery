//! The package against the storefront: installation, availability, checkout, buy now, the admin
//! panel and invoicing, on an isolated PostgreSQL database (`TEST_DATABASE_URL`).

#![recursion_limit = "256"]
#![allow(dead_code)]

mod admin;
mod availability;
mod checkout;
mod install;
mod invoicing;
mod support;
