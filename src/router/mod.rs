//! Spend Router (`https://router.tensorust.com`).
//!
//! Per-request model selection that holds answer quality at the lowest cost, with gateway aliases
//! for OpenRouter, Vercel AI Gateway, LiteLLM, Bedrock and Cloudflare, and a grounding check that
//! flags answers stating numbers or names their source does not contain. Your provider keys never
//! leave your process: you call the chosen model yourself.
//!
//! The key comes from `TENSORUST_ROUTER_API_KEY` only (keys start with `trk_`); other products'
//! keys are not sent here. Without a key ([`Client::without_key`]), `route`, `decide` and
//! `check_grounding` run as the rate-limited demo.
//!
//! ```no_run
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::router::{Client, RouteRequest};
//!
//! let router = Client::without_key(); // or Client::from_env()? with TENSORUST_ROUTER_API_KEY
//! let body = RouteRequest {
//!     prompt: Some("Summarize this clause in one line.".into()),
//!     models: Some(vec!["openai/gpt-4o".into(), "openai/gpt-4o-mini".into()]),
//!     ..Default::default()
//! };
//! let decision = router.route(&body).await?;
//! println!("{:?} saves ~${:?}", decision.model, decision.est_savings_usd);
//! # Ok(()) }
//! ```
//!
//! Get a key: <https://router.tensorust.com/api/checkout?plan=pro&channel=sdk>

mod ops;
/// Request and response types, generated from the OpenAPI spec.
pub mod types;

pub use types::*;

crate::http::define_client! {
    api: "router",
    env: "TENSORUST_ROUTER_API_KEY",
    default_base: |_| DEFAULT_BASE_URL,
    checkout: "https://router.tensorust.com/api/checkout?plan=pro&channel=sdk",
}

/// Default base URL.
pub const DEFAULT_BASE_URL: &str = "https://router.tensorust.com";

/// Where to get a key for this API.
pub const CHECKOUT_URL: &str = "https://router.tensorust.com/api/checkout?plan=pro&channel=sdk";
