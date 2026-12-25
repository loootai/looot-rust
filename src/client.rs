//! The async client.

use std::fmt;
use std::time::{Duration, Instant};

use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::error::LoootError;
use crate::params::*;
use crate::types::*;
use crate::{DEFAULT_BASE_URL, VERSION};

/// Default per-request timeout: enough for a 60 second `wait`.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(75);
/// Default number of automatic retries on 429 and retryable 503 answers.
pub const DEFAULT_MAX_RETRIES: u32 = 2;
/// Longest wait between two automatic retries.
const MAX_RETRY_WAIT: Duration = Duration::from_secs(30);
/// Longest `X-Looot-Agent` value.
const MAX_AGENT_CHARS: usize = 64;

/// Everything but RFC 3986 unreserved characters, so an id is always one path segment.
const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// Percent-encodes one path segment: `a/b` becomes `a%2Fb`.
pub(crate) fn segment(value: &str) -> String {
    utf8_percent_encode(value, SEGMENT).to_string()
}

/// A new idempotency key: `sdk-` followed by a UUID v4.
pub fn new_idempotency_key() -> String {
    format!("sdk-{}", uuid::Uuid::new_v4())
}

/// The `User-Agent` this SDK sends: `looot-rust/<version> rustc/<version>`.
pub fn user_agent() -> String {
    format!("looot-rust/{} rustc/{}", VERSION, env!("LOOOT_RUSTC_VERSION"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Auth {
    /// Free public route: never sends `Authorization`.
    Public,
    /// Token route: fails with `missing_token` when there is no token.
    Token,
}

/// Configures a [`Looot`] client.
#[derive(Clone, Default)]
pub struct LoootBuilder {
    token: Option<String>,
    base_url: Option<String>,
    timeout: Option<Duration>,
    agent: Option<String>,
    max_retries: Option<u32>,
    http: Option<reqwest::Client>,
}

impl fmt::Debug for LoootBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoootBuilder")
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("agent", &self.agent)
            .field("max_retries", &self.max_retries)
            .finish()
    }
}

impl LoootBuilder {
    /// The bearer token. When unset, the client reads `LOOOT_TOKEN`, then `LOOOT_API_KEY`.
    /// An explicit empty string means no token and skips the environment.
    pub fn token(mut self, token: impl Into<String>) -> Self {
        self.token = Some(token.into());
        self
    }

    /// Overrides `https://api.looot.ai`. Trailing slashes are stripped.
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// Per-request timeout. Default 75 seconds.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Your app or agent name, sent as `X-Looot-Agent` (at most 64 characters). Analytics only.
    pub fn agent(mut self, agent: impl Into<String>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    /// Automatic retries on 429 and retryable 503 answers, with the same idempotency key.
    /// Default 2. `0` turns them off.
    pub fn max_retries(mut self, retries: u32) -> Self {
        self.max_retries = Some(retries);
        self
    }

    /// Uses your own `reqwest::Client`. The builder's timeout still applies per request.
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http = Some(client);
        self
    }

    /// Builds the client.
    pub fn build(self) -> Result<Looot, LoootError> {
        let token = match self.token {
            Some(token) => Some(token),
            None => env_token("LOOOT_TOKEN").or_else(|| env_token("LOOOT_API_KEY")),
        }
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
        let http = match self.http {
            Some(http) => http,
            None => reqwest::Client::builder().build().map_err(|e| {
                LoootError::local(
                    0,
                    "network_error",
                    format!("could not build the HTTP client: {e}"),
                    false,
                )
            })?,
        };
        let agent = self
            .agent
            .map(|a| a.trim().chars().take(MAX_AGENT_CHARS).collect::<String>())
            .filter(|a| !a.is_empty());
        Ok(Looot {
            http,
            token,
            base_url: self
                .base_url
                .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
                .trim_end_matches('/')
                .to_string(),
            timeout: self.timeout.unwrap_or(DEFAULT_TIMEOUT),
            agent,
            max_retries: self.max_retries.unwrap_or(DEFAULT_MAX_RETRIES),
        })
    }
}

fn env_token(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Client for the looot REST API. Cheap to clone; clones share one connection pool.
#[derive(Clone)]
pub struct Looot {
    http: reqwest::Client,
    token: Option<String>,
    base_url: String,
    timeout: Duration,
    agent: Option<String>,
    max_retries: u32,
}

impl fmt::Debug for Looot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Looot")
            .field("base_url", &self.base_url)
            .field("token", &self.token.as_ref().map(|_| "<redacted>"))
            .field("timeout", &self.timeout)
            .field("agent", &self.agent)
            .field("max_retries", &self.max_retries)
            .finish()
    }
}

