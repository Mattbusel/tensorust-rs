// Some helpers are only used by a subset of the API features.
#![cfg_attr(
    not(all(feature = "feed", feature = "prices", feature = "uas", feature = "pro")),
    allow(dead_code)
)]

use std::time::Duration;

use bytes::Bytes;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use serde::de::DeserializeOwned;
use serde::Serialize;

pub(crate) use reqwest::Method;

use crate::{Error, RawResponse, Result};

/// `tensorust-rust/<version>`, sent as the User-Agent on every request.
pub const USER_AGENT: &str = concat!("tensorust-rust/", env!("CARGO_PKG_VERSION"));

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) enum Body {
    None,
    Json(Vec<u8>),
    Raw(Vec<u8>, &'static str),
}

impl Body {
    pub(crate) fn json<T: Serialize + ?Sized>(value: &T) -> Result<Self> {
        serde_json::to_vec(value)
            .map(Body::Json)
            .map_err(Error::Encode)
    }
}

pub(crate) struct Request {
    method: Method,
    path: String,
    body: Body,
    pub(crate) query: Vec<(&'static str, String)>,
    pub(crate) headers: Vec<(&'static str, String)>,
}

impl Request {
    pub(crate) fn new(method: Method, path: String, body: Body) -> Self {
        Request {
            method,
            path,
            body,
            query: Vec::new(),
            headers: Vec::new(),
        }
    }
}

/// Percent-encodes one path segment.
pub(crate) fn encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Shared transport for every API client.
#[derive(Clone)]
pub(crate) struct Core {
    http: reqwest::Client,
    base: reqwest::Url,
    key: Option<String>,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base.as_str())
            .field("api_key", &self.key.as_ref().map(|_| "<redacted>"))
            .finish()
    }
}

impl Core {
    pub(crate) fn new(
        base: &str,
        key: Option<String>,
        http: Option<reqwest::Client>,
        timeout: Option<Duration>,
    ) -> Result<Self> {
        let trimmed = base.trim_end_matches('/');
        let base =
            reqwest::Url::parse(trimmed).map_err(|_| Error::InvalidBaseUrl(base.to_owned()))?;
        if base.cannot_be_a_base() {
            return Err(Error::InvalidBaseUrl(trimmed.to_owned()));
        }
        let http = match http {
            Some(h) => h,
            None => reqwest::Client::builder()
                .user_agent(USER_AGENT)
                .timeout(timeout.unwrap_or(DEFAULT_TIMEOUT))
                .build()?,
        };
        let key = key.map(|k| k.trim().to_owned()).filter(|k| !k.is_empty());
        Ok(Core { http, base, key })
    }

    pub(crate) fn base_url(&self) -> &str {
        self.base.as_str().trim_end_matches('/')
    }

    pub(crate) fn has_key(&self) -> bool {
        self.key.is_some()
    }

    async fn send(&self, req: Request, accept: &str) -> Result<(u16, HeaderMap, Bytes)> {
        let mut url = self.base.clone();
        let prefix = url.path().trim_end_matches('/').to_owned();
        url.set_path(&format!("{prefix}{}", req.path));
        if !req.query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in &req.query {
                pairs.append_pair(k, v);
            }
        }
        let mut headers = HeaderMap::new();
        headers.insert(
            ACCEPT,
            HeaderValue::from_str(accept).expect("static accept"),
        );
        headers.insert(
            reqwest::header::USER_AGENT,
            HeaderValue::from_static(USER_AGENT),
        );
        if let Some(key) = &self.key {
            if let Ok(mut v) = HeaderValue::from_str(&format!("Bearer {key}")) {
                v.set_sensitive(true);
                headers.insert(AUTHORIZATION, v);
            }
        }
        for (k, v) in &req.headers {
            if let (Ok(name), Ok(value)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                headers.insert(name, value);
            }
        }
        let mut builder = self.http.request(req.method, url).headers(headers);
        match req.body {
            Body::None => {}
            Body::Json(b) => {
                builder = builder.header(CONTENT_TYPE, "application/json").body(b);
            }
            Body::Raw(b, ct) => {
                builder = builder.header(CONTENT_TYPE, ct).body(b);
            }
        }
        let resp = builder.send().await?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let bytes = resp.bytes().await?;
        Ok((status, headers, bytes))
    }

    async fn send_ok(&self, req: Request, accept: &str) -> Result<(u16, HeaderMap, Bytes)> {
        let (status, headers, bytes) = self.send(req, accept).await?;
        if (200..300).contains(&status) {
            Ok((status, headers, bytes))
        } else {
            Err(Error::from_response(status, &bytes))
        }
    }

    pub(crate) async fn json<T: DeserializeOwned>(&self, req: Request) -> Result<T> {
        let (_, _, bytes) = self.send_ok(req, "application/json").await?;
        decode(&bytes)
    }

    pub(crate) async fn text(&self, req: Request) -> Result<String> {
        let (_, _, bytes) = self.send_ok(req, "*/*").await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    #[allow(dead_code)]
    pub(crate) async fn bytes(&self, req: Request) -> Result<Bytes> {
        let (_, _, bytes) = self.send_ok(req, "*/*").await?;
        Ok(bytes)
    }

    pub(crate) async fn raw(&self, req: Request) -> Result<RawResponse> {
        let (status, headers, body) = self.send(req, "*/*").await?;
        if !(200..300).contains(&status) && status != 304 {
            return Err(Error::from_response(status, &body));
        }
        Ok(RawResponse {
            status,
            content_type: headers
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
            etag: headers
                .get(reqwest::header::ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
            body,
        })
    }
}

pub(crate) fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
    let de = &mut serde_json::Deserializer::from_slice(bytes);
    serde_path_to_error::deserialize(de).map_err(|e| Error::Decode {
        path: e.path().to_string(),
        source: e.into_inner(),
    })
}

/// Defines a per-API `Client` and `ClientBuilder`.
macro_rules! define_client {
    (
        api: $api:literal,
        env: $env:literal,
        default_base: $default_base:expr,
        checkout: $checkout:literal $(,)?
    ) => {
        /// Async client for this API. Cheap to clone; clones share one connection pool.
        #[derive(Debug, Clone)]
        pub struct Client {
            pub(crate) core: $crate::http::Core,
        }

        impl Client {
            /// Client that sends `key` as `Authorization: Bearer <key>`.
            #[doc = concat!("\n\nNo key yet? Get one: <", $checkout, ">")]
            pub fn new(key: impl Into<String>) -> Self {
                Self::builder()
                    .api_key(key)
                    .build()
                    .expect("default client configuration is valid")
            }

            #[doc = concat!("Client keyed from `", $env, "`, falling back to `TENSORUST_API_KEY`.")]
            pub fn from_env() -> $crate::Result<Self> {
                let key = $crate::http::env_key($env).ok_or($crate::Error::MissingApiKey($env))?;
                Self::builder().api_key(key).build()
            }

            /// Client without a key, for the public endpoints.
            pub fn without_key() -> Self {
                Self::builder()
                    .build()
                    .expect("default client configuration is valid")
            }

            /// Builder for a base URL override, a custom `reqwest::Client` or a timeout.
            pub fn builder() -> ClientBuilder {
                ClientBuilder::default()
            }

            /// Base URL every request goes to.
            pub fn base_url(&self) -> &str {
                self.core.base_url()
            }

            /// Whether this client sends an API key.
            pub fn has_api_key(&self) -> bool {
                self.core.has_key()
            }
        }

        /// Builder for [`Client`].
        #[derive(Default)]
        pub struct ClientBuilder {
            key: Option<String>,
            base_url: Option<String>,
            http: Option<reqwest::Client>,
            timeout: Option<std::time::Duration>,
        }

        impl std::fmt::Debug for ClientBuilder {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct("ClientBuilder")
                    .field("api_key", &self.key.as_ref().map(|_| "<redacted>"))
                    .field("base_url", &self.base_url)
                    .field("timeout", &self.timeout)
                    .finish()
            }
        }

        impl ClientBuilder {
            /// API key, sent as `Authorization: Bearer <key>`.
            pub fn api_key(mut self, key: impl Into<String>) -> Self {
                self.key = Some(key.into());
                self
            }

            #[doc = concat!("Key from `", $env, "` or `TENSORUST_API_KEY`, if either is set.")]
            pub fn api_key_from_env(mut self) -> Self {
                if let Some(k) = $crate::http::env_key($env) {
                    self.key = Some(k);
                }
                self
            }

            /// Override the base URL (for a proxy, a staging host or a mock server).
            pub fn base_url(mut self, url: impl Into<String>) -> Self {
                self.base_url = Some(url.into());
                self
            }

            /// Use your own `reqwest::Client`. Its user agent and timeout are used as configured;
            /// the `User-Agent` header is still set per request.
            pub fn http_client(mut self, client: reqwest::Client) -> Self {
                self.http = Some(client);
                self
            }

            /// Total request timeout (default 60 seconds). Ignored with [`http_client`](Self::http_client).
            pub fn timeout(mut self, timeout: std::time::Duration) -> Self {
                self.timeout = Some(timeout);
                self
            }

            /// Build the client.
            pub fn build(self) -> $crate::Result<Client> {
                let default_base: fn(Option<&str>) -> &'static str = $default_base;
                let base = match self.base_url {
                    Some(b) => b,
                    None => default_base(self.key.as_deref()).to_owned(),
                };
                Ok(Client {
                    core: $crate::http::Core::new(&base, self.key, self.http, self.timeout)?,
                })
            }
        }
    };
}

pub(crate) use define_client;

pub(crate) fn env_key(var: &str) -> Option<String> {
    // The router (trk_...) and AI Spend (asp_...) accept only their own keys, so they never fall back
    // to TENSORUST_API_KEY.
    let vars: &[&str] = if var == "TENSORUST_ROUTER_API_KEY" || var == "TENSORUST_SPEND_API_KEY" {
        &[var]
    } else {
        &[var, "TENSORUST_API_KEY"]
    };
    vars.iter()
        .filter_map(|v| std::env::var(v).ok())
        .map(|v| v.trim().to_owned())
        .find(|v| !v.is_empty())
}
