# Changelog

## 0.1.0 (unreleased)

First release.

- Async client `Looot` on reqwest with rustls, and a blocking client behind the `blocking` feature.
- The 12 core methods: `catalog_overview`, `public_catalog`, `public_catalog_item`, `search`,
  `inspect`, `run`, `run_job`, `get_run`, `list_runs`, `cancel_run`, `run_attempts`, `balance`.
- Extended methods: `discover`, `catalog_endpoints`, `compare_public_catalog`, `whoami`,
  `list_top_ups`, `ledger`, `capability_request`, `download_media`, `wait_for_run`.
- Typed request and response models. Unknown fields stay in `extra`; unknown status and outcome
  values decode as `Other`.
- `LoootError` with `status`, `code`, `message`, `request_id`, `retryable`, `retry_hint`,
  `retry_after_seconds`, `top_up` and `body`. Network errors and timeouts are `LoootError` too.
- `sdk-<uuid v4>` idempotency keys when none is given.
- Up to 2 retries on 429 and retryable 503 answers, with the same key.
- `User-Agent: looot-rust/<version> rustc/<version>` and an optional `X-Looot-Agent`.
