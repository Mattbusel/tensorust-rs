//! LLM price feed (`https://prices.tensorust.com`).
//!
//! Current and historical list prices for LLM models, a change feed, bill computation and cost
//! optimization over your own usage, price alerts and exports.
//!
//! ```no_run
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::prices::{Client, ListChangesParams};
//!
//! let client = Client::from_env()?; // TENSORUST_PRICES_API_KEY or TENSORUST_API_KEY
//! let price = client.get_price("openai", "gpt-4o").await?;
//! println!("{price:?}");
//! let changes = client
//!     .list_changes(&ListChangesParams { limit: Some(10), ..Default::default() })
//!     .await?;
//! println!("{changes:?}");
//! # Ok(()) }
//! ```
//!
//! Get a key: <https://prices.tensorust.com/checkout?plan=pro&interval=month&channel=sdk>

mod ops;
/// Request and response types, generated from the OpenAPI spec.
pub mod types;

pub use ops::*;
pub use types::*;

crate::http::define_client! {
    api: "prices",
    env: "TENSORUST_PRICES_API_KEY",
    default_base: |_| DEFAULT_BASE_URL,
    checkout: "https://prices.tensorust.com/checkout?plan=pro&interval=month&channel=sdk",
}

/// Default base URL.
pub const DEFAULT_BASE_URL: &str = "https://prices.tensorust.com";

/// Where to get a key for this API.
pub const CHECKOUT_URL: &str =
    "https://prices.tensorust.com/checkout?plan=pro&interval=month&channel=sdk";
