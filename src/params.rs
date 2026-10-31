//! Request models. Every field is optional unless a constructor asks for it. Unset fields are
//! never sent. Field names are snake_case here and camelCase on the wire.

use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::types::{Prefer, RunStatus};

/// Query pairs with unset values already dropped.
pub(crate) type Query = Vec<(&'static str, String)>;

pub(crate) fn push<T: ToString>(query: &mut Query, key: &'static str, value: &Option<T>) {
    if let Some(value) = value {
        query.push((key, value.to_string()));
    }
}

/// Builds a request struct field by field: `SearchParams::new("verify an email").limit(5)`.
macro_rules! setters {
    ($name:ident { $($field:ident: $ty:ty),+ $(,)? }) => {
        impl $name {
            $(
                #[doc = concat!("Sets `", stringify!($field), "`.")]
                pub fn $field(mut self, value: impl Into<$ty>) -> Self {
                    self.$field = Some(value.into());
                    self
                }
            )+
        }
    };
}

/// `depth` for `catalog_overview`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverviewDepth {
    Summary,
    Platforms,
    Jobs,
    Full,
}

impl std::fmt::Display for OverviewDepth {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            OverviewDepth::Summary => "summary",
            OverviewDepth::Platforms => "platforms",
            OverviewDepth::Jobs => "jobs",
            OverviewDepth::Full => "full",
        })
    }
}

impl std::fmt::Display for Prefer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Query for `GET /v1/catalog/overview`.
#[derive(Clone, Debug, Default)]
pub struct CatalogOverviewParams {
    pub depth: Option<OverviewDepth>,
    pub category: Option<String>,
    pub platform: Option<String>,
    /// Matching jobs, at most 25.
    pub topic: Option<String>,
}
setters!(CatalogOverviewParams {
    depth: OverviewDepth,
    category: String,
    platform: String,
    topic: String
});

impl CatalogOverviewParams {
    /// Empty query: the summary depth.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "depth", &self.depth);
        push(&mut q, "category", &self.category);
        push(&mut q, "platform", &self.platform);
        push(&mut q, "topic", &self.topic);
        q
    }
}

/// Query for `GET /v1/public-catalog`.
#[derive(Clone, Debug, Default)]
pub struct PublicCatalogParams {
    pub q: Option<String>,
    pub text: Option<String>,
    /// Job id with dots turned into underscores: `people_email_verify`.
    pub capability: Option<String>,
    pub category: Option<String>,
    pub provider: Option<String>,
    pub operation_id: Option<String>,
    /// 1 to 100, default 25.
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}
setters!(PublicCatalogParams {
    q: String,
    text: String,
    capability: String,
    category: String,
    provider: String,
    operation_id: String,
    limit: u32,
    cursor: String
});

impl PublicCatalogParams {
    /// Empty query.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "q", &self.q);
        push(&mut q, "text", &self.text);
        push(&mut q, "capability", &self.capability);
        push(&mut q, "category", &self.category);
        push(&mut q, "provider", &self.provider);
        push(&mut q, "operationId", &self.operation_id);
        push(&mut q, "limit", &self.limit);
        push(&mut q, "cursor", &self.cursor);
        q
    }
}

/// Query for `GET /v1/catalog/search`.
#[derive(Clone, Debug, Default)]
pub struct SearchParams {
    pub q: Option<String>,
    /// 1 to 200.
    pub limit: Option<u32>,
    pub offset: Option<u32>,
    pub category: Option<String>,
    pub platform: Option<String>,
    pub provider: Option<String>,
    /// Job id with dots: `people.email.find`.
    pub capability: Option<String>,
    pub keyless: Option<bool>,
    pub verified: Option<bool>,
    pub mock: Option<bool>,
    pub max_price_micros: Option<u64>,
    pub prefer: Option<Prefer>,
}
setters!(SearchParams {
    q: String,
    limit: u32,
    offset: u32,
    category: String,
    platform: String,
    provider: String,
    capability: String,
    keyless: bool,
    verified: bool,
    mock: bool,
    max_price_micros: u64,
    prefer: Prefer
});