impl Looot {
    /// A client with the defaults: token from `LOOOT_TOKEN` (or `LOOOT_API_KEY`),
    /// base URL `https://api.looot.ai`, 75 second timeout, 2 retries.
    pub fn new() -> Result<Self, LoootError> {
        LoootBuilder::default().build()
    }

    /// A client with this token and the other defaults.
    pub fn with_token(token: impl Into<String>) -> Result<Self, LoootError> {
        LoootBuilder::default().token(token).build()
    }

    /// Configures a client.
    pub fn builder() -> LoootBuilder {
        LoootBuilder::default()
    }

    /// The base URL in use, without a trailing slash.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// True when the client has a token.
    pub fn has_token(&self) -> bool {
        self.token.is_some()
    }

    // ---------- free, no token ----------

    /// `GET /v1/catalog/overview`. Free, no token. Categories, platforms and jobs with counts
    /// and cheapest prices.
    pub async fn catalog_overview(&self, params: &CatalogOverviewParams) -> Result<CatalogOverview, LoootError> {
        self.get("/v1/catalog/overview".into(), params.to_query(), Auth::Public)
            .await
    }

    /// `GET /v1/public-catalog`. Free, no token. Cursor paged.
    pub async fn public_catalog(&self, params: &PublicCatalogParams) -> Result<PublicCatalogPage, LoootError> {
        self.get("/v1/public-catalog".into(), params.to_query(), Auth::Public)
            .await
    }

    /// `GET /v1/public-catalog/{catalogItemId}`. Free, no token.
    pub async fn public_catalog_item(&self, catalog_item_id: &str) -> Result<PublicCatalogItem, LoootError> {
        let path = format!("/v1/public-catalog/{}", segment(catalog_item_id));
        self.get(path, Query::new(), Auth::Public).await
    }

    /// `POST /v1/public-catalog/compare`. Free, no token. Takes 2 to 20 catalog item ids.
    pub async fn compare_public_catalog<S: AsRef<str>>(&self, catalog_item_ids: &[S]) -> Result<Value, LoootError> {
        let ids: Vec<&str> = catalog_item_ids.iter().map(AsRef::as_ref).collect();
        let body = json!({ "catalogItemIds": ids });
        self.send_json(
            Method::POST,
            "/v1/public-catalog/compare".into(),
            Query::new(),
            Some(&body),
            Auth::Public,
        )
        .await
    }

    // ---------- catalog, token ----------

    /// `GET /v1/catalog/search`. Needs `catalog.read`. Free.
    pub async fn search(&self, params: &SearchParams) -> Result<SearchResults, LoootError> {
        self.get("/v1/catalog/search".into(), params.to_query(), Auth::Token)
            .await
    }

    /// `GET /v1/discover`. Needs `catalog.read`. Up to 5 candidates.
    pub async fn discover(&self, params: &DiscoverParams) -> Result<DiscoverResponse, LoootError> {
        self.get("/v1/discover".into(), params.to_query(), Auth::Token).await
    }

    /// `GET /v1/catalog/endpoints`. Needs `catalog.read`. Cursor paged listing.
    pub async fn catalog_endpoints(&self, params: &CatalogEndpointsParams) -> Result<CatalogEndpointsPage, LoootError> {
        self.get("/v1/catalog/endpoints".into(), params.to_query(), Auth::Token)
            .await
    }

    /// `GET /v1/operations/{endpointId}`. Inputs, price and the most a run can cost.
    /// Takes an endpoint id, not `job:<id>`.
    pub async fn inspect(&self, endpoint_id: &str) -> Result<Operation, LoootError> {
        let path = format!("/v1/operations/{}", segment(endpoint_id));
        self.get(path, Query::new(), Auth::Token).await
    }

