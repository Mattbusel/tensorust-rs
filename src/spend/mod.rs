//! AI Spend (`https://spend.tensorust.com`): AI/LLM spend management.
//!
//! [`Client::audit`] is free and needs no key: it audits an OpenAI or Anthropic usage export, AWS
//! Cost and Usage Report (Bedrock), Google Cloud billing export (Vertex AI), Azure cost export
//! (Azure OpenAI), OpenRouter activity, or a CSV with `date, model, input_tokens, output_tokens`,
//! and returns the monthly spend and how much of it can be saved.
//!
//! Every other method needs an account key (`asp_live_...`) from a Team or Business plan, from
//! `TENSORUST_SPEND_API_KEY`: spend by team, project and key, the line-item savings plan,
//! anomalies, budgets enforced against provider billing, and routing.
//!
//! ```no_run
//! # async fn run() -> tensorust::Result<()> {
//! let spend = tensorust::spend::Client::without_key();
//! let export = std::fs::read("usage.csv").unwrap();
//! let audit = spend.audit(export).await?;
//! println!("${:.2}/month, ${:.2}/month can be saved", audit.monthly_usd, audit.savings_found_monthly_usd);
//! # Ok(()) }
//! ```
//!
//! Get a key: <https://spend.tensorust.com/checkout?plan=team&channel=sdk-rust>

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::http::{encode_path, Body, Method, Request};
use crate::Result;

crate::http::define_client! {
    api: "spend",
    env: "TENSORUST_SPEND_API_KEY",
    default_base: |_| DEFAULT_BASE_URL,
    checkout: "https://spend.tensorust.com/checkout?plan=team&channel=sdk-rust",
}

/// Default base URL.
pub const DEFAULT_BASE_URL: &str = "https://spend.tensorust.com";

/// Where to get a key for this API.
pub const CHECKOUT_URL: &str = "https://spend.tensorust.com/checkout?plan=team&channel=sdk-rust";

/// Period an audited export covers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Period {
    /// First day in the export.
    pub first_day: String,
    /// Last day in the export.
    pub last_day: String,
    /// Days with usage.
    pub days: u32,
}

/// Free audit answer: totals and the size of the savings found.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AuditResult {
    /// Providers found in the export.
    pub sources: Vec<String>,
    /// Period the export covers.
    pub period: Period,
    /// Spend in the period, USD.
    pub total_usd: f64,
    /// Spend per month, USD.
    pub monthly_usd: f64,
    /// Number of models used.
    pub models: u32,
    /// Savings found per month, USD.
    pub savings_found_monthly_usd: f64,
    /// Savings found per year, USD.
    pub savings_found_yearly_usd: f64,
    /// Savings as a percentage of spend.
    pub savings_pct: f64,
    /// Number of recommendations behind the savings.
    pub recommendations: u32,
    /// Price table date.
    pub prices_as_of: String,
    /// Plan that lists each recommendation with its monthly dollars.
    pub unlock: String,
    /// What the plan adds.
    pub included_with_plan: Vec<String>,
    /// Fields this version does not know yet.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, Value>,
}

fn export_body(export: Vec<u8>) -> Body {
    let first = export.iter().copied().find(|b| !b.is_ascii_whitespace());
    let ct = if matches!(first, Some(b'{') | Some(b'[')) {
        "application/json"
    } else {
        "text/csv"
    };
    Body::Raw(export, ct)
}

impl Client {
    /// Free audit of a usage or billing export (up to 4 MB). Works without a key.
    ///
    /// `POST /audit`
    pub async fn audit(&self, export: impl Into<Vec<u8>>) -> Result<AuditResult> {
        let mut req = Request::new(
            Method::POST,
            "/audit".to_string(),
            export_body(export.into()),
        );
        req.query.push(("channel", "sdk-rust".to_string()));
        self.core.json(req).await
    }

    async fn get(&self, path: &str) -> Result<Value> {
        self.core
            .json(Request::new(Method::GET, path.to_string(), Body::None))
            .await
    }

    async fn send(&self, method: Method, path: &str, body: &Value) -> Result<Value> {
        self.core
            .json(Request::new(method, path.to_string(), Body::json(body)?))
            .await
    }

    /// Plan, status, limits and routing quota used. `GET /v1/me`
    pub async fn me(&self) -> Result<Value> {
        self.get("/v1/me").await
    }