impl SearchParams {
    /// A search for a task in plain words.
    pub fn new(q: impl Into<String>) -> Self {
        SearchParams {
            q: Some(q.into()),
            ..Self::default()
        }
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "q", &self.q);
        push(&mut q, "limit", &self.limit);
        push(&mut q, "offset", &self.offset);
        push(&mut q, "category", &self.category);
        push(&mut q, "platform", &self.platform);
        push(&mut q, "provider", &self.provider);
        push(&mut q, "capability", &self.capability);
        push(&mut q, "keyless", &self.keyless);
        push(&mut q, "verified", &self.verified);
        push(&mut q, "mock", &self.mock);
        push(&mut q, "maxPriceMicros", &self.max_price_micros);
        push(&mut q, "prefer", &self.prefer);
        q
    }
}

/// Query for `GET /v1/discover`.
#[derive(Clone, Debug, Default)]
pub struct DiscoverParams {
    pub query: Option<String>,
    pub mode: Option<String>,
    pub ranking: Option<String>,
    pub prefer: Option<Prefer>,
    pub capability: Option<String>,
    pub category: Option<String>,
    pub provider: Option<String>,
    pub endpoint_id: Option<String>,
    pub max_price: Option<f64>,
    pub minimum_score: Option<f64>,
    pub result_limit: Option<u32>,
    pub include_unavailable: Option<bool>,
}
setters!(DiscoverParams {
    query: String,
    mode: String,
    ranking: String,
    prefer: Prefer,
    capability: String,
    category: String,
    provider: String,
    endpoint_id: String,
    max_price: f64,
    minimum_score: f64,
    result_limit: u32,
    include_unavailable: bool
});

impl DiscoverParams {
    /// Discover endpoints for a task in plain words.
    pub fn new(query: impl Into<String>) -> Self {
        DiscoverParams {
            query: Some(query.into()),
            ..Self::default()
        }
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "query", &self.query);
        push(&mut q, "mode", &self.mode);
        push(&mut q, "ranking", &self.ranking);
        push(&mut q, "prefer", &self.prefer);
        push(&mut q, "capability", &self.capability);
        push(&mut q, "category", &self.category);
        push(&mut q, "provider", &self.provider);
        push(&mut q, "endpointId", &self.endpoint_id);
        push(&mut q, "maxPrice", &self.max_price);
        push(&mut q, "minimumScore", &self.minimum_score);
        push(&mut q, "resultLimit", &self.result_limit);
        push(&mut q, "includeUnavailable", &self.include_unavailable);
        q
    }
}

/// Query for `GET /v1/catalog/endpoints`.
#[derive(Clone, Debug, Default)]
pub struct CatalogEndpointsParams {
    /// 1 to 5000.
    pub limit: Option<u32>,
    pub cursor: Option<String>,
    pub category: Option<String>,
    pub platform: Option<String>,
    pub provider: Option<String>,
    pub capability: Option<String>,
    pub keyless: Option<bool>,
    pub verified: Option<bool>,
    pub max_price_micros: Option<u64>,
    /// Adds category, platform, provider and capability counts.
    pub facets: Option<bool>,
}
setters!(CatalogEndpointsParams {
    limit: u32,
    cursor: String,
    category: String,
    platform: String,
    provider: String,
    capability: String,
    keyless: bool,
    verified: bool,
    max_price_micros: u64,
    facets: bool
});

impl CatalogEndpointsParams {
    /// Empty query: the first page.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "limit", &self.limit);
        push(&mut q, "cursor", &self.cursor);
        push(&mut q, "category", &self.category);
        push(&mut q, "platform", &self.platform);
        push(&mut q, "provider", &self.provider);
        push(&mut q, "capability", &self.capability);
        push(&mut q, "keyless", &self.keyless);
        push(&mut q, "verified", &self.verified);
        push(&mut q, "maxPriceMicros", &self.max_price_micros);
        push(&mut q, "facets", &self.facets);
        q
    }
}

/// Query for `GET /v1/runs/{runId}`.
#[derive(Clone, Debug, Default)]
pub struct GetRunParams {
    /// Dotted paths of `result` to keep.
    pub fields: Option<Vec<String>>,
    /// Caps every list, 1 to 10000.
    pub max_items: Option<u32>,
}

impl GetRunParams {
    /// No trimming.
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps only these dotted paths of `result`.
    pub fn fields<I, S>(mut self, fields: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.fields = Some(fields.into_iter().map(Into::into).collect());
        self
    }

    /// Caps every list in the answer.
    pub fn max_items(mut self, value: u32) -> Self {
        self.max_items = Some(value);
        self
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "fields", &self.fields.as_ref().map(|f| f.join(",")));
        push(&mut q, "max_items", &self.max_items);
        q
    }
}

