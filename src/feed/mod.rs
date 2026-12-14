//! Restricted-party screening feed (`https://feed.tensorust.com`).
//!
//! Screen a business against DoD 1260H, Section 889, the FCC Covered List, UFLPA, BIOSECURE and
//! OFAC with owned or controlled affiliates, follow list changes, keep a watchlist and issue
//! verifiable screening badges.
//!
//! ```no_run
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::feed::{Client, ScreenParams};
//!
//! let client = Client::from_env()?; // TENSORUST_FEED_API_KEY or TENSORUST_API_KEY
//! let answer = client.screen(&ScreenParams::new("Huawei Technologies")).await?;
//! for r in &answer.results {
//!     println!("{}: {}", r.decision, r.reasons.join("; "));
//! }
//! # Ok(()) }
//! ```
//!
//! Get a key: <https://tensorust.com/restricted-parties?channel=sdk>

mod ops;
/// Request and response types, generated from the OpenAPI spec.
pub mod types;

pub use ops::*;
pub use types::*;

crate::http::define_client! {
    api: "feed",
    env: "TENSORUST_FEED_API_KEY",
    default_base: |_| DEFAULT_BASE_URL,
    checkout: "https://tensorust.com/restricted-parties?channel=sdk",
}

/// Default base URL.
pub const DEFAULT_BASE_URL: &str = "https://feed.tensorust.com";

/// Where to get a key for this API.
pub const CHECKOUT_URL: &str = "https://tensorust.com/restricted-parties?channel=sdk";