    // ---------- runs ----------

    /// `POST /v1/runs`. Needs `runs.execute`. Paid.
    ///
    /// A run the gateway refused or that failed comes back as `Ok(run)` with
    /// `status: failed` and `error` set. Only a non-2xx answer is an `Err`.
    pub async fn run(&self, request: RunRequest) -> Result<Run, LoootError> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            endpoint_id: &'a str,
            input: &'a Value,
            idempotency_key: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            fallback: Option<&'a Fallback>,
            #[serde(skip_serializing_if = "Option::is_none")]
            output: Option<&'a Value>,
        }
        let body = Body {
            endpoint_id: &request.endpoint_id,
            input: &request.input,
            idempotency_key: request.idempotency_key.clone().unwrap_or_else(new_idempotency_key),
            fallback: request.fallback.as_ref(),
            output: request.output.as_ref(),
        };
        let body = serde_json::to_value(&body).map_err(|e| {
            LoootError::local(
                0,
                "validation_error",
                format!("could not encode the run body: {e}"),
                false,
            )
        })?;
        let mut query = Query::new();
        push(&mut query, "wait", &request.wait);
        self.send_json(Method::POST, "/v1/runs".into(), query, Some(&body), Auth::Token)
            .await
    }

    /// `POST /v1/runs` with `endpointId: "job:<job>"`. `prefer` goes into `fallback.prefer`.
    pub async fn run_job(&self, request: JobRunRequest) -> Result<Run, LoootError> {
        self.run(request.into_run_request()).await
    }

    /// `GET /v1/runs/{runId}`. Needs `runs.read`.
    pub async fn get_run(&self, run_id: &str) -> Result<Run, LoootError> {
        self.get_run_with(run_id, &GetRunParams::default()).await
    }

    /// `GET /v1/runs/{runId}` with `fields` / `max_items` trimming.
    pub async fn get_run_with(&self, run_id: &str, params: &GetRunParams) -> Result<Run, LoootError> {
        let path = format!("/v1/runs/{}", segment(run_id));
        self.get(path, params.to_query(), Auth::Token).await
    }

    /// `GET /v1/runs`. Needs `runs.read`. Newest first, cursor paged.
    pub async fn list_runs(&self, params: &ListRunsParams) -> Result<RunList, LoootError> {
        self.get("/v1/runs".into(), params.to_query(), Auth::Token).await
    }

    /// `POST /v1/runs/{runId}/cancel`. A settled run comes back unchanged.
    pub async fn cancel_run(&self, run_id: &str) -> Result<Run, LoootError> {
        let path = format!("/v1/runs/{}/cancel", segment(run_id));
        self.send_json(Method::POST, path, Query::new(), None, Auth::Token)
            .await
    }

    /// `GET /v1/runs/{runId}/attempts`. Every durable attempt with cost and latency.
    pub async fn run_attempts(&self, run_id: &str) -> Result<RunAttempts, LoootError> {
        let path = format!("/v1/runs/{}/attempts", segment(run_id));
        self.get(path, Query::new(), Auth::Token).await
    }

    /// Polls `get_run` until the run reaches a terminal status. Starts at 1 second between
    /// polls and backs off to 5 seconds. Fails with code `wait_timeout` after `timeout`.
    pub async fn wait_for_run(&self, run_id: &str, timeout: Duration) -> Result<Run, LoootError> {
        self.wait_for_run_every(run_id, timeout, Duration::from_secs(1)).await
    }

    /// `wait_for_run` with a custom first interval.
    pub async fn wait_for_run_every(
        &self,
        run_id: &str,
        timeout: Duration,
        first_interval: Duration,
    ) -> Result<Run, LoootError> {
        let deadline = Instant::now() + timeout;
        let mut interval = first_interval;
        loop {
            let run = self.get_run(run_id).await?;
            if run.is_terminal() {
                return Ok(run);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(LoootError::local(
                    0,
                    "wait_timeout",
                    format!(
                        "run {run_id} was still {} after {timeout:?}",
                        run.status.map(|s| s.to_string()).unwrap_or_default()
                    ),
                    true,
                ));
            }
            tokio::time::sleep(interval.min(deadline - now)).await;
            interval = (interval * 3 / 2).min(Duration::from_secs(5));
        }
    }

    /// Downloads a run's file from `result.media.downloadPath`.
    pub async fn download_media(&self, download_path: &str) -> Result<Vec<u8>, LoootError> {
        // An absolute URL is accepted only on this client's base URL, so the token never goes
        // to another host.
        let download_path = match download_path.strip_prefix(self.base_url.as_str()) {
            Some(rest) => rest,
            None if download_path.contains("://") => {
                return Err(LoootError::local(
                    400,
                    "validation_error",
                    format!("download path {download_path} is not on {}", self.base_url),
                    false,
                ))
            }
            None => download_path,
        };
        let path = if download_path.starts_with('/') {
            download_path.to_string()
        } else {
            format!("/{download_path}")
        };
        let (path, query) = match path.split_once('?') {
            Some((p, q)) => (p.to_string(), Some(q.to_string())),
            None => (path, None),
        };
        let response = self
            .execute(
                Method::GET,
                &path,
                query.as_deref(),
                &Query::new(),
                None,
                Auth::Token,
                "*/*",
            )
            .await?;
        response
            .bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| transport_error("GET", &path, &e))
    }

    // ---------- money and account ----------

    /// `GET /v1/balance`. Needs `usage.read`. Never opens a payment session.
    pub async fn balance(&self) -> Result<Balance, LoootError> {
        self.get("/v1/balance".into(), Query::new(), Auth::Token).await
    }

    /// `GET /v1/top-ups`. Needs `usage.read`.
    pub async fn list_top_ups(&self) -> Result<TopUps, LoootError> {
        self.get("/v1/top-ups".into(), Query::new(), Auth::Token).await
    }

    /// `GET /v1/ledger`. Needs `usage.read`.
    pub async fn ledger(&self, params: &LedgerParams) -> Result<Ledger, LoootError> {
        self.get("/v1/ledger".into(), params.to_query(), Auth::Token).await
    }

    /// `GET /v1/whoami`. Needs `organizations.read`.
    pub async fn whoami(&self) -> Result<Whoami, LoootError> {
        self.get("/v1/whoami".into(), Query::new(), Auth::Token).await
    }

    /// `POST /v1/capability-requests`. Ask for a provider or job the catalog lacks.
    pub async fn capability_request(&self, request: &CapabilityRequest) -> Result<Value, LoootError> {
        let mut request = request.clone();
        if request.idempotency_key.is_none() {
            request.idempotency_key = Some(new_idempotency_key());
        }
        let body = serde_json::to_value(&request).map_err(|e| {
            LoootError::local(
                0,
                "validation_error",
                format!("could not encode the request: {e}"),
                false,
            )
        })?;
        self.send_json(
            Method::POST,
            "/v1/capability-requests".into(),
            Query::new(),
            Some(&body),
            Auth::Token,
        )
        .await
    }

    // ---------- transport ----------

    async fn get<T: DeserializeOwned>(&self, path: String, query: Query, auth: Auth) -> Result<T, LoootError> {
        self.send_json(Method::GET, path, query, None, auth).await
    }

    async fn send_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: String,
        query: Query,
        body: Option<&Value>,
        auth: Auth,
    ) -> Result<T, LoootError> {
        let method_name = method.as_str().to_string();
        let response = self
            .execute(method, &path, None, &query, body, auth, "application/json")
            .await?;
        let status = response.status().as_u16();
        let text = response
            .text()
            .await
            .map_err(|e| transport_error(&method_name, &path, &e))?;
        serde_json::from_str(&text).map_err(|e| {
            let mut err = LoootError::local(
                status,
                "invalid_response",
                format!("{method_name} {path} returned a body this SDK could not read: {e}"),
                false,
            );
            err.body = Some(serde_json::from_str(&text).unwrap_or(Value::String(text)));
            err
        })
    }

    /// Sends one request with retries and returns the 2xx response, or the error.
    #[allow(clippy::too_many_arguments)]
    async fn execute(
        &self,
        method: Method,
        path: &str,
        raw_query: Option<&str>,
        query: &Query,
        body: Option<&Value>,
        auth: Auth,
        accept: &'static str,
    ) -> Result<reqwest::Response, LoootError> {
        let token = match auth {
            Auth::Public => None,
            Auth::Token => match &self.token {
                Some(token) => Some(token.as_str()),
                None => {
                    return Err(LoootError::local(
                        401,
                        "missing_token",
                        format!(
                            "{} {path} needs a token: set LOOOT_TOKEN or pass token",
                            method.as_str()
                        ),
                        false,
                    ))
                }
            },
        };
        let headers = self.headers(token, body.is_some(), accept)?;
        let mut url = format!("{}{}", self.base_url, path);
        if let Some(raw) = raw_query {
            url.push('?');
            url.push_str(raw);
        }
        let mut attempt = 0;
        loop {
            let mut request = self
                .http
                .request(method.clone(), &url)
                .headers(headers.clone())
                .timeout(self.timeout);
            if !query.is_empty() {
                request = request.query(query);
            }
            if let Some(body) = body {
                request = request.body(body.to_string());
            }
            let response = request
                .send()
                .await
                .map_err(|e| transport_error(method.as_str(), path, &e))?;
            let status = response.status();
            if status.is_success() {
                return Ok(response);
            }
            let header_request_id = header_str(&response, "x-request-id");
            let header_retry_after = header_str(&response, "retry-after").and_then(|v| v.trim().parse::<f64>().ok());
            let text = response.text().await.unwrap_or_default();
            let err = LoootError::from_response(
                method.as_str(),
                path,
                status.as_u16(),
                header_request_id,
                header_retry_after,
                &text,
            );
            if attempt < self.max_retries && should_retry(&err) {
                tokio::time::sleep(retry_wait(&err, attempt)).await;
                attempt += 1;
                continue;
            }
            return Err(err);
        }
    }

    fn headers(&self, token: Option<&str>, has_body: bool, accept: &'static str) -> Result<HeaderMap, LoootError> {
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static(accept));
        if has_body {
            headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        }
        if let Ok(value) = HeaderValue::from_str(&user_agent()) {
            headers.insert(USER_AGENT, value);
        }
        if let Some(agent) = &self.agent {
            if let Ok(value) = HeaderValue::from_str(agent) {
                headers.insert("x-looot-agent", value);
            }
        }
        if let Some(token) = token {
            let mut value = HeaderValue::from_str(&format!("Bearer {token}")).map_err(|_| {
                LoootError::local(
                    401,
                    "unauthorized",
                    "the token has characters a header cannot carry".into(),
                    false,
                )
            })?;
            value.set_sensitive(true);
            headers.insert(AUTHORIZATION, value);
        }
        Ok(headers)
    }
}

