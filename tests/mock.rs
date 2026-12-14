//! Offline tests against an in-process mock server (started and stopped inside each test).
#![cfg(all(feature = "feed", feature = "prices", feature = "uas", feature = "pro"))]

use tensorust::{feed, pro, Error};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn sends_bearer_user_agent_and_query() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/screen"))
        .and(query_param("name", "Acme Supply LLC"))
        .and(query_param("country", "US"))
        .and(header("authorization", "Bearer urp_test"))
        .and(header("user-agent", tensorust::USER_AGENT))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "count": 1,
            "access": "feed",
            "results": [{"decision": "clear", "reasons": [], "brand_new_field": 7}],
            "another_new_field": true
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = feed::Client::builder()
        .api_key("urp_test")
        .base_url(server.uri())
        .build()
        .unwrap();
    let mut params = feed::ScreenParams::new("Acme Supply LLC");
    params.country = Some("US".into());
    let out = client.screen(&params).await.unwrap();
    assert_eq!(out.count, 1);
    assert_eq!(out.access, "feed");
    assert_eq!(out.results[0].decision, "clear");
    assert_eq!(out.results[0].extra["brand_new_field"], 7);
    assert_eq!(out.extra["another_new_field"], true);
    assert!(tensorust::USER_AGENT.starts_with("tensorust-rust/"));
}

#[tokio::test]
async fn path_params_are_encoded_and_json_body_sent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/prices/openai/gpt-4o%2Fmini"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v1/airspace/check"))
        .and(header("content-type", "application/json"))
        .and(body_json(
            serde_json::json!({"points": [{"lat": 1.5, "lon": 2.5, "alt_m": 60.0}]}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"results": []})))
        .expect(1)
        .mount(&server)
        .await;

    let prices = tensorust::prices::Client::builder()
        .api_key("k")
        .base_url(format!("{}/", server.uri()))
        .build()
        .unwrap();
    prices.get_price("openai", "gpt-4o/mini").await.unwrap();

    let uas = tensorust::uas::Client::builder()
        .api_key("k")
        .base_url(server.uri())
        .build()
        .unwrap();
    let body = tensorust::uas::AirspaceCheckRequest {
        points: vec![tensorust::uas::AirspacePoint {
            lat: 1.5,
            lon: 2.5,
            alt_m: Some(60.0),
            ..Default::default()
        }],
        ..Default::default()
    };
    uas.airspace_check(&Default::default(), &body)
        .await
        .unwrap();
}

#[tokio::test]
async fn error_body_becomes_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/me"))
        .respond_with(
            ResponseTemplate::new(401)
                .set_body_json(serde_json::json!({"error": "missing API key"})),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/sbom/projects"))
        .respond_with(ResponseTemplate::new(502).set_body_string("upstream down"))
        .mount(&server)
        .await;

    let client = pro::Client::builder()
        .base_url(server.uri())
        .build()
        .unwrap();
    assert!(!client.has_api_key());
    match client.account_get_me().await {
        Err(Error::Api {
            status,
            body,
            message,
        }) => {
            assert_eq!(status, 401);
            assert_eq!(message, "missing API key");
            assert_eq!(body["error"], "missing API key");
        }
        other => panic!("expected Api error, got {other:?}"),
    }
    let err = client.sbom_list_projects().await.unwrap_err();
    assert_eq!(err.status(), Some(502));
    assert!(err.to_string().contains("upstream down"), "{err}");

    let requests = server.received_requests().await.unwrap();
    assert!(requests
        .iter()
        .all(|r| !r.headers.contains_key("authorization")));
}

#[tokio::test]
async fn raw_and_csv_variants() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/screen/batch"))
        .and(query_param("format", "csv"))
        .and(header("content-type", "text/csv"))
        .respond_with(
            ResponseTemplate::new(200).set_body_raw("reference,name\n1,Acme\n", "text/csv"),
        )
        .mount(&server)
        .await;
    let client = feed::Client::builder()
        .api_key("k")
        .base_url(server.uri())
        .build()
        .unwrap();
    let params = feed::ScreenBatchParams {
        format: Some("csv".into()),
        ..Default::default()
    };
    let raw = client
        .screen_batch_csv_raw(&params, "name\nAcme\n")
        .await
        .unwrap();
    assert_eq!(raw.status, 200);
    assert_eq!(raw.content_type.as_deref(), Some("text/csv"));
    assert!(raw.text().starts_with("reference,name"));
}

#[test]
fn pro_host_follows_key_prefix() {
    let c = |k: &str| pro::Client::new(k).base_url().to_owned();
    assert_eq!(c("sap_live_x"), "https://sbom.tensorust.com");
    assert_eq!(c("lbp_live_x"), "https://budget.tensorust.com");
    assert_eq!(c("fpp_live_x"), "https://fin.tensorust.com");
    assert_eq!(c("cst_live_x"), "https://scout.tensorust.com");
    assert_eq!(c("other"), "https://sbom.tensorust.com");
    let b = pro::Client::builder()
        .api_key("sap_live_x")
        .product(pro::Product::Scout)
        .build()
        .unwrap();
    assert_eq!(b.base_url(), "https://scout.tensorust.com");
    assert!(pro::Product::Fin.checkout_url().ends_with("channel=sdk"));
}

#[test]
fn builder_rejects_bad_base_url_and_redacts_key() {
    let err = feed::Client::builder()
        .base_url("not a url")
        .build()
        .unwrap_err();
    assert!(matches!(err, Error::InvalidBaseUrl(_)));
    let c = feed::Client::new("urp_secret_value");
    assert!(!format!("{c:?}").contains("urp_secret_value"));
    assert_eq!(c.base_url(), feed::DEFAULT_BASE_URL);
}

#[test]
fn from_env_uses_specific_then_shared_variable() {
    // Only this test touches these variables.
    std::env::remove_var("TENSORUST_UAS_API_KEY");
    std::env::remove_var("TENSORUST_API_KEY");
    assert!(matches!(
        tensorust::uas::Client::from_env(),
        Err(Error::MissingApiKey("TENSORUST_UAS_API_KEY"))
    ));
    std::env::set_var("TENSORUST_API_KEY", "shared");
    assert!(tensorust::uas::Client::from_env().unwrap().has_api_key());
    std::env::remove_var("TENSORUST_API_KEY");
}

#[tokio::test]
async fn kyb_check_posts_company_and_owners() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/kyb"))
        .and(body_json(
            serde_json::json!({"company": {"name": "Acme Trading Ltd", "country": "GB"}}),
        ))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"decision": "clear"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let client = feed::Client::builder()
        .api_key("urp_test")
        .base_url(server.uri())
        .build()
        .unwrap();
    let body: feed::KybCheckRequest = serde_json::from_value(
        serde_json::json!({"company": {"name": "Acme Trading Ltd", "country": "GB"}}),
    )
    .unwrap();
    let out = client.kyb_check(&body).await.unwrap();
    assert_eq!(out["decision"], "clear");
}
