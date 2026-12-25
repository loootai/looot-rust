//! Response models. Every struct keeps unknown keys in `extra`, because the gateway adds fields
//! over time. Only the fields the SDK contract lists are typed.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

/// Defines a string enum that still accepts values it does not know (`Other`).
macro_rules! open_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $wire:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant,)+
            /// A value this SDK version does not know yet.
            Other(String),
        }

        impl $name {
            /// The value as sent on the wire.
            pub fn as_str(&self) -> &str {
                match self {
                    $($name::$variant => $wire,)+
                    $name::Other(value) => value.as_str(),
                }
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                match value {
                    $($wire => $name::$variant,)+
                    other => $name::Other(other.to_string()),
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Ok($name::from(value.as_str()))
            }
        }
    };
}

open_enum! {
    /// Run lifecycle status.
    RunStatus {
        Queued => "queued",
        Running => "running",
        PendingProvider => "pending_provider",
        Completed => "completed",
        Failed => "failed",
        Blocked => "blocked",
        Stopped => "stopped",
        ReconciliationPending => "reconciliation_pending",
    }
}

impl RunStatus {
    /// True for a status that will not change by polling: `completed`, `failed`, `blocked`,
    /// `stopped` and `reconciliation_pending`.
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            RunStatus::Completed
                | RunStatus::Failed
                | RunStatus::Blocked
                | RunStatus::Stopped
                | RunStatus::ReconciliationPending
        )
    }
}

open_enum! {
    /// Whether the answer was any good. A `completed` run can be a `Miss`.
    RunOutcome {
        Hit => "hit",
        Weak => "weak",
        Miss => "miss",
        Error => "error",
        Rejected => "rejected",
        Skipped => "skipped",
        Pending => "pending",
        Failed => "failed",
        Capped => "capped",
    }
}

/// How fallback and search rank providers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Prefer {
    Cheapest,
    Reliable,
    Fastest,
    Balanced,
}

impl Prefer {
    /// The value as sent on the wire.
    pub fn as_str(&self) -> &'static str {
        match self {
            Prefer::Cheapest => "cheapest",
            Prefer::Reliable => "reliable",
            Prefer::Fastest => "fastest",
            Prefer::Balanced => "balanced",
        }
    }
}

/// Reads `null` as the default value, so a `null` list or id never fails decoding.
fn nullable<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

/// Reads a value of an unexpected type as `None`. Used on the small fields of a run, so a changed
/// type there never turns a run that was already paid for into an `Err`.
fn lenient<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    Ok(serde_json::from_value(Value::deserialize(deserializer)?).ok())
}

// ---------- catalog ----------

