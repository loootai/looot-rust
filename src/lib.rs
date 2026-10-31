//! Official Rust SDK for the [looot](https://looot.ai) API.
//!
//! One token reaches every provider in the looot catalog. Search the catalog, inspect an
//! endpoint, then run it, or run a job (`job:people.email.find`) and let looot pick the
//! provider. Reference: <https://docs.looot.ai/reference>.
//!
//! ```no_run
//! use looot::{JobRunRequest, Looot};
//! use serde_json::json;
//!
//! # async fn demo() -> Result<(), looot::LoootError> {
//! let looot = Looot::new()?; // reads LOOOT_TOKEN
//! let balance = looot.balance().await?;
//! println!("available: ${:?}", balance.available);
//!
//! let run = looot
//!     .run_job(
//!         JobRunRequest::new("people.email.find", json!({ "first_name": "Jane", "last_name": "Doe", "domain": "example.com" }))
//!             .fallback(true)
//!             .wait(20),
//!     )
//!     .await?;
//! println!("{:?} {:?} {:?}", run.status, run.outcome, run.result);
//! # Ok(())
//! # }
//! ```
//!
//! A run that failed is `Ok(run)` with `status: failed` and `run.error` set. Only a non-2xx
//! answer, a missing token or a network error is an `Err(LoootError)`.

#![forbid(unsafe_code)]
// LoootError carries the decoded body and typed fields on purpose; callers read them directly.
#![allow(clippy::result_large_err)]

mod client;
mod error;
mod params;
mod types;

#[cfg(feature = "blocking")]
pub mod blocking;

pub use client::{new_idempotency_key, user_agent, Looot, LoootBuilder, DEFAULT_MAX_RETRIES, DEFAULT_TIMEOUT};
pub use error::LoootError;
pub use params::{
    CapabilityRequest, CatalogEndpointsParams, CatalogOverviewParams, DiscoverParams, Fallback, FallbackOptions,
    GetRunParams, JobRunRequest, LedgerParams, ListRunsParams, OverviewDepth, PublicCatalogParams, RunRequest,
    SearchParams, Wait,
};
pub use types::*;

/// The default API base URL.
pub const DEFAULT_BASE_URL: &str = "https://api.looot.ai";

/// This SDK's version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
