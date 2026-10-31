//! The one error type the SDK returns.

use std::fmt;

use serde_json::Value;

use crate::types::TopUpLink;

/// Every failed call: a non-2xx answer, a missing token, a network error or a timeout.
///
/// A run that failed is not a `LoootError`. The gateway answers it with a 2xx and a run whose
/// `status` is `failed`; read `run.error` instead.
#[derive(Clone, Debug)]
pub struct LoootError {
    /// HTTP status. `0` for a network error or a timeout.
    pub status: u16,
    /// `error.code` from the body, else `http_<status>`. Local codes: `missing_token`,
    /// `network_error`, `timeout`, `invalid_response`, `wait_timeout`.
    pub code: String,
    /// `error.message` from the body, else `<METHOD> <path> failed with HTTP <status>`.
    pub message: String,
    /// `error.requestId`, else the `x-request-id` header.
    pub request_id: Option<String>,
    /// The decoded body. A body that is not JSON is kept as a JSON string.
    pub body: Option<Value>,
    /// True when the same call may succeed later. Read from `error.retryable` when the body
    /// has it, else from the status and code table in the SDK contract.
    pub retryable: bool,
    /// `error.retryHint` when the gateway sends one. Show it to the user as is.
    pub retry_hint: Option<String>,
    /// Body `retryAfterSeconds`, else the `retry-after` header.
    pub retry_after_seconds: Option<f64>,
    /// On a 402 `insufficient_balance`: where the user can add credit.
    pub top_up: Option<Box<TopUpLink>>,
}

impl LoootError {
    pub(crate) fn local(status: u16, code: &str, message: String, retryable: bool) -> Self {
        LoootError {
            status,
            code: code.to_string(),
            message,
            request_id: None,
            body: None,
            retryable,
            retry_hint: None,
            retry_after_seconds: None,
            top_up: None,
        }
    }

    /// Builds the error for a non-2xx answer.
    pub(crate) fn from_response(
        method: &str,
        path: &str,
        status: u16,
        header_request_id: Option<String>,
        header_retry_after: Option<f64>,
        text: &str,
    ) -> Self {
        let body: Option<Value> = if text.trim().is_empty() {
            None
        } else {
            Some(serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_string())))
        };
        let envelope = body.as_ref().and_then(|b| b.get("error")).filter(|e| e.is_object());
        let field = |name: &str| envelope.and_then(|e| e.get(name));
        let code = field("code")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("http_{status}"));
        let message = field("message")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("{method} {path} failed with HTTP {status}"));
        let request_id = field("requestId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or(header_request_id);
        let retryable = field("retryable")
            .and_then(Value::as_bool)
            .unwrap_or_else(|| default_retryable(status, &code));
        let retry_hint = field("retryHint").and_then(Value::as_str).map(str::to_string);
        let retry_after_seconds = body
            .as_ref()
            .and_then(|b| b.get("retryAfterSeconds"))
            .or_else(|| field("retryAfterSeconds"))
            .and_then(Value::as_f64)
            .or(header_retry_after);
        let top_up = body
            .as_ref()
            .and_then(|b| b.get("topUp"))
            .or_else(|| field("topUp"))
            .and_then(|v| serde_json::from_value::<TopUpLink>(v.clone()).ok())
            .map(Box::new);
        LoootError {
            status,
            code,
            message,
            request_id,
            body,
            retryable,
            retry_hint,
            retry_after_seconds,
            top_up,
        }
    }

    /// The link to show the user on a 402: `topUp.checkoutUrl` when set, else `dashboardUrl`.
    pub fn top_up_url(&self) -> Option<&str> {
        self.top_up.as_ref().and_then(|t| t.url())
    }
}

/// Retryable by status and code, for bodies that do not carry `error.retryable`.
pub(crate) fn default_retryable(status: u16, code: &str) -> bool {
    match status {
        0 | 429 | 500 => true,
        503 => code != "billing_unavailable",
        _ => false,
    }
}

impl fmt::Display for LoootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (status {}, code {}", self.message, self.status, self.code)?;
        if let Some(id) = &self.request_id {
            write!(f, ", request {id}")?;
        }
        write!(f, ")")
    }
}

impl std::error::Error for LoootError {}
