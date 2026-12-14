# Changelog

## 0.2.0 - 2026-12-14

- New `router` module (cargo feature `router`, on by default): typed client for the Spend Router
  (router.tensorust.com) generated from its OpenAPI spec: `route`, `report_usage`, `get_usage`, `decide`,
  `check_grounding`, `list_models`, `get_benchmark`. Key from `TENSORUST_ROUTER_API_KEY` only; without one,
  routing and grounding run as the keyless demo.

## 0.1.0 (2026-12-14)

- First release: async clients for the Tensorust screening feed (`feed`), LLM price feed (`prices`), UAS API (`uas`) and Tensorust Pro (`pro`: SBOM Attest, llm-budget, fin-primitives, CoreScout).
- One method per operation (88 operations), typed request parameters, bodies and responses generated from the OpenAPI 3.1 specs by `scripts/generate.py`.
- `Client::new`, `Client::from_env`, `Client::builder` (base URL, timeout, custom `reqwest::Client`); Bearer auth; `tensorust-rust/<version>` User-Agent.
- `Error::Api { status, body, message }` from the `{"error": ...}` body.
- Forward compatible: unknown response fields land in `extra`, missing ones default.