/// Query for `GET /v1/runs`.
#[derive(Clone, Debug, Default)]
pub struct ListRunsParams {
    pub status: Option<RunStatus>,
    /// Job id with dots.
    pub capability: Option<String>,
    /// 1 to 50, default 20.
    pub limit: Option<u32>,
    pub cursor: Option<String>,
    /// Full run records in place of summaries.
    pub include_result: Option<bool>,
}
setters!(ListRunsParams {
    status: RunStatus,
    capability: String,
    limit: u32,
    cursor: String,
    include_result: bool
});

impl ListRunsParams {
    /// Newest runs first.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "status", &self.status);
        push(&mut q, "capability", &self.capability);
        push(&mut q, "limit", &self.limit);
        push(&mut q, "cursor", &self.cursor);
        push(&mut q, "includeResult", &self.include_result);
        q
    }
}

/// Query for `GET /v1/ledger`.
#[derive(Clone, Debug, Default)]
pub struct LedgerParams {
    pub limit: Option<u32>,
    pub cursor: Option<String>,
}
setters!(LedgerParams {
    limit: u32,
    cursor: String
});

impl LedgerParams {
    /// The first page.
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn to_query(&self) -> Query {
        let mut q = Query::new();
        push(&mut q, "limit", &self.limit);
        push(&mut q, "cursor", &self.cursor);
        q
    }
}

/// How long `run` waits for the answer. Sent as the `wait` query parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// The gateway default, 20 seconds (`wait=true`).
    Default,
    /// 0 to 60 seconds.
    Seconds(u32),
}

impl std::fmt::Display for Wait {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Wait::Default => f.write_str("true"),
            Wait::Seconds(s) => write!(f, "{s}"),
        }
    }
}

impl From<u32> for Wait {
    fn from(seconds: u32) -> Self {
        Wait::Seconds(seconds)
    }
}

/// Fallback options. Every field is optional; the gateway fills the defaults.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FallbackOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Providers tried, 1 to 10. Default 3.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_attempts: Option<u32>,
    /// Cap for the whole route in USD, above 0 and at most 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_cost_usd: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefer: Option<Prefer>,
    /// Up to 50 endpoint or provider ids.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exclude: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_at_first_miss: Option<bool>,
}

impl FallbackOptions {
    /// No options set: the gateway defaults.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `maxAttempts`.
    pub fn max_attempts(mut self, value: u32) -> Self {
        self.max_attempts = Some(value);
        self
    }

    /// Sets `maxCostUsd`.
    pub fn max_cost_usd(mut self, value: f64) -> Self {
        self.max_cost_usd = Some(value);
        self
    }

    /// Sets `prefer`.
    pub fn prefer(mut self, value: Prefer) -> Self {
        self.prefer = Some(value);
        self
    }

    /// Sets `exclude`.
    pub fn exclude<I, S>(mut self, ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.exclude = Some(ids.into_iter().map(Into::into).collect());
        self
    }

    /// Sets `stopAtFirstMiss`.
    pub fn stop_at_first_miss(mut self, value: bool) -> Self {
        self.stop_at_first_miss = Some(value);
        self
    }

    /// Sets `enabled`.
    pub fn enabled(mut self, value: bool) -> Self {
        self.enabled = Some(value);
        self
    }
}

/// `fallback` on a run: `true`, or an options object.
#[derive(Clone, Debug, PartialEq)]
pub enum Fallback {
    /// `fallback: true`, the gateway defaults.
    On,
    /// `fallback: { ... }`.
    Options(FallbackOptions),
}

impl Serialize for Fallback {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Fallback::On => serializer.serialize_bool(true),
            Fallback::Options(options) => options.serialize(serializer),
        }
    }
}

impl From<bool> for Fallback {
    fn from(on: bool) -> Self {
        if on {
            Fallback::On
        } else {
            Fallback::Options(FallbackOptions {
                enabled: Some(false),
                ..FallbackOptions::default()
            })
        }
    }
}

impl From<FallbackOptions> for Fallback {
    fn from(options: FallbackOptions) -> Self {
        Fallback::Options(options)
    }
}

