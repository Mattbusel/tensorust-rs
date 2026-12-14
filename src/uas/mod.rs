//! UAS airspace, Remote ID and MISB analysis (`https://uas.tensorust.com`).
//!
//! Check flight points against controlled and restricted airspace, analyze Remote ID captures and
//! MISB ST 0601 KLV metadata, repair MISB streams, and keep flights, incidents, zones and alerts.
//!
//! ```no_run
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::uas::{AirspaceCheckRequest, AirspacePoint, Client};
//!
//! let client = Client::from_env()?; // TENSORUST_UAS_API_KEY or TENSORUST_API_KEY
//! let body = AirspaceCheckRequest {
//!     points: vec![AirspacePoint { lat: 38.8977, lon: -77.0365, alt_m: Some(60.0), ..Default::default() }],
//!     ..Default::default()
//! };
//! let result = client.airspace_check(&Default::default(), &body).await?;
//! println!("{result:?}");
//! # Ok(()) }
//! ```
//!
//! Get a key: <https://uas.tensorust.com/api/checkout?plan=pro&channel=sdk>

mod ops;
/// Request and response types, generated from the OpenAPI spec.
pub mod types;

pub use ops::*;
pub use types::*;

crate::http::define_client! {
    api: "uas",
    env: "TENSORUST_UAS_API_KEY",
    default_base: |_| DEFAULT_BASE_URL,
    checkout: "https://uas.tensorust.com/api/checkout?plan=pro&channel=sdk",
}

/// Default base URL.
pub const DEFAULT_BASE_URL: &str = "https://uas.tensorust.com";

/// Where to get a key for this API.
pub const CHECKOUT_URL: &str = "https://uas.tensorust.com/api/checkout?plan=pro&channel=sdk";
