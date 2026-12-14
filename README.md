# tensorust

[![crates.io](https://img.shields.io/crates/v/tensorust.svg)](https://crates.io/crates/tensorust)
[![docs.rs](https://docs.rs/tensorust/badge.svg)](https://docs.rs/tensorust)
[![CI](https://github.com/Mattbusel/tensorust-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/Mattbusel/tensorust-rs/actions/workflows/ci.yml)

Official async Rust client for the Tensorust APIs. Typed requests and responses for every operation, generated from the published OpenAPI specs.

| Module | API | Get a key |
|---|---|---|
| `feed` | Restricted-party screening feed | https://tensorust.com/restricted-parties?channel=sdk |
| `prices` | LLM price feed | https://prices.tensorust.com/checkout?plan=pro&interval=month&channel=sdk |
| `uas` | UAS airspace, Remote ID and MISB analysis | https://uas.tensorust.com/api/checkout?plan=pro&channel=sdk |
| `pro` | SBOM Attest, llm-budget, fin-primitives, CoreScout | https://sbom.tensorust.com/api/checkout?product=sbom&plan=pro&channel=sdk |

```toml
[dependencies]
tensorust = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

```rust
use tensorust::feed::{Client, ScreenParams};

#[tokio::main]
async fn main() -> tensorust::Result<()> {
    let feed = Client::from_env()?; // TENSORUST_FEED_API_KEY, or TENSORUST_API_KEY
    let answer = feed.screen(&ScreenParams::new("Huawei Technologies")).await?;
    for r in &answer.results {
        println!("{}: {}", r.decision, r.reasons.join("; "));
    }

    let prices = tensorust::prices::Client::from_env()?;
    println!("{:?}", prices.get_price("openai", "gpt-4o").await?);
    Ok(())
}
```

- Keys: `Client::new(key)` or `Client::from_env()` (`TENSORUST_FEED_API_KEY`, `TENSORUST_PRICES_API_KEY`, `TENSORUST_UAS_API_KEY`, `TENSORUST_PRO_API_KEY`, each falling back to `TENSORUST_API_KEY`). Sent as `Authorization: Bearer`.
- `Client::builder()` sets a base URL, a timeout or your own `reqwest::Client`.
- Errors: `tensorust::Error::Api { status, body, message }` carries the API's `{"error": ...}` body.
- CSV, HTML, SVG, KML and binary answers come from the `_raw` / `_csv` / `_bytes` method variants.
- Cargo features: `feed`, `prices`, `uas`, `pro` and `rustls` (all default); `native-tls` instead of `rustls`.

Full API reference: https://docs.rs/tensorust

## License

MIT, Tensorust LLC.
