//! Offline AI Spend tests against an in-process mock server.
#![cfg(feature = "spend")]

use tensorust::spend::Client;
use wiremock::matchers::{body_string, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CSV: &str = "date,model,input_tokens,output_tokens\n2026-11-01,gpt-4o,1000,10\n";

#[tokio::test]
async fn audit_posts_csv_and_decodes_totals() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/audit"))
        .and(query_param("channel", "sdk-rust"))
        .and(header("content-type", "text/csv"))
        .and(body_string(CSV))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "sources": ["openai"], "period": {"first_day": "2026-11-01", "last_day": "2026-11-01", "days": 1},
            "total_usd": 1.0, "monthly_usd": 30.44, "models": 1, "savings_found_monthly_usd": 20.0,
            "savings_found_yearly_usd": 240.0, "savings_pct": 65.7, "recommendations": 1,
            "unlock": "https://spend.tensorust.com/checkout?plan=team&channel=sdk-rust", "new_field": 1
        })))
        .expect(1)
        .mount(&server)
        .await;
    let c = Client::builder().base_url(server.uri()).build().unwrap();
    assert!(!c.has_api_key());
    let r = c.audit(CSV).await.unwrap();
    assert_eq!(r.monthly_usd, 30.44);
    assert_eq!(r.period.days, 1);
    assert!(r.extra.contains_key("new_field"));
}

#[tokio::test]
async fn plan_routes_send_key() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/budget/check"))
        .and(query_param("scope", "teams/Search"))
        .and(header("authorization", "Bearer asp_live_x"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"ok": true})))
        .expect(1)
        .mount(&server)
        .await;
    let c = Client::builder()
        .api_key("asp_live_x")
        .base_url(server.uri())
        .build()
        .unwrap();
    assert_eq!(c.budget_check("teams/Search").await.unwrap()["ok"], true);
}

#[tokio::test]
async fn missing_key_is_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/savings"))
        .respond_with(
            ResponseTemplate::new(401).set_body_json(serde_json::json!({"error": "missing key"})),
        )
        .mount(&server)
        .await;
    let c = Client::builder().base_url(server.uri()).build().unwrap();
    match c.savings().await {
        Err(tensorust::Error::Api { status: 401, .. }) => {}
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
#[ignore = "live: calls https://spend.tensorust.com/audit (free, no key)"]
async fn live_spend_audit() {
    let csv = "date,model,input_tokens,output_tokens\n2026-11-01,gpt-4o,4000000,900000\n2026-11-02,gpt-4o,5200000,1100000\n";
    let r = Client::without_key().audit(csv).await.unwrap();
    assert!(r.monthly_usd > 0.0 && !r.unlock.is_empty());
    println!(
        "monthly ${:.2}, savings ${:.2}/month, {}",
        r.monthly_usd, r.savings_found_monthly_usd, r.unlock
    );
}