    /// Provider connections. `GET /v1/connections`
    pub async fn connections(&self) -> Result<Value> {
        self.get("/v1/connections").await
    }

    /// Connect a provider account, e.g. `{"provider":"openai","admin_key":"..."}`. `POST /v1/connections`
    pub async fn connect(&self, body: &Value) -> Result<Value> {
        self.send(Method::POST, "/v1/connections", body).await
    }

    /// Remove a connection and its usage rows. `DELETE /v1/connections/{id}`
    pub async fn remove_connection(&self, id: &str) -> Result<Value> {
        let path = format!("/v1/connections/{}", encode_path(id));
        self.core
            .json(Request::new(Method::DELETE, path, Body::None))
            .await
    }

    /// Upload a usage or billing export to the account. `POST /v1/uploads`
    pub async fn upload(&self, export: impl Into<Vec<u8>>, label: &str) -> Result<Value> {
        let mut req = Request::new(
            Method::POST,
            "/v1/uploads".to_string(),
            export_body(export.into()),
        );
        req.query.push(("label", label.to_string()));
        self.core.json(req).await
    }

    /// Pull usage now and recompute. `POST /v1/sync`
    pub async fn sync(&self) -> Result<Value> {
        self.core
            .json(Request::new(
                Method::POST,
                "/v1/sync".to_string(),
                Body::None,
            ))
            .await
    }

    /// Month to date, forecast, and spend by team, project, key, model and provider. `GET /v1/overview`
    pub async fn overview(&self) -> Result<Value> {
        self.get("/v1/overview").await
    }

    /// Spikes and new spenders over the last 3 days. `GET /v1/anomalies`
    pub async fn anomalies(&self) -> Result<Value> {
        self.get("/v1/anomalies").await
    }

    /// Each workload's recommended model and levers with monthly dollars. `GET /v1/savings`
    pub async fn savings(&self) -> Result<Value> {
        self.get("/v1/savings").await
    }

    /// Caps with spent, leased, remaining and forecast. `GET /v1/budgets`
    pub async fn budgets(&self) -> Result<Value> {
        self.get("/v1/budgets").await
    }

    /// Set budget caps. `PUT /v1/budgets`
    pub async fn set_budgets(&self, body: &Value) -> Result<Value> {
        self.send(Method::PUT, "/v1/budgets", body).await
    }

    /// Remaining under every cap that governs `scope`. `GET /v1/budget/check`
    pub async fn budget_check(&self, scope: &str) -> Result<Value> {
        let mut req = Request::new(Method::GET, "/v1/budget/check".to_string(), Body::None);
        req.query.push(("scope", scope.to_string()));
        self.core.json(req).await
    }

    /// Reserve spend before a call (402 when a cap would be passed). `POST /v1/budget/lease`
    pub async fn lease(&self, scope: &str, usd: f64, ttl_seconds: u32) -> Result<Value> {
        let body = serde_json::json!({"scope": scope, "usd": usd, "ttl_seconds": ttl_seconds});
        self.send(Method::POST, "/v1/budget/lease", &body).await
    }

    /// Book actual spend for a lease. `POST /v1/budget/settle`
    pub async fn settle(&self, lease: &str, spent_usd: f64, model: Option<&str>) -> Result<Value> {
        let body = serde_json::json!({"lease": lease, "spent_usd": spent_usd, "model": model});
        self.send(Method::POST, "/v1/budget/settle", &body).await
    }

    /// Book spend without a lease. `POST /v1/budget/record`
    pub async fn record(&self, scope: &str, usd: f64) -> Result<Value> {
        self.send(
            Method::POST,
            "/v1/budget/record",
            &serde_json::json!({"scope": scope, "usd": usd}),
        )
        .await
    }

    /// Cheapest model that holds quality for a request. `POST /v1/route`
    pub async fn route(&self, body: &Value) -> Result<Value> {
        self.send(Method::POST, "/v1/route", body).await
    }

    /// Monthly reports. `GET /v1/reports`
    pub async fn reports(&self) -> Result<Value> {
        self.get("/v1/reports").await
    }

    /// One monthly report (`YYYY-MM`). `GET /v1/reports/{month}`
    pub async fn report(&self, month: &str) -> Result<Value> {
        self.get(&format!("/v1/reports/{}", encode_path(month)))
            .await
    }
}
