//! A blocking client, behind the `blocking` feature.
//!
//! It wraps the async [`crate::Looot`] and runs each call on its own single-threaded Tokio
//! runtime. Do not call it from inside an async runtime; use the async client there.

use std::time::Duration;

use serde_json::Value;

use crate::params::*;
use crate::types::*;
use crate::LoootError;

/// The blocking twin of [`crate::Looot`]. Same methods, same arguments, no `.await`.
#[derive(Debug)]
pub struct Looot {
    inner: crate::Looot,
    runtime: tokio::runtime::Runtime,
}

macro_rules! blocking_methods {
    ($($(#[$doc:meta])* fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)+) => {
        $(
            $(#[$doc])*
            pub fn $name(&self, $($arg: $ty),*) -> Result<$ret, LoootError> {
                self.runtime.block_on(self.inner.$name($($arg),*))
            }
        )+
    };
}

impl Looot {
    /// A client with the defaults (token from `LOOOT_TOKEN`, then `LOOOT_API_KEY`).
    pub fn new() -> Result<Self, LoootError> {
        Self::from_async(crate::Looot::new()?)
    }

    /// A client with this token.
    pub fn with_token(token: impl Into<String>) -> Result<Self, LoootError> {
        Self::from_async(crate::Looot::with_token(token)?)
    }

    /// Wraps a configured async client: `Looot::from_async(looot::Looot::builder().build()?)`.
    pub fn from_async(inner: crate::Looot) -> Result<Self, LoootError> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| LoootError::local(0, "network_error", format!("could not start the runtime: {e}"), false))?;
        Ok(Looot { inner, runtime })
    }

    /// The async client inside.
    pub fn inner(&self) -> &crate::Looot {
        &self.inner
    }

    /// `POST /v1/public-catalog/compare`. Free, no token.
    pub fn compare_public_catalog<S: AsRef<str>>(&self, catalog_item_ids: &[S]) -> Result<Value, LoootError> {
        self.runtime
            .block_on(self.inner.compare_public_catalog(catalog_item_ids))
    }

    blocking_methods! {
        /// `GET /v1/catalog/overview`.
        fn catalog_overview(params: &CatalogOverviewParams) -> CatalogOverview;
        /// `GET /v1/public-catalog`.
        fn public_catalog(params: &PublicCatalogParams) -> PublicCatalogPage;
        /// `GET /v1/public-catalog/{catalogItemId}`.
        fn public_catalog_item(catalog_item_id: &str) -> PublicCatalogItem;
        /// `GET /v1/catalog/search`.
        fn search(params: &SearchParams) -> SearchResults;
        /// `GET /v1/discover`.
        fn discover(params: &DiscoverParams) -> DiscoverResponse;
        /// `GET /v1/catalog/endpoints`.
        fn catalog_endpoints(params: &CatalogEndpointsParams) -> CatalogEndpointsPage;
        /// `GET /v1/operations/{endpointId}`.
        fn inspect(endpoint_id: &str) -> Operation;
        /// `POST /v1/runs`. Paid.
        fn run(request: RunRequest) -> Run;
        /// `POST /v1/runs` with `endpointId: "job:<job>"`. Paid.
        fn run_job(request: JobRunRequest) -> Run;
        /// `GET /v1/runs/{runId}`.
        fn get_run(run_id: &str) -> Run;
        /// `GET /v1/runs/{runId}` with trimming.
        fn get_run_with(run_id: &str, params: &GetRunParams) -> Run;
        /// `GET /v1/runs`.
        fn list_runs(params: &ListRunsParams) -> RunList;
        /// `POST /v1/runs/{runId}/cancel`.
        fn cancel_run(run_id: &str) -> Run;
        /// `GET /v1/runs/{runId}/attempts`.
        fn run_attempts(run_id: &str) -> RunAttempts;
        /// Polls `get_run` until a terminal status.
        fn wait_for_run(run_id: &str, timeout: Duration) -> Run;
        /// Downloads a run's file.
        fn download_media(download_path: &str) -> Vec<u8>;
        /// `GET /v1/balance`.
        fn balance() -> Balance;
        /// `GET /v1/top-ups`.
        fn list_top_ups() -> TopUps;
        /// `GET /v1/ledger`.
        fn ledger(params: &LedgerParams) -> Ledger;
        /// `GET /v1/whoami`.
        fn whoami() -> Whoami;
        /// `POST /v1/capability-requests`.
        fn capability_request(request: &CapabilityRequest) -> Value;
    }
}
