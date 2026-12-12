//! The test application: Rusty Register with this package installed, the store seeded by the
//! core's installer, against the isolated database `TEST_DATABASE_URL` names. Nothing here calls
//! an operator: the method is offline.

use std::sync::Mutex;

use laravel::foundation::ApplicationBuilder;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use rusty_register::http::auth;
use rusty_register::models::checkout::Cart as CartModel;
use rusty_register::models::customer::Customer;
use rusty_register::models::product::Product;
use rusty_register::models::sales::{Invoice, Order, OrderTransaction};
use rusty_register::models::user::Admin;
use rusty_register_cash_on_delivery::CashOnDeliveryServiceProvider;
use rusty_register_cash_on_delivery::method::CODE;
use serde_json::{Value, json};

/// The instructions an application may set as the method's default.
pub const DEFAULT_INSTRUCTIONS: &str = "Please have the exact amount ready for the courier.";

pub fn configure() -> ApplicationBuilder {
    rusty_register::testing::configure()
        .with_providers(|providers| {
            providers.add(CashOnDeliveryServiceProvider);
        })
        .with_envs([("CASH_ON_DELIVERY_ENABLED", "true")])
}

/// The method switched on.
pub fn create() -> Application {
    configure().create()
}

/// The package installed, the method left as it ships: off.
pub fn create_default() -> Application {
    configure().with_envs([("CASH_ON_DELIVERY_ENABLED", "")]).create()
}

/// The method switched on, with default instructions.
pub fn create_with_instructions() -> Application {
    configure()
        .with_envs([("CASH_ON_DELIVERY_INSTRUCTIONS", DEFAULT_INSTRUCTIONS)])
        .create()
}

/// A storefront visitor whose requests share one session.
pub struct Shopper {
    app: Application,
    cookie: Mutex<Option<String>>,
}

impl Shopper {
    pub fn new(app: &Application) -> Self {
        Self {
            app: app.clone(),
            cookie: Mutex::new(None),
        }
    }

    pub async fn send(&self, request: TestRequest) -> TestResponse {
        let name = self.app.config().session.cookie.clone();
        let request = match self.cookie.lock().unwrap().clone() {
            Some(value) => request.cookie(&name, value),
            None => request,
        };

        let response = request.await;
        if let Some(value) = response.cookie(&name) {
            *self.cookie.lock().unwrap() = Some(value);
        }

        response
    }

    pub async fn get(&self, uri: impl AsRef<str>) -> TestResponse {
        self.send(self.app.get(uri.as_ref())).await
    }

    pub async fn post_json(&self, uri: impl AsRef<str>, data: Value) -> TestResponse {
        self.send(self.app.post(uri.as_ref()).json(data)).await
    }

    /// Adds the product to the basket (or, with `buy_now`, to a buy now cart of its own).
    pub async fn add(&self, product: &Product, qty: i32, buy_now: bool) -> u32 {
        let response = self
            .post_json(
                "/api/checkout/cart",
                json!({ "product_id": product.id, "quantity": qty, "is_buy_now": i32::from(buy_now) }),
            )
            .await;
        response.assert_ok();

        response.json()["data"]["id"]
            .as_u64()
            .expect("the cart response names its cart") as u32
    }

    /// Saves the addresses and, for a cart that ships, free shipping: the payment methods offered.
    pub async fn address_and_ship(&self, extra: Value) -> Vec<String> {
        let mut billing = address();
        billing["use_for_shipping"] = json!(true);

        let addressed = self
            .post_json(
                "/api/checkout/onepage/addresses",
                merge(json!({ "billing": billing, "shipping": address() }), extra.clone()),
            )
            .await;
        addressed.assert_ok();

        let addressed = addressed.json();
        if addressed["data"]["payment_methods"].is_array() {
            return codes(&addressed["data"]);
        }

        let shipped = self
            .post_json(
                "/api/checkout/onepage/shipping-methods",
                merge(json!({ "shipping_method": "free_free" }), extra),
            )
            .await;
        shipped.assert_ok();

        codes(&shipped.json())
    }

    /// Chooses the payment method; the status checkout answers.
    pub async fn choose(&self, method: &str, extra: Value) -> TestResponse {
        self.post_json(
            "/api/checkout/onepage/payment-methods",
            merge(json!({ "payment": { "method": method } }), extra),
        )
        .await
    }

    /// Places the order.
    pub async fn place(&self, extra: Value) -> TestResponse {
        self.post_json("/api/checkout/onepage/orders", extra).await
    }

    /// A cart of the product, addressed, shipped and paying on delivery.
    pub async fn cart_paying_on_delivery(&self, product: &Product) -> u32 {
        let cart_id = self.add(product, 1, false).await;
        let offered = self.address_and_ship(json!({})).await;
        assert!(offered.contains(&CODE.to_owned()), "{offered:?}");
        self.choose(CODE, json!({})).await.assert_ok();

        cart_id
    }
}

/// The payment method codes of a `payment_methods` list.
pub fn codes(data: &Value) -> Vec<String> {
    data["payment_methods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|method| method["method"].as_str().map(str::to_owned))
        .collect()
}

/// The entry of the method in a `payment_methods` list.
pub fn entry<'a>(data: &'a Value, code: &str) -> Option<&'a Value> {
    data["payment_methods"]
        .as_array()?
        .iter()
        .find(|method| method["method"] == code)
}

pub fn address() -> Value {
    json!({
        "first_name": "Jane",
        "last_name": "Tester",
        "email": "jane.tester@example.test",
        "address": ["1 Example Street"],
        "city": "Testville",
        "postcode": "00000",
        "phone": "0000000000",
        "country": "US",
        "state": "CA",
    })
}