/// A run of one endpoint: `POST /v1/runs`.
#[derive(Clone, Debug)]
pub struct RunRequest {
    /// A catalog endpoint id, or `job:<job id>`.
    pub endpoint_id: String,
    pub input: Value,
    /// Generated as `sdk-<uuid v4>` when unset. Build your own from your record
    /// (`lead-4821-email`) so a crashed worker replays instead of paying twice.
    pub idempotency_key: Option<String>,
    pub fallback: Option<Fallback>,
    pub output: Option<Value>,
    pub wait: Option<Wait>,
}

impl RunRequest {
    /// A run of `endpoint_id` with `input`.
    pub fn new(endpoint_id: impl Into<String>, input: Value) -> Self {
        RunRequest {
            endpoint_id: endpoint_id.into(),
            input,
            idempotency_key: None,
            fallback: None,
            output: None,
            wait: None,
        }
    }

    /// Sets the idempotency key.
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }

    /// Sets `fallback`: `true` or a [`FallbackOptions`].
    pub fn fallback(mut self, fallback: impl Into<Fallback>) -> Self {
        self.fallback = Some(fallback.into());
        self
    }

    /// Sets the output selection pin.
    pub fn output(mut self, output: Value) -> Self {
        self.output = Some(output);
        self
    }

    /// Waits up to this long for the answer: seconds (0 to 60) or [`Wait::Default`].
    pub fn wait(mut self, wait: impl Into<Wait>) -> Self {
        self.wait = Some(wait.into());
        self
    }
}

/// A run of a job: `POST /v1/runs` with `endpointId: "job:<job>"`.
#[derive(Clone, Debug)]
pub struct JobRunRequest {
    /// The job id, without the `job:` prefix: `people.email.find`.
    pub job: String,
    pub input: Value,
    /// Goes into `fallback.prefer` and turns fallback on.
    pub prefer: Option<Prefer>,
    pub fallback: Option<Fallback>,
    pub idempotency_key: Option<String>,
    pub output: Option<Value>,
    pub wait: Option<Wait>,
}

impl JobRunRequest {
    /// A run of `job` with `input`. No fallback unless you set `prefer` or `fallback`.
    pub fn new(job: impl Into<String>, input: Value) -> Self {
        JobRunRequest {
            job: job.into(),
            input,
            prefer: None,
            fallback: None,
            idempotency_key: None,
            output: None,
            wait: None,
        }
    }

    /// Sets `prefer`, sent as `fallback.prefer`.
    pub fn prefer(mut self, prefer: Prefer) -> Self {
        self.prefer = Some(prefer);
        self
    }

    /// Sets `fallback`: `true` or a [`FallbackOptions`].
    pub fn fallback(mut self, fallback: impl Into<Fallback>) -> Self {
        self.fallback = Some(fallback.into());
        self
    }

    /// Sets the idempotency key.
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }

    /// Sets the output selection pin.
    pub fn output(mut self, output: Value) -> Self {
        self.output = Some(output);
        self
    }

    /// Waits up to this long for the answer: seconds (0 to 60) or [`Wait::Default`].
    pub fn wait(mut self, wait: impl Into<Wait>) -> Self {
        self.wait = Some(wait.into());
        self
    }

    /// The equivalent [`RunRequest`], with `prefer` merged into `fallback`.
    pub fn into_run_request(self) -> RunRequest {
        let fallback = match (self.prefer, self.fallback) {
            (Some(prefer), Some(Fallback::Options(mut options))) => {
                options.prefer = Some(prefer);
                Some(Fallback::Options(options))
            }
            (Some(prefer), _) => Some(Fallback::Options(FallbackOptions::new().prefer(prefer))),
            (None, fallback) => fallback,
        };
        RunRequest {
            endpoint_id: format!("job:{}", self.job),
            input: self.input,
            idempotency_key: self.idempotency_key,
            fallback,
            output: self.output,
            wait: self.wait,
        }
    }
}

/// `POST /v1/capability-requests`: ask for a provider or job the catalog does not cover yet.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityRequest {
    /// At most 200 characters.
    pub title: String,
    /// At most 2000 characters.
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desired_inputs: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desired_outputs: Option<Vec<String>>,
    /// Generated as `sdk-<uuid v4>` when unset. Keep it stable per request so a retry is a no-op.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
}

impl CapabilityRequest {
    /// A request with a title and a description.
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        CapabilityRequest {
            title: title.into(),
            description: description.into(),
            ..Self::default()
        }
    }
}
