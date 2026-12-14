//! Tensorust Pro APIs: SBOM Attest Pro, llm-budget Pro, fin-primitives Pro and CoreScout Team.
//!
//! One client covers all four products. Each product has its own host and key prefix; the client
//! picks the host from the key (`sap_live_` sbom, `lbp_live_` budget, `fpp_live_` fin,
//! `cst_live_` scout), or set it with [`ClientBuilder::product`] / [`ClientBuilder::base_url`].
//!
//! ```no_run
//! # async fn run() -> tensorust::Result<()> {
//! use tensorust::pro::{Client, SbomGetReleaseParams};
//!
//! let client = Client::from_env()?; // TENSORUST_PRO_API_KEY or TENSORUST_API_KEY
//! let me = client.account_get_me().await?;
//! println!("{me:?}");
//! let release = client
//!     .sbom_get_release(&SbomGetReleaseParams::new("my-service", "1.4.0"))
//!     .await?;
//! println!("{release:?}");
//! # Ok(()) }
//! ```
//!
//! Get a key: <https://sbom.tensorust.com/api/checkout?product=sbom&plan=pro&channel=sdk>

mod ops;
/// Request and response types, generated from the OpenAPI spec.
pub mod types;

pub use ops::*;
pub use types::*;

crate::http::define_client! {
    api: "pro",
    env: "TENSORUST_PRO_API_KEY",
    default_base: |key| Product::from_key(key.unwrap_or("")).unwrap_or(Product::Sbom).base_url(),
    checkout: "https://sbom.tensorust.com/api/checkout?product=sbom&plan=pro&channel=sdk",
}

/// Default base URL (SBOM Attest Pro).
pub const DEFAULT_BASE_URL: &str = "https://sbom.tensorust.com";

/// Where to get a key for SBOM Attest Pro. See [`Product::checkout_url`] for the others.
pub const CHECKOUT_URL: &str =
    "https://sbom.tensorust.com/api/checkout?product=sbom&plan=pro&channel=sdk";

/// A Tensorust Pro product. Keys only work for their own product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Product {
    /// SBOM Attest Pro (`sap_live_` keys).
    Sbom,
    /// llm-budget Pro (`lbp_live_` keys).
    Budget,
    /// fin-primitives Pro (`fpp_live_` keys).
    Fin,
    /// CoreScout Team (`cst_live_` keys).
    Scout,
}

impl Product {
    /// The product's API host.
    pub fn base_url(self) -> &'static str {
        match self {
            Product::Sbom => "https://sbom.tensorust.com",
            Product::Budget => "https://budget.tensorust.com",
            Product::Fin => "https://fin.tensorust.com",
            Product::Scout => "https://scout.tensorust.com",
        }
    }

    /// Where to get a key for the product.
    pub fn checkout_url(self) -> &'static str {
        match self {
            Product::Sbom => {
                "https://sbom.tensorust.com/api/checkout?product=sbom&plan=pro&channel=sdk"
            }
            Product::Budget => {
                "https://budget.tensorust.com/api/checkout?product=budget&plan=pro&channel=sdk"
            }
            Product::Fin => {
                "https://fin.tensorust.com/api/checkout?product=fin&plan=pro&channel=sdk"
            }
            Product::Scout => {
                "https://scout.tensorust.com/api/checkout?product=scout&plan=pro&channel=sdk"
            }
        }
    }

    /// The product a key belongs to, from its prefix.
    pub fn from_key(key: &str) -> Option<Product> {
        let key = key.trim();
        [
            ("sap_", Product::Sbom),
            ("lbp_", Product::Budget),
            ("fpp_", Product::Fin),
            ("cst_", Product::Scout),
        ]
        .into_iter()
        .find(|(p, _)| key.starts_with(p))
        .map(|(_, product)| product)
    }
}

impl ClientBuilder {
    /// Send requests to this product's host.
    pub fn product(self, product: Product) -> Self {
        self.base_url(product.base_url())
    }
}