/// Retries only 429 and retryable 503 answers.
fn should_retry(err: &LoootError) -> bool {
    (err.status == 429 || err.status == 503) && err.retryable
}

/// `retry-after` when the gateway sends it (capped at 30 s), else 0.5 s, 1 s, 2 s and so on.
fn retry_wait(err: &LoootError, attempt: u32) -> Duration {
    let wait = match err.retry_after_seconds {
        Some(seconds) if seconds.is_finite() && seconds >= 0.0 => Duration::from_secs_f64(seconds.min(30.0)),
        _ => Duration::from_millis(500u64.saturating_mul(1u64 << attempt.min(6))),
    };
    wait.min(MAX_RETRY_WAIT)
}

fn header_str(response: &reqwest::Response, name: &str) -> Option<String> {
    response
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
}

fn transport_error(method: &str, path: &str, err: &reqwest::Error) -> LoootError {
    let (code, what) = if err.is_timeout() {
        ("timeout", "timed out")
    } else {
        ("network_error", "could not reach the gateway")
    };
    let mut source = String::new();
    let mut cause: Option<&dyn std::error::Error> = std::error::Error::source(err);
    while let Some(c) = cause {
        source = c.to_string();
        cause = c.source();
    }
    let detail = if source.is_empty() {
        String::new()
    } else {
        format!(": {source}")
    };
    LoootError::local(0, code, format!("{method} {path} {what}{detail}"), true)
}
