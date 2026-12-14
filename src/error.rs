use std::fmt;

/// Result alias used by every client method.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything a client call can fail with.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The API answered with a non-success status. `body` is the parsed JSON body (or the raw text
    /// as a JSON string when the body was not JSON) and `message` is its `error` field.
    #[error("{} {status}: {message}", api_status_label(*status))]
    Api {
        /// HTTP status code.
        status: u16,
        /// Response body.
        body: serde_json::Value,
        /// Human-readable message from the `{"error": ...}` body.
        message: String,
    },
    /// Transport failure: DNS, TLS, connection, timeout.
    #[error("request failed: {0}")]
    Http(#[from] reqwest::Error),
    /// The response was a success but did not match the expected shape.
    #[error("could not decode response at `{path}`: {source}")]
    Decode {
        /// JSON path of the value that failed to decode.
        path: String,
        /// Underlying serde error.
        source: serde_json::Error,
    },
    /// A JSON request body could not be serialized.
    #[error("could not encode request body: {0}")]
    Encode(serde_json::Error),
    /// [`from_env`](crate::feed::Client::from_env) found no key in the environment.
    #[error("no API key: set {0} or TENSORUST_API_KEY")]
    MissingApiKey(&'static str),
    /// The base URL given to a builder is not a valid absolute URL.
    #[error("invalid base URL `{0}`")]
    InvalidBaseUrl(String),
}

impl Error {
    /// HTTP status for [`Error::Api`], `None` otherwise.
    pub fn status(&self) -> Option<u16> {
        match self {
            Error::Api { status, .. } => Some(*status),
            Error::Http(e) => e.status().map(|s| s.as_u16()),
            _ => None,
        }
    }

    pub(crate) fn from_response(status: u16, raw: &[u8]) -> Self {
        let body: serde_json::Value = serde_json::from_slice(raw).unwrap_or_else(|_| {
            serde_json::Value::String(String::from_utf8_lossy(raw).into_owned())
        });
        let message = message_from(&body).unwrap_or_else(|| match &body {
            serde_json::Value::String(s) if !s.trim().is_empty() => truncate(s.trim(), 300),
            _ => format!("HTTP {status}"),
        });
        Error::Api {
            status,
            body,
            message,
        }
    }
}

fn message_from(body: &serde_json::Value) -> Option<String> {
    let pick = |v: &serde_json::Value| -> Option<String> {
        match v {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Object(o) => {
                o.get("message").and_then(|m| m.as_str()).map(str::to_owned)
            }
            _ => None,
        }
    };
    let obj = body.as_object()?;
    obj.get("error")
        .and_then(pick)
        .or_else(|| obj.get("message").and_then(pick))
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        let mut t: String = s.chars().take(n).collect();
        t.push_str("...");
        t
    }
}

fn api_status_label(status: u16) -> ApiLabel {
    ApiLabel(status)
}

struct ApiLabel(u16);

impl fmt::Display for ApiLabel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.0 >= 500 {
            "server error"
        } else {
            "API error"
        })
    }
}
