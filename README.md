# looot for Rust

[![License](https://img.shields.io/github/license/loootai/looot-rust)](LICENSE) [![Docs](https://img.shields.io/badge/docs-docs.looot.ai-12A06A)](https://docs.looot.ai)

The official Rust client for the [looot](https://looot.ai) API. One token reaches the
looot catalog: find and verify emails, enrich companies, pull SERP results, scrape pages and
more. Some providers need your own account or are coming soon: read `access` on a search row.
You pay per run from one prepaid balance.

Async on `reqwest` with rustls. A blocking client sits behind the `blocking` feature.

> Status: not on crates.io yet. Install from GitHub until the first release.

## Install

```toml
[dependencies]
looot = { git = "https://github.com/loootai/looot-rust" }   # until the crates.io release
# looot = "0.1"                                             # after it
# looot = { version = "0.1", features = ["blocking"] }      # sync client
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
serde_json = "1"
```

Get a token at [looot.ai](https://looot.ai) and export it as `LOOOT_TOKEN`.

## Quickstart

Check the balance, then find a work email with the `people.email.find` job. With
`fallback(true)` looot picks a provider that can answer now and tries the next one on a miss.

```rust
use looot::{JobRunRequest, Looot};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let looot = Looot::new()?; // reads LOOOT_TOKEN
    println!("balance: {:?} USD", looot.balance().await?.available);
    let input = json!({ "first_name": "Jane", "last_name": "Doe", "domain": "example.com" });
    let run = looot.run_job(JobRunRequest::new("people.email.find", input).fallback(true).wait(20)).await?;
    println!("{:?} {:?} {}", run.status, run.outcome, run.result.unwrap_or_default());
    Ok(())
}
```

The full version with the top-up link is in [`examples/quickstart.rs`](examples/quickstart.rs).
A run costs money. Run it only with your own token.

## Read the run, not the HTTP code

A run the gateway refused or that failed comes back as `Ok(run)` with `status: failed` and
`run.error` set. It is not an `Err`. Read three fields:

- `run.status`: `queued`, `running`, `pending_provider`, `completed`, `failed`, `blocked`, `stopped`, `reconciliation_pending`.
- `run.outcome`: `hit`, `weak`, `miss`, `error` and others. A `completed` run can be a `miss`.
- `run.error`: `code`, `retryable`, `retry_hint`, `whose_error`. Show `retry_hint` to the user as is.

Unknown status and outcome values decode as `Other(String)`, so a new value never breaks your
build. Every response struct keeps fields this version does not know in `extra`.

## Methods

| Method | HTTP | Token |
| --- | --- | --- |
| `catalog_overview(&CatalogOverviewParams)` | `GET /v1/catalog/overview` | no |
| `public_catalog(&PublicCatalogParams)` | `GET /v1/public-catalog` | no |
| `public_catalog_item(id)` | `GET /v1/public-catalog/{id}` | no |
| `compare_public_catalog(&[ids])` | `POST /v1/public-catalog/compare` | no |
| `search(&SearchParams)` | `GET /v1/catalog/search` | `catalog.read` |
| `discover(&DiscoverParams)` | `GET /v1/discover` | `catalog.read` |
| `catalog_endpoints(&CatalogEndpointsParams)` | `GET /v1/catalog/endpoints` | `catalog.read` |
| `inspect(endpoint_id)` | `GET /v1/operations/{id}` | yes |
| `run(RunRequest)` | `POST /v1/runs` (paid) | `runs.execute` |
| `run_job(JobRunRequest)` | `POST /v1/runs` with `job:<id>` (paid) | `runs.execute` |
| `get_run(id)`, `get_run_with(id, &GetRunParams)` | `GET /v1/runs/{id}` | `runs.read` |
| `list_runs(&ListRunsParams)` | `GET /v1/runs` | `runs.read` |
| `cancel_run(id)` | `POST /v1/runs/{id}/cancel` | `runs.execute` |
| `run_attempts(id)` | `GET /v1/runs/{id}/attempts` | `runs.read` |
| `wait_for_run(id, timeout)` | polls `GET /v1/runs/{id}` | `runs.read` |
| `download_media(path)` | `GET <result.media.downloadPath>` | yes |
| `balance()` | `GET /v1/balance` | `usage.read` |
| `list_top_ups()` | `GET /v1/top-ups` | `usage.read` |
| `ledger(&LedgerParams)` | `GET /v1/ledger` | `usage.read` |
| `whoami()` | `GET /v1/whoami` | `organizations.read` |
| `capability_request(&CapabilityRequest)` | `POST /v1/capability-requests` | yes |

Only `run` and `run_job` cost money. Every other call is free.

## Configuration

```rust
use std::time::Duration;

let looot = looot::Looot::builder()
    .token("cs_ms_...")                  // else LOOOT_TOKEN, then LOOOT_API_KEY
    .base_url("https://api.looot.ai")    // the default
    .timeout(Duration::from_secs(75))    // the default, enough for wait=60
    .max_retries(2)                      // the default, 0 turns retries off
    .agent("my-app")                     // optional X-Looot-Agent, analytics only
    .build()?;
```

- The token comes from `.token(..)`, else `LOOOT_TOKEN`, else `LOOOT_API_KEY`. `.token("")` means no token.
- The free catalog routes never send the token. Any other call without a token fails with
  `missing_token` before anything is sent.
- Every request sends `User-Agent: looot-rust/<version> rustc/<version>`.
- `Debug` output never shows the token.

## Idempotency and retries

Every `run` and `run_job` sends an `idempotencyKey`. When you set none, the SDK makes
`sdk-<uuid v4>`. Build your own from your record (`lead-4821-email`) so a crashed worker
replays the first run instead of paying twice.

The client retries a 429 and a retryable 503 up to 2 times with the same key. It waits for
`retry-after` (at most 30 s), else 0.5 s, then 1 s. It never retries any other 4xx. After a
failed run or a 402 `insufficient_balance`, run again with a new key.

## Errors

Every non-2xx answer, a missing token, a network error and a timeout is a `LoootError`:

| Field | Meaning |
| --- | --- |
| `status` | HTTP status, `0` for a network error or a timeout |
| `code` | `error.code` from the body, else `http_<status>` |
| `message` | `error.message`, else `<METHOD> <path> failed with HTTP <status>` |
| `request_id` | `error.requestId`, else the `x-request-id` header |
| `retryable` | `error.retryable`, else from the status and code |
| `retry_hint` | `error.retryHint` when the gateway sends one |
| `retry_after_seconds` | body `retryAfterSeconds`, else `retry-after` |
| `top_up` | on a 402: `checkout_url` and `dashboard_url`. `err.top_up_url()` picks one |
| `body` | the decoded body |

A paid run whose answer this version cannot read is an `Err` with code `invalid_response`. The run
may already be charged: read `runId` from `err.body` and call `get_run`, or send the same
idempotency key again. A new key pays twice.

## Paying for runs

1. Call `balance()` and compare `available` with the price from `inspect` or a search row.
2. If it is too low, show `balance.top_up_link.url()`. It is the checkout link when one is open,
   else the dashboard link.
3. On a 402 `insufficient_balance`, show `err.top_up_url()`.
4. After payment, run again with a new idempotency key.

## Development

```bash
cargo test --all-features
cargo clippy --all-features --all-targets -- -D warnings
```

Tests run against a local mock server ([wiremock](https://crates.io/crates/wiremock)). No test
calls the real API.

## Links

- Docs: https://docs.looot.ai
- API reference: https://docs.looot.ai/reference
- Run errors: https://docs.looot.ai/errors/run-errors
- Other SDKs: [looot-js](https://github.com/loootai/looot-js), [looot-python](https://github.com/loootai/looot-python)

## License

MIT
