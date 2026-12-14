//! Official async Rust client for the Tensorust APIs.
//!
//! | Module | API | Key variable | Get a key |
//! |---|---|---|---|
//! | [`feed`] | Restricted-party screening feed | `TENSORUST_FEED_API_KEY` | <https://tensorust.com/restricted-parties?channel=sdk> |
//! | [`prices`] | LLM price feed | `TENSORUST_PRICES_API_KEY` | <https://prices.tensorust.com/checkout?plan=pro&interval=month&channel=sdk> |
//! | [`uas`] | UAS airspace, Remote ID and MISB analysis | `TENSORUST_UAS_API_KEY` | <https://uas.tensorust.com/api/checkout?plan=pro&channel=sdk> |
//! | [`pro`] | SBOM Attest, llm-budget, fin-primitives, CoreScout | `TENSORUST_PRO_API_KEY` | <https://sbom.tensorust.com/api/checkout?product=sbom&plan=pro&channel=sdk> |
//! | [`router`] | LLM spend router and grounding check | `TENSORUST_ROUTER_API_KEY` | <https://router.tensorust.com/api/checkout?plan=pro&channel=sdk> |
//! | [`spend`] | AI Spend: free AI bill audit, spend by team, budgets | `TENSORUST_SPEND_API_KEY` | <https://spend.tensorust.com/checkout?plan=team&channel=sdk-rust> |
//!
//! Every client reads its own variable and (except `router` and `spend`) falls back to `TENSORUST_API_KEY`. Keys go out as
//! `Authorization: Bearer <key>`. Each module is a cargo feature (`feed`, `prices`, `uas`, `pro`, `router`, `spend`),
//! all on by default. TLS uses rustls; turn off default features and enable `native-tls` to use
//! the platform stack.
//!
//! # Screening feed
//!
//! ```no_run
//! # #[cfg(feature = "feed")]
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::feed::{Client, ScreenParams};
//!
//! let feed = Client::from_env()?;
//! let answer = feed.screen(&ScreenParams::new("Huawei Technologies")).await?;
//! println!("{} result(s), plan {}", answer.count, answer.access);
//! # Ok(()) }
//! ```
//!
//! # LLM prices
//!
//! ```no_run
//! # #[cfg(feature = "prices")]
//! # async fn run() -> tensorust::Result<()> {
//! let prices = tensorust::prices::Client::from_env()?;
//! let gpt4o = prices.get_price("openai", "gpt-4o").await?;
//! println!("{gpt4o:?}");
//! # Ok(()) }
//! ```
//!
//! # UAS airspace
//!
//! ```no_run
//! # #[cfg(feature = "uas")]
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::uas::{AirspaceCheckRequest, AirspacePoint, Client};
//!
//! let uas = Client::from_env()?;
//! let body = AirspaceCheckRequest {
//!     points: vec![AirspacePoint { lat: 38.8977, lon: -77.0365, alt_m: Some(60.0), ..Default::default() }],
//!     ..Default::default()
//! };
//! let result = uas.airspace_check(&Default::default(), &body).await?;
//! println!("{result:?}");
//! # Ok(()) }
//! ```
//!
//! # Tensorust Pro
//!
//! ```no_run
//! # #[cfg(feature = "pro")]
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::pro::{Client, Product};
//!
//! // The host is picked from the key prefix; `.product(..)` sets it explicitly.
//! let pro = Client::builder().api_key_from_env().product(Product::Budget).build()?;
//! let check = pro.budget_check(&Default::default()).await?;
//! println!("{check:?}");
//! # Ok(()) }
//! ```
//!
//! # Errors
//!
//! A non-success status becomes [`Error::Api`] with the status, the JSON body and the message
//! from its `error` field:
//!
//! ```no_run
//! # #[cfg(feature = "pro")]
//! # async fn run() {
//! match tensorust::pro::Client::without_key().account_get_me().await {
//!     Err(tensorust::Error::Api { status: 401, message, .. }) => eprintln!("need a key: {message}"),
//!     other => println!("{other:?}"),
//! }
//! # }
//! ```
//!
//! Response types are generated from the published OpenAPI specs. Every struct keeps fields it does
//! not know in `extra` and fills missing ones with defaults, so server additions never break you.
#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]

mod error;
mod http;

#[cfg(feature = "feed")]
#[cfg_attr(docsrs, doc(cfg(feature = "feed")))]
pub mod feed;
#[cfg(feature = "prices")]
#[cfg_attr(docsrs, doc(cfg(feature = "prices")))]
pub mod prices;
#[cfg(feature = "pro")]
#[cfg_attr(docsrs, doc(cfg(feature = "pro")))]
pub mod pro;
#[cfg(feature = "router")]
#[cfg_attr(docsrs, doc(cfg(feature = "router")))]
pub mod router;
#[cfg(feature = "spend")]
#[cfg_attr(docsrs, doc(cfg(feature = "spend")))]
pub mod spend;
#[cfg(feature = "uas")]
#[cfg_attr(docsrs, doc(cfg(feature = "uas")))]
pub mod uas;

pub use error::{Error, Result};
pub use http::USER_AGENT;

/// Re-export of the `serde_json` version used in the public API.
pub use serde_json;

/// An undecoded response: CSV, HTML, SVG, KML, NDJSON, bytes or JSON, as the server sent it.
#[derive(Debug, Clone)]
pub struct RawResponse {
    /// HTTP status (2xx, or 304 when an `If-None-Match` matched).
    pub status: u16,
    /// `Content-Type` header.
    pub content_type: Option<String>,
    /// `ETag` header, for conditional downloads.
    pub etag: Option<String>,
    /// Response body.
    pub body: bytes::Bytes,
}

impl RawResponse {
    /// Body as UTF-8 text (invalid sequences replaced).
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// Body decoded as JSON into `T`.
    pub fn json<T: serde::de::DeserializeOwned>(&self) -> Result<T> {
        http::decode(&self.body)
    }

    /// Whether the server answered 304 Not Modified.
    pub fn not_modified(&self) -> bool {
        self.status == 304
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Decode {
            path: String::new(),
            source: e,
        }
    }
}
