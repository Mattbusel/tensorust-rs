//! Live tests against the production APIs. Ignored by default; run with
//! `cargo test --test live -- --ignored --nocapture` and keys in TENSORUST_FEED_API_KEY,
//! TENSORUST_PRICES_API_KEY and TENSORUST_UAS_API_KEY. Read-only and small.
#![cfg(all(feature = "feed", feature = "prices", feature = "uas", feature = "pro"))]

use tensorust::{feed, prices, pro, uas, Error};

fn report<T: std::fmt::Debug>(
    label: &str,
    extra: &serde_json::Map<String, serde_json::Value>,
    _v: &T,
) {
    let unknown: Vec<&String> = extra.keys().collect();
    println!("{label}: ok; fields not in spec: {unknown:?}");
}

#[tokio::test]
#[ignore = "live: needs TENSORUST_FEED_API_KEY"]
async fn live_feed() {
    let client = feed::Client::from_env().expect("TENSORUST_FEED_API_KEY");
    let screen = client
        .screen(&feed::ScreenParams::new("Huawei Technologies"))
        .await
        .unwrap();
    assert!(!screen.results.is_empty());
    report("feed GET /v1/screen", &screen.extra, &screen);
    for r in &screen.results {
        println!(
            "  decision={} extra={:?}",
            r.decision,
            r.extra.keys().collect::<Vec<_>>()
        );
    }
    let key = client.evidence_key().await.unwrap();
    report("feed GET /v1/evidence-key", &key.extra, &key);
}

#[tokio::test]
#[ignore = "live: needs TENSORUST_PRICES_API_KEY"]
async fn live_prices() {
    let client = prices::Client::from_env().expect("TENSORUST_PRICES_API_KEY");
    let price = client.get_price("openai", "gpt-4o").await.unwrap();
    report("prices GET /v1/prices/openai/gpt-4o", &price.extra, &price);
    let changes = client
        .list_changes(&prices::ListChangesParams {
            limit: Some(2),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(changes.events.len() <= 2);
    report("prices GET /v1/changes?limit=2", &changes.extra, &changes);
}

#[tokio::test]
#[ignore = "live: needs TENSORUST_UAS_API_KEY"]
async fn live_uas() {
    let client = uas::Client::from_env().expect("TENSORUST_UAS_API_KEY");
    let me = client.get_account().await.unwrap();
    report("uas GET /api/v1/me", &me.extra, &me);
    let body = uas::AirspaceCheckRequest {
        points: vec![uas::AirspacePoint {
            lat: 38.8977,
            lon: -77.0365,
            alt_m: Some(60.0),
            ..Default::default()
        }],
        ..Default::default()
    };
    let result = client
        .airspace_check(&Default::default(), &body)
        .await
        .unwrap();
    report("uas POST /api/v1/airspace/check", &result.extra, &result);
}

#[tokio::test]
#[ignore = "live: network"]
async fn live_pro_public_and_unauthorized() {
    let client = pro::Client::without_key();
    let key = client.sbom_get_verify_key().await.unwrap();
    report("pro GET /api/sbom/verify", &key.extra, &key);
    match client.account_get_me().await {
        Err(Error::Api {
            status: 401,
            message,
            ..
        }) => println!("pro GET /api/me without key: 401 ({message})"),
        other => panic!("expected 401, got {other:?}"),
    }
}