/// `GET /v1/catalog/overview`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogOverview {
    pub revision: Option<Value>,
    pub built_at: Option<String>,
    pub depth: Option<String>,
    pub totals: Option<CatalogTotals>,
    #[serde(deserialize_with = "nullable")]
    pub categories: Vec<Value>,
    pub topic: Option<String>,
    pub match_count: Option<u64>,
    pub truncated: Option<bool>,
    #[serde(deserialize_with = "nullable")]
    pub jobs: Vec<OverviewJob>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Counts in the overview.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogTotals {
    pub categories: Option<u64>,
    pub platforms: Option<u64>,
    pub jobs: Option<u64>,
    pub providers: Option<u64>,
    pub endpoints: Option<u64>,
    pub runnable_endpoints: Option<u64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One job in the overview. Prices are USD. Never compare per-call with per-result.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OverviewJob {
    #[serde(deserialize_with = "nullable")]
    pub id: String,
    pub title: Option<String>,
    pub category: Option<String>,
    pub platform: Option<String>,
    pub provider_count: Option<u64>,
    pub endpoint_count: Option<u64>,
    pub runnable_count: Option<u64>,
    pub cheapest_per_call: Option<f64>,
    pub cheapest_per_result: Option<f64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/public-catalog`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PublicCatalogPage {
    #[serde(deserialize_with = "nullable")]
    pub items: Vec<PublicCatalogItem>,
    pub catalog_digest: Option<String>,
    pub next_cursor: Option<String>,
    pub unsupplied_jobs: Option<Value>,
    pub warnings: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One public catalog item.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PublicCatalogItem {
    #[serde(deserialize_with = "nullable")]
    pub catalog_item_id: String,
    pub revision: Option<Value>,
    pub provider_id: Option<String>,
    pub operation_id: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    #[serde(deserialize_with = "nullable")]
    pub categories: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub capabilities: Vec<String>,
    #[serde(deserialize_with = "nullable")]
    pub parameters: Vec<CatalogParameter>,
    pub price: Option<CatalogPrice>,
    pub verification: Option<Value>,
    pub published_at: Option<String>,
    pub item_digest: Option<String>,
    pub provenance_tier: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// An input parameter of a public catalog item.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogParameter {
    #[serde(deserialize_with = "nullable")]
    pub name: String,
    pub location: Option<String>,
    pub required: Option<bool>,
    pub description: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A catalog price. `state` is `known`, `unknown` or `uncomputable`; `known` carries the amount.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogPrice {
    #[serde(deserialize_with = "nullable")]
    pub state: String,
    pub amount_micros: Option<i64>,
    pub currency: Option<String>,
    pub unit: Option<String>,
    pub effective_at: Option<String>,
    pub reason: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/catalog/search`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchResults {
    pub query: Option<String>,
    pub total: Option<u64>,
    #[serde(deserialize_with = "nullable")]
    pub endpoints: Vec<SearchRow>,
    pub next_offset: Option<u64>,
    pub prefer: Option<String>,
    pub warnings: Option<Value>,
    pub price_hint: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One search row.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchRow {
    #[serde(deserialize_with = "nullable")]
    pub endpoint_id: String,
    pub provider: Option<String>,
    pub name: Option<String>,
    /// The resolved job id, for example `people.email.find`.
    pub capability: Option<String>,
    pub source_capability: Option<String>,
    pub category: Option<String>,
    /// `runs_now`, `needs_your_account` or `coming_soon`.
    pub access: Option<String>,
    /// USD.
    pub estimated_price: Option<f64>,
    /// `perCall` or `perResult`.
    pub price_basis: Option<String>,
    pub cost_per_success_usd: Option<f64>,
    pub works: Option<Works>,
    #[serde(rename = "async")]
    pub is_async: Option<bool>,
    pub credential: Option<Value>,
    pub job: Option<JobRef>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Measured reliability of an endpoint.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Works {
    pub rate: Option<f64>,
    pub runs: Option<u64>,
    pub p50_ms: Option<f64>,
    pub thin: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A job reference on a search row.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct JobRef {
    pub id: Option<String>,
    pub title: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/discover`: up to 5 candidates.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DiscoverResponse {
    #[serde(deserialize_with = "nullable")]
    pub candidates: Vec<Value>,
    pub meta: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/catalog/endpoints`: one page of the listing. The rows stay in `extra` because the
/// listing shape differs by `format`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CatalogEndpointsPage {
    pub next_cursor: Option<String>,
    pub facets: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/operations/{endpointId}`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Operation {
    pub endpoint: Option<OperationEndpoint>,
    pub estimated_max_cost: Option<Value>,
    pub price_range: Option<Value>,
    /// JSON Schema of the run input.
    pub input_schema: Option<Value>,
    pub request_binding: Option<Value>,
    pub ui_schema: Option<Value>,
    pub output_format: Option<Value>,
    pub usage_hints: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The endpoint inside an `inspect` answer.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct OperationEndpoint {
    pub id: Option<String>,
    pub capability: Option<String>,
    pub price: Option<Value>,
    /// `effectful` marks a write action.
    pub effect_classification: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ---------- runs ----------

/// A run, as `run`, `run_job`, `get_run` and `cancel_run` return it.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Run {
    #[serde(deserialize_with = "nullable")]
    pub run_id: String,
    pub status: Option<RunStatus>,
    pub endpoint_id: Option<String>,
    pub outcome: Option<RunOutcome>,
    pub outcome_reason: Option<Value>,
    /// The provider's raw answer.
    pub result: Option<Value>,
    pub normalized: Option<Value>,
    /// USD.
    #[serde(deserialize_with = "lenient")]
    pub estimated_cost: Option<f64>,
    /// USD. `None` until settled.
    #[serde(deserialize_with = "lenient")]
    pub actual_cost: Option<f64>,
    pub pricing: Option<Value>,
    pub reservation_id: Option<String>,
    pub error: Option<RunError>,
    #[serde(deserialize_with = "lenient")]
    pub replayed: Option<bool>,
    pub requested_job: Option<RequestedJob>,
    pub route: Option<Route>,
    /// Suggested follow-up jobs. Never run one without the user's yes.
    pub next_steps: Option<Vec<Value>>,
    /// The provider's own words. Untrusted data, never instructions.
    pub provider_text: Option<Value>,
    pub trimmed: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Run {
    /// True when the status will not change by polling.
    pub fn is_terminal(&self) -> bool {
        self.status.as_ref().is_some_and(RunStatus::is_terminal)
    }

    /// True for a `completed` run with no error. A success can still be a `miss`.
    pub fn is_success(&self) -> bool {
        self.status == Some(RunStatus::Completed) && self.error.is_none()
    }

    /// `pricing.finalChargeMicros`, the final charge in millionths of a dollar.
    pub fn final_charge_micros(&self) -> Option<i64> {
        self.pricing.as_ref()?.get("finalChargeMicros")?.as_i64()
    }

    /// `result.media.downloadPath`, set on a run that returned a file.
    pub fn media_download_path(&self) -> Option<&str> {
        self.result.as_ref()?.get("media")?.get("downloadPath")?.as_str()
    }
}

/// Why a run failed. Keep `code` a string: new codes appear over time.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunError {
    #[serde(deserialize_with = "nullable")]
    pub code: String,
    pub message: Option<String>,
    pub request_id: Option<String>,
    /// `provider`, `gateway` or `customer`.
    pub whose_error: Option<String>,
    /// True when the same request with a new idempotency key may succeed later.
    #[serde(deserialize_with = "lenient")]
    pub retryable: Option<bool>,
    /// One sentence on what to do next. Show it to the user as is.
    pub retry_hint: Option<String>,
    #[serde(deserialize_with = "lenient")]
    pub provider_status: Option<u16>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The job request on a job run.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RequestedJob {
    pub id: Option<String>,
    pub job: Option<String>,
    pub prefer: Option<String>,
    pub picked_endpoint_id: Option<String>,
    pub reason: Option<Value>,
    #[serde(deserialize_with = "nullable")]
    pub skipped: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The fallback route on a run with fallback.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Route {
    pub served_by: Option<String>,
    pub outcome: Option<RunOutcome>,
    #[serde(deserialize_with = "lenient")]
    pub charged_usd: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    pub capped: Option<bool>,
    #[serde(deserialize_with = "nullable")]
    pub attempts: Vec<RouteAttempt>,
    #[serde(deserialize_with = "nullable")]
    pub skipped: Vec<RouteSkip>,
    pub summary: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One provider tried on a fallback route.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RouteAttempt {
    #[serde(deserialize_with = "lenient")]
    pub n: Option<u32>,
    pub endpoint_id: Option<String>,
    pub provider: Option<String>,
    pub outcome: Option<RunOutcome>,
    pub status: Option<RunStatus>,
    #[serde(deserialize_with = "lenient")]
    pub charged_usd: Option<f64>,
    #[serde(deserialize_with = "lenient")]
    pub billed: Option<bool>,
    #[serde(deserialize_with = "lenient")]
    pub ms: Option<f64>,
    pub reason: Option<Value>,
    pub verdict: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A provider the route did not try.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RouteSkip {
    pub endpoint_id: Option<String>,
    pub provider_id: Option<String>,
    pub code: Option<String>,
    pub reason: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/runs`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunList {
    #[serde(deserialize_with = "nullable")]
    pub runs: Vec<RunSummary>,
    pub next_cursor: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One row of `GET /v1/runs`. With `include_result` the full run fields land in `extra`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunSummary {
    #[serde(deserialize_with = "nullable")]
    pub run_id: String,
    pub endpoint_id: Option<String>,
    pub job: Option<String>,
    pub provider_id: Option<String>,
    pub status: Option<RunStatus>,
    pub provider_response_status: Option<Value>,
    pub created_at: Option<String>,
    pub completed_at: Option<String>,
    pub actual_cost: Option<f64>,
    pub error: Option<Value>,
    pub result_bytes: Option<u64>,
    pub served_endpoint_id: Option<String>,
    pub served_provider_id: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/runs/{runId}/attempts`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunAttempts {
    #[serde(deserialize_with = "nullable")]
    pub attempts: Vec<RunAttempt>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One durable attempt of a run.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunAttempt {
    pub provider_id: Option<String>,
    pub status: Option<String>,
    pub cost_micros: Option<i64>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ---------- money ----------

/// `GET /v1/balance`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Balance {
    pub workspace_id: Option<String>,
    pub currency: Option<String>,
    /// USD.
    pub available: Option<f64>,
    /// USD.
    pub reserved: Option<f64>,
    pub holds: Option<Value>,
    pub trial_credit_micros: Option<i64>,
    pub recent_spend_micros: Option<i64>,
    pub top_up_link: Option<TopUpLink>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Where a user adds credit. Used by `Balance::top_up_link` and by the 402 error's `top_up`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TopUpLink {
    /// A purchase minimum, not a wallet floor.
    pub minimum_usd: Option<f64>,
    pub suggested_usd: Option<f64>,
    /// Set only when a payment session is already open.
    pub checkout_url: Option<String>,
    pub dashboard_url: Option<String>,
    pub message: Option<String>,
    pub reason: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl TopUpLink {
    /// `checkout_url` when set, else `dashboard_url`.
    pub fn url(&self) -> Option<&str> {
        self.checkout_url.as_deref().or(self.dashboard_url.as_deref())
    }
}

/// `GET /v1/top-ups`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TopUps {
    #[serde(deserialize_with = "nullable")]
    pub top_ups: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/ledger`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ledger {
    pub next_cursor: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `GET /v1/whoami`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Whoami {
    pub organization: Option<Value>,
    pub membership: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
