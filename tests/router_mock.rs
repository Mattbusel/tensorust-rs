//! Offline router tests against an in-process mock server.
#![cfg(feature = "router")]

use tensorust::router::{Client, GroundingRequest, RouteRequest};
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn route_posts_prompt_and_decodes_decision() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/route"))
        .and(header("authorization", "Bearer trk_test"))
        .and(body_json(serde_json::json!({"prompt": "What is 2+2?", "models": ["openai/gpt-4o", "openai/gpt-4o-mini"]})))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "decision_id": "dec_1", "demo": false, "model": "openai/gpt-4o-mini",
            "aliases": {"openrouter": "openai/gpt-4o-mini", "bedrock": null}, "est_savings_usd": 0.004
        })))
        .expect(1)
        .mount(&server)
        .await;
    let c = Client::builder()
        .api_key("trk_test")
        .base_url(server.uri())
        .build()
        .unwrap();
    let body = RouteRequest {
        prompt: Some("What is 2+2?".into()),
        models: Some(vec!["openai/gpt-4o".into(), "openai/gpt-4o-mini".into()]),
        ..Default::default()
    };
    let d = c.route(&body).await.unwrap();
    assert_eq!(d.model.as_deref(), Some("openai/gpt-4o-mini"));
    assert_eq!(d.est_savings_usd, Some(0.004));
}

#[tokio::test]
async fn grounding_without_key_sends_no_authorization() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/grounding"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "demo": true, "hallucination_probability": 0.5, "flagged": true,
            "unsupported": {"numbers": ["7"], "names": []}
        })))
        .mount(&server)
        .await;
    let c = Client::builder().base_url(server.uri()).build().unwrap();
    assert!(!c.has_api_key());
    let g = c
        .check_grounding(&GroundingRequest {
            source: "Revenue was $5M in 2024.".into(),
            answer: "Revenue was $7M.".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(g.flagged, Some(true));
    let reqs = server.received_requests().await.unwrap();
    assert!(reqs[0].headers.get("authorization").is_none());
}