/// `$left` with `$right`'s keys over it.
pub fn merge(mut left: Value, right: Value) -> Value {
    if let (Value::Object(left), Value::Object(right)) = (&mut left, right) {
        left.extend(right);
    }
    left
}

/// An administrator of the store.
pub async fn admin() -> Admin {
    Admin::factory().create().await.expect("an administrator")
}

pub fn admin_session(admin: &Admin) -> Value {
    json!({ auth::admin::SESSION_KEY: admin.id })
}

/// An admin request as the panel's scripts send it.
pub fn admin_json(request: TestRequest, admin: &Admin) -> TestRequest {
    request
        .with_session(admin_session(admin))
        .header("accept", "application/json")
        .header("x-requested-with", "XMLHttpRequest")
}

/// Saves the method's fields through the admin configuration, as the panel's form does.
pub async fn configure_in_panel(app: &Application, fields: Value) {
    let admin = admin().await;

    app.post("/admin/configuration/sales/payment_methods")
        .with_session(admin_session(&admin))
        .json(json!({ "sales": { "payment_methods": { CODE: fields } } }))
        .await
        .assert_redirect()
        .assert_session_has(
            "success",
            rusty_register::support::translator::trans("admin::app.configuration.index.save-message", &[]),
        );
}

/// A store value of the method's setting, as the panel would save it for the default channel.
pub async fn store_setting(field: &str, value: &str) {
    create!(rusty_register::models::core::CoreConfig::factory() {
        code: format!("sales.payment_methods.{CODE}.{field}"),
        value: value.to_owned(),
        channel_code: Some("default".to_owned()),
        locale_code: Some("en".to_owned()),
    })
    .await
    .expect("the setting is stored");
}

/// A product of `type` at `price` with 100 in stock, created through the admin catalog.
pub async fn product(app: &Application, r#type: &str, price: f64) -> Product {
    let admin = admin().await;
    let sku = format!("cod-{}", laravel::str::random(10).to_lowercase());

    app.post("/admin/catalog/products/create")
        .with_session(admin_session(&admin))
        .json(json!({ "type": r#type, "attribute_family_id": 1, "sku": sku }))
        .await
        .assert_ok();

    let product = Product::query()
        .filter(Product::sku.eq(sku.as_str()))
        .first_or_fail()
        .await
        .expect("the product is stored");

    app.put(format!("/admin/catalog/products/edit/{}", product.id))
        .with_session(admin_session(&admin))
        .json(json!({
            "sku": product.sku,
            "url_key": product.sku,
            "name": format!("Test {}", r#type),
            "short_description": "Short description.",
            "description": "Description of the test product.",
            "price": price,
            "weight": 1,
            "product_number": product.sku,
            "channel": "default",
            "locale": "en",
            "status": 1,
            "visible_individually": 1,
            "guest_checkout": 1,
            "manage_stock": 1,
            "inventories": { "1": 100 },
        }))
        .await
        .assert_redirect();

    Product::query().find_or_fail(product.id).await.expect("the product")
}

pub async fn simple_product(app: &Application) -> Product {
    product(app, "simple", 25.0).await
}

pub async fn virtual_product(app: &Application) -> Product {
    product(app, "virtual", 15.0).await
}

pub async fn orders_of_cart(cart_id: u32) -> Vec<Order> {
    Order::query()
        .filter(Order::cart_id.eq(cart_id as i32))
        .get()
        .await
        .expect("the cart's orders")
}

pub async fn invoices_of(order: &Order) -> Vec<Invoice> {
    Invoice::query()
        .filter(Invoice::order_id.eq(Some(order.id)))
        .get()
        .await
        .expect("the order's invoices")
}

pub async fn transactions_of(order: &Order) -> Vec<OrderTransaction> {
    OrderTransaction::query()
        .filter(OrderTransaction::order_id.eq(order.id))
        .get()
        .await
        .expect("the order's transactions")
}

pub async fn fresh_order(order: &Order) -> Order {
    Order::find_or_fail(order.id).await.expect("the order")
}

/// A customer's cart the admin panel builds an order in, as `admin.sales.orders.create` does.
pub async fn admin_cart() -> (Customer, CartModel) {
    let customer = Customer::factory().create().await.expect("a customer");

    let cart = create!(CartModel::factory() {
        customer_id: customer.id,
        customer_first_name: customer.first_name.clone(),
        customer_last_name: customer.last_name.clone(),
        customer_email: customer.email.clone(),
        is_guest: false,
        is_active: false,
        items_count: None,
    })
    .await
    .expect("an admin cart");

    (customer, cart)
}

/// Fills the admin cart with the product, addresses it and ships it for free; the payment methods
/// the panel then offers.
pub async fn admin_cart_ready(app: &Application, admin: &Admin, cart: &CartModel, product: &Product) -> Vec<String> {
    admin_json(app.post(format!("/admin/sales/cart/{}/items", cart.id)), admin)
        .json(json!({ "product_id": product.id, "quantity": 2 }))
        .await
        .assert_ok();

    let mut billing = address();
    billing["use_for_shipping"] = json!(true);

    let addressed = admin_json(app.post(format!("/admin/sales/cart/{}/addresses", cart.id)), admin)
        .json(json!({ "billing": billing }))
        .await;
    addressed.assert_ok();

    let addressed = addressed.json();
    if addressed["data"]["payment_methods"].is_array() {
        return codes(&addressed["data"]);
    }

    let shipped = admin_json(
        app.post(format!("/admin/sales/cart/{}/shipping-methods", cart.id)),
        admin,
    )
    .json(json!({ "shipping_method": "free_free" }))
    .await;
    shipped.assert_ok();

    codes(&shipped.json())
}
