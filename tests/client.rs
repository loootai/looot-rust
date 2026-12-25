//! Every method against a mock server, plus the error paths. No test reaches the network.

use std::time::Duration;

use looot::*;
use serde_json::{json, Value};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const TOKEN: &str = "test-token-123";

fn client(server: &MockServer) -> Looot {
    Looot::builder()
        .token(TOKEN)
        .base_url(server.uri())
        .max_retries(0)
        .build()
        .unwrap()
}

fn no_token_client(server: &MockServer) -> Looot {
    Looot::builder().token("").base_url(server.uri()).build().unwrap()
}

async fn only_request(server: &MockServer) -> Request {
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "expected exactly one request");
    requests.into_iter().next().unwrap()
}

fn query_of(request: &Request) -> Vec<(String, String)> {
    request
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

fn body_of(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

// ---------- contract conformance tests (section 12) ----------

#[tokio::test]
async fn c1_catalog_overview_sends_topic_and_no_authorization() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/catalog/overview"))
        .and(query_param("topic", "email"))
        .respond_with(ok(json!({
            "revision": "118131", "topic": "email", "matchCount": 74, "truncated": true,
            "jobs": [{ "id": "people.email.find", "providerCount": 17, "cheapestPerCall": 0.003598, "category": "enrichment", "newField": 1 }]
        })))
        .mount(&server)
        .await;
    let overview = client(&server)
        .catalog_overview(&CatalogOverviewParams::new().topic("email"))
        .await
        .unwrap();
    assert_eq!(overview.match_count, Some(74));
    assert_eq!(overview.jobs[0].id, "people.email.find");
    assert_eq!(overview.jobs[0].cheapest_per_call, Some(0.003598));
    assert_eq!(overview.jobs[0].extra.get("newField"), Some(&json!(1)));
    let request = only_request(&server).await;
    assert!(request.headers.get("authorization").is_none());
    assert_eq!(request.headers.get("accept").unwrap(), "application/json");
    assert!(request.headers.get("content-type").is_none());
}

#[tokio::test]
async fn c2_search_sends_bearer_maps_params_and_drops_unset() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/catalog/search"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(ok(json!({
            "query": "verify an email", "total": 7, "nextOffset": 5,
            "endpoints": [{ "endpointId": "icypeas-email-verify", "provider": "Icypeas", "capability": "people.email.verify",
                "estimatedPrice": 0.0019, "priceBasis": "perCall", "access": "runs_now", "async": false,
                "works": { "rate": 0.98, "runs": 120, "p50Ms": 380 } }]
        })))
        .mount(&server)
        .await;
    let params = SearchParams::new("verify an email")
        .prefer(Prefer::Cheapest)
        .max_price_micros(5000u64)
        .keyless(true);
    let results = client(&server).search(&params).await.unwrap();
    assert_eq!(results.endpoints[0].endpoint_id, "icypeas-email-verify");
    assert_eq!(results.endpoints[0].is_async, Some(false));
    assert_eq!(results.endpoints[0].works.as_ref().unwrap().p50_ms, Some(380.0));
    assert_eq!(results.next_offset, Some(5));
    let request = only_request(&server).await;
    let mut query = query_of(&request);
    query.sort();
    assert_eq!(
        query,
        vec![
            ("keyless".into(), "true".into()),
            ("maxPriceMicros".into(), "5000".into()),
            ("prefer".into(), "cheapest".into()),
            ("q".into(), "verify an email".into()),
        ]
    );
}

#[tokio::test]
async fn c3_token_route_without_token_raises_missing_token_and_sends_nothing() {
    let server = MockServer::start().await;
    let err = no_token_client(&server).balance().await.unwrap_err();
    assert_eq!(err.status, 401);
    assert_eq!(err.code, "missing_token");
    assert_eq!(
        err.message,
        "GET /v1/balance needs a token: set LOOOT_TOKEN or pass token"
    );
    assert!(!err.retryable);
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn c4_run_job_posts_job_id_wait_in_query_and_merges_prefer_into_fallback() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .and(query_param("wait", "20"))
        .and(body_json(json!({
            "endpointId": "job:people.email.verify",
            "input": { "email": "jane.doe@example.com" },
            "idempotencyKey": "k1",
            "fallback": { "maxAttempts": 3, "prefer": "cheapest" }
        })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "runId": "run_1", "status": "completed", "outcome": "hit",
            "requestedJob": { "id": "job:people.email.verify", "job": "people.email.verify", "prefer": "cheapest", "pickedEndpointId": "icypeas-email-verify", "skipped": [] },
            "route": { "servedBy": "icypeas-email-verify", "outcome": "hit", "chargedUsd": 0.0019, "capped": false,
                "attempts": [{ "n": 1, "endpointId": "icypeas-email-verify", "provider": "icypeas", "outcome": "hit", "status": "completed", "chargedUsd": 0.0019, "ms": 380 }],
                "skipped": [] }
        })))
        .mount(&server)
        .await;
    let run = client(&server)
        .run_job(
            JobRunRequest::new("people.email.verify", json!({ "email": "jane.doe@example.com" }))
                .prefer(Prefer::Cheapest)
                .fallback(FallbackOptions::new().max_attempts(3))
                .idempotency_key("k1")
                .wait(20),
        )
        .await
        .unwrap();
    assert_eq!(run.status, Some(RunStatus::Completed));
    assert_eq!(run.outcome, Some(RunOutcome::Hit));
    let route = run.route.unwrap();
    assert_eq!(route.served_by.as_deref(), Some("icypeas-email-verify"));
    assert_eq!(route.attempts[0].ms, Some(380.0));
    assert_eq!(
        run.requested_job.unwrap().picked_endpoint_id.as_deref(),
        Some("icypeas-email-verify")
    );
    let request = only_request(&server).await;
    assert_eq!(request.headers.get("content-type").unwrap(), "application/json");
}

#[tokio::test]
async fn c4b_run_job_prefer_with_fallback_true_or_absent_sends_prefer_only() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "runId": "r", "status": "queued" })))
        .mount(&server)
        .await;
    let looot = client(&server);
    looot
        .run_job(
            JobRunRequest::new("a.b", json!({}))
                .prefer(Prefer::Fastest)
                .fallback(true),
        )
        .await
        .unwrap();
    looot
        .run_job(JobRunRequest::new("a.b", json!({})).prefer(Prefer::Reliable))
        .await
        .unwrap();
    looot.run_job(JobRunRequest::new("a.b", json!({}))).await.unwrap();
    looot
        .run_job(JobRunRequest::new("a.b", json!({})).fallback(true))
        .await
        .unwrap();
    let bodies: Vec<Value> = server.received_requests().await.unwrap().iter().map(body_of).collect();
    assert_eq!(bodies[0]["fallback"], json!({ "prefer": "fastest" }));
    assert_eq!(bodies[1]["fallback"], json!({ "prefer": "reliable" }));
    assert!(
        bodies[2].get("fallback").is_none(),
        "a job run does not fall back by default"
    );
    assert_eq!(bodies[3]["fallback"], json!(true));
    for (request, body) in server.received_requests().await.unwrap().iter().zip(&bodies) {
        assert!(request.url.query().is_none(), "no wait means no query");
        assert_eq!(body["endpointId"], "job:a.b");
    }
}

#[tokio::test]
async fn c5_run_keeps_explicit_fallback_object_and_generates_sdk_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "runId": "run_000028", "status": "queued", "estimatedCost": 0.0019, "reservationId": "res_000025" })))
        .mount(&server)
        .await;
    let run = client(&server)
        .run(
            RunRequest::new("icypeas-email-verify", json!({ "email": "jane.doe@example.com" }))
                .fallback(FallbackOptions::new().max_attempts(2).max_cost_usd(0.05)),
        )
        .await
        .unwrap();
    assert_eq!(run.status, Some(RunStatus::Queued));
    assert!(!run.is_terminal());
    assert_eq!(run.reservation_id.as_deref(), Some("res_000025"));
    let body = body_of(&only_request(&server).await);
    assert_eq!(body["endpointId"], "icypeas-email-verify");
    assert_eq!(body["fallback"], json!({ "maxAttempts": 2, "maxCostUsd": 0.05 }));
    let key = body["idempotencyKey"].as_str().unwrap();
    assert!(key.starts_with("sdk-"), "{key}");
    assert_eq!(key.len(), 4 + 36);
    assert_eq!(&key[4 + 14..4 + 15], "4", "uuid v4");
    assert!(body.get("output").is_none());
}

#[tokio::test]
async fn c6_402_becomes_loooterror_with_code_request_id_and_top_up() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .respond_with(ResponseTemplate::new(402).set_body_json(json!({
            "error": { "code": "insufficient_balance", "message": "Balance too low.", "requestId": "req_1" },
            "topUp": { "checkoutUrl": null, "dashboardUrl": "https://looot.ai/usage?top_up=1", "minimumUsd": 5 }
        })))
        .mount(&server)
        .await;
    let err = client(&server).run(RunRequest::new("x", json!({}))).await.unwrap_err();
    assert_eq!(err.status, 402);
    assert_eq!(err.code, "insufficient_balance");
    assert_eq!(err.request_id.as_deref(), Some("req_1"));
    assert_eq!(err.message, "Balance too low.");
    assert!(!err.retryable);
    assert_eq!(err.top_up_url(), Some("https://looot.ai/usage?top_up=1"));
    assert_eq!(err.top_up.as_ref().unwrap().minimum_usd, Some(5.0));
    assert!(err.body.is_some());
    assert!(err.to_string().contains("insufficient_balance"));
}

#[tokio::test]
async fn c7_a_201_failed_run_is_returned_not_raised() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "runId": "run_9", "status": "failed", "outcome": "error", "actualCost": 0,
            "result": { "code": "no_supply_for_job" },
            "error": { "code": "validation_error", "message": "No endpoint does this job yet.", "whoseError": "customer",
                "retryable": false, "retryHint": "Ask for it with a capability request." }
        })))
        .mount(&server)
        .await;
    let run = client(&server)
        .run_job(JobRunRequest::new("made.up.job", json!({})))
        .await
        .unwrap();
    assert_eq!(run.status, Some(RunStatus::Failed));
    assert!(run.is_terminal());
    assert!(!run.is_success());
    let error = run.error.unwrap();
    assert_eq!(error.code, "validation_error");
    assert_eq!(error.retryable, Some(false));
    assert_eq!(
        error.retry_hint.as_deref(),
        Some("Ask for it with a capability request.")
    );
    assert_eq!(error.whose_error.as_deref(), Some("customer"));
}

#[tokio::test]
async fn c8_path_segments_are_encoded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({ "runId": "a/b", "status": "completed" })))
        .mount(&server)
        .await;
    let looot = client(&server);
    looot.get_run("a/b").await.unwrap();
    looot.inspect("job:people.email.find").await.unwrap();
    looot.public_catalog_item("x y?z").await.unwrap();
    let paths: Vec<String> = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .map(|r| r.url.path().to_string())
        .collect();
    assert_eq!(
        paths,
        vec![
            "/v1/runs/a%2Fb",
            "/v1/operations/job%3Apeople.email.find",
            "/v1/public-catalog/x%20y%3Fz"
        ]
    );
}

// ---------- every other method ----------

#[tokio::test]
async fn public_catalog_maps_params_and_reads_prices() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/public-catalog"))
        .respond_with(ok(json!({
            "items": [{ "catalogItemId": "anysite-api-emails-verify", "providerId": "anysite", "categories": ["web-data"],
                "capabilities": ["people_email_verify"], "parameters": [],
                "price": { "state": "known", "amountMicros": 143880, "currency": "USD", "unit": "call", "effectiveAt": "2026-10-12T22:40:56.205Z" },
                "provenanceTier": "unverified" }],
            "nextCursor": "eyJ2ZXJzaW9uIjoy"
        })))
        .mount(&server)
        .await;
    let page = client(&server)
        .public_catalog(
            &PublicCatalogParams::new()
                .capability("people_email_verify")
                .limit(1u32)
                .operation_id("op")
                .text("t"),
        )
        .await
        .unwrap();
    assert_eq!(page.next_cursor.as_deref(), Some("eyJ2ZXJzaW9uIjoy"));
    let price = page.items[0].price.as_ref().unwrap();
    assert_eq!((price.state.as_str(), price.amount_micros), ("known", Some(143880)));
    let request = only_request(&server).await;
    assert!(request.headers.get("authorization").is_none());
    let query = query_of(&request);
    assert!(query.contains(&("capability".into(), "people_email_verify".into())));
    assert!(query.contains(&("limit".into(), "1".into())));
    assert!(query.contains(&("operationId".into(), "op".into())));
    assert!(query.contains(&("text".into(), "t".into())));
}

#[tokio::test]
async fn public_catalog_item_reads_one_item_without_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/public-catalog/icypeas-email-verify"))
        .respond_with(ok(json!({ "catalogItemId": "icypeas-email-verify", "providerId": "icypeas", "price": { "state": "unknown", "reason": "no price yet" } })))
        .mount(&server)
        .await;
    let item = no_token_client(&server)
        .public_catalog_item("icypeas-email-verify")
        .await
        .unwrap();
    assert_eq!(item.provider_id.as_deref(), Some("icypeas"));
    assert_eq!(item.price.unwrap().reason.as_deref(), Some("no price yet"));
}

#[tokio::test]
async fn compare_public_catalog_posts_ids_without_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/public-catalog/compare"))
        .and(body_json(json!({ "catalogItemIds": ["a", "b"] })))
        .respond_with(ok(json!({ "items": [] })))
        .mount(&server)
        .await;
    let out = client(&server).compare_public_catalog(&["a", "b"]).await.unwrap();
    assert_eq!(out, json!({ "items": [] }));
    let request = only_request(&server).await;
    assert!(request.headers.get("authorization").is_none());
    assert_eq!(request.headers.get("content-type").unwrap(), "application/json");
}

#[tokio::test]
async fn inspect_reads_schema_and_effect() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/operations/icypeas-email-verify"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(ok(json!({
            "endpoint": { "id": "icypeas-email-verify", "price": { "estimateFormula": "$0.0019 / call" }, "effectClassification": "read" },
            "inputSchema": { "type": "object", "properties": { "email": { "type": "string" } } },
            "usageHints": {}
        })))
        .mount(&server)
        .await;
    let op = client(&server).inspect("icypeas-email-verify").await.unwrap();
    assert_eq!(op.endpoint.unwrap().effect_classification.as_deref(), Some("read"));
    assert_eq!(op.input_schema.unwrap()["properties"]["email"]["type"], "string");
}

#[tokio::test]
async fn get_run_with_trimming_sends_fields_and_max_items() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/runs/run_000028"))
        .respond_with(ok(json!({
            "runId": "run_000028", "status": "failed", "outcome": "error", "actualCost": 0,
            "error": { "code": "provider_error", "providerStatus": 502, "message": "The provider returned an error response.",
                "requestId": "req_x", "whoseError": "provider", "retryable": true, "retryHint": "Retry the run." },
            "pricing": { "finalChargeMicros": 0 }
        })))
        .mount(&server)
        .await;
    let run = client(&server)
        .get_run_with(
            "run_000028",
            &GetRunParams::new().fields(["emails", "person.name"]).max_items(10),
        )
        .await
        .unwrap();
    let error = run.error.as_ref().unwrap();
    assert_eq!(error.provider_status, Some(502));
    assert_eq!(error.retryable, Some(true));
    assert_eq!(run.final_charge_micros(), Some(0));
    let query = query_of(&only_request(&server).await);
    assert_eq!(
        query,
        vec![
            ("fields".into(), "emails,person.name".into()),
            ("max_items".into(), "10".into())
        ]
    );
}

#[tokio::test]
async fn get_run_without_params_sends_no_query() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/runs/run_1"))
        .respond_with(ok(json!({ "runId": "run_1", "status": "brand_new_status" })))
        .mount(&server)
        .await;
    let run = client(&server).get_run("run_1").await.unwrap();
    assert_eq!(
        run.status,
        Some(RunStatus::Other("brand_new_status".into())),
        "an unknown status must not crash"
    );
    assert!(only_request(&server).await.url.query().is_none());
}

#[tokio::test]
async fn list_runs_maps_params_and_reads_summaries() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/runs"))
        .respond_with(ok(json!({
            "nextCursor": "run_91f9",
            "runs": [{ "runId": "run_06d5", "endpointId": "linkup-search", "providerId": "linkup", "status": "completed",
                "createdAt": "2026-09-24T21:09:03.737Z", "actualCost": 0.005, "error": null }]
        })))
        .mount(&server)
        .await;
    let list = client(&server)
        .list_runs(
            &ListRunsParams::new()
                .status(RunStatus::Completed)
                .limit(5u32)
                .include_result(false)
                .capability("web.search"),
        )
        .await
        .unwrap();
    assert_eq!(list.next_cursor.as_deref(), Some("run_91f9"));
    assert_eq!(list.runs[0].status, Some(RunStatus::Completed));
    assert_eq!(list.runs[0].actual_cost, Some(0.005));
    let mut query = query_of(&only_request(&server).await);
    query.sort();
    assert_eq!(
        query,
        vec![
            ("capability".into(), "web.search".into()),
            ("includeResult".into(), "false".into()),
            ("limit".into(), "5".into()),
            ("status".into(), "completed".into()),
        ]
    );
}

#[tokio::test]
async fn cancel_run_posts_with_no_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs/run_000028/cancel"))
        .respond_with(ok(json!({ "runId": "run_000028", "status": "stopped" })))
        .mount(&server)
        .await;
    let run = client(&server).cancel_run("run_000028").await.unwrap();
    assert_eq!(run.status, Some(RunStatus::Stopped));
    let request = only_request(&server).await;
    assert!(request.body.is_empty());
    assert!(request.headers.get("content-type").is_none());
}

#[tokio::test]
async fn run_attempts_reads_attempts() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/runs/run_000028/attempts"))
        .respond_with(ok(json!({ "attempts": [{ "providerId": "hunter", "status": "succeeded", "costMicros": 12250, "latencyMs": 400 }] })))
        .mount(&server)
        .await;
    let attempts = client(&server).run_attempts("run_000028").await.unwrap();
    assert_eq!(attempts.attempts[0].cost_micros, Some(12250));
    assert_eq!(attempts.attempts[0].extra["latencyMs"], 400);
}

#[tokio::test]
async fn balance_reads_top_up_link() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/balance"))
        .respond_with(ok(json!({
            "workspaceId": "ws_test", "currency": "USD", "available": 94.628918, "reserved": 0,
            "topUpLink": { "minimumUsd": 5, "suggestedUsd": 5, "checkoutUrl": null, "dashboardUrl": "https://looot.ai/usage?top_up=1", "reason": "balance_sufficient" }
        })))
        .mount(&server)
        .await;
    let balance = client(&server).balance().await.unwrap();
    assert_eq!(balance.available, Some(94.628918));
    let link = balance.top_up_link.unwrap();
    assert_eq!(link.url(), Some("https://looot.ai/usage?top_up=1"));
    assert_eq!(link.minimum_usd, Some(5.0));
}

#[tokio::test]
async fn discover_maps_params() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/discover"))
        .respond_with(ok(
            json!({ "candidates": [{ "endpointId": "exa-search" }], "meta": { "count": 1 } }),
        ))
        .mount(&server)
        .await;
    let out = client(&server)
        .discover(
            &DiscoverParams::new("search the web")
                .endpoint_id("exa-search")
                .include_unavailable(true)
                .result_limit(5u32),
        )
        .await
        .unwrap();
    assert_eq!(out.candidates.len(), 1);
    let query = query_of(&only_request(&server).await);
    assert!(query.contains(&("query".into(), "search the web".into())));
    assert!(query.contains(&("endpointId".into(), "exa-search".into())));
    assert!(query.contains(&("includeUnavailable".into(), "true".into())));
    assert!(query.contains(&("resultLimit".into(), "5".into())));
}

#[tokio::test]
async fn catalog_endpoints_maps_params() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/catalog/endpoints"))
        .respond_with(ok(
            json!({ "endpoints": [], "nextCursor": null, "facets": { "category": {} } }),
        ))
        .mount(&server)
        .await;
    let page = client(&server)
        .catalog_endpoints(&CatalogEndpointsParams::new().facets(true).limit(100u32))
        .await
        .unwrap();
    assert!(page.next_cursor.is_none());
    assert!(page.facets.is_some());
    assert_eq!(page.extra["endpoints"], json!([]));
    let mut query = query_of(&only_request(&server).await);
    query.sort();
    assert_eq!(
        query,
        vec![("facets".into(), "true".into()), ("limit".into(), "100".into())]
    );
}

#[tokio::test]
async fn whoami_top_ups_and_ledger() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/whoami"))
        .respond_with(ok(json!({ "organization": { "slug": "acme" } })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/top-ups"))
        .respond_with(ok(json!({ "topUps": [{ "id": "tu_1" }] })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/ledger"))
        .and(query_param("limit", "2"))
        .respond_with(ok(json!({ "entries": [], "nextCursor": "c2" })))
        .mount(&server)
        .await;
    let looot = client(&server);
    assert_eq!(looot.whoami().await.unwrap().organization.unwrap()["slug"], "acme");
    assert_eq!(looot.list_top_ups().await.unwrap().top_ups.len(), 1);
    assert_eq!(
        looot
            .ledger(&LedgerParams::new().limit(2u32))
            .await
            .unwrap()
            .next_cursor
            .as_deref(),
        Some("c2")
    );
}

#[tokio::test]
async fn capability_request_posts_body_with_generated_key() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/capability-requests"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": "cr_1" })))
        .mount(&server)
        .await;
    let mut request = CapabilityRequest::new("Crunchbase funding rounds", "Funding rounds by company domain.");
    request.desired_inputs = Some(vec!["domain".into()]);
    let out = client(&server).capability_request(&request).await.unwrap();
    assert_eq!(out["id"], "cr_1");
    let body = body_of(&only_request(&server).await);
    assert_eq!(body["title"], "Crunchbase funding rounds");
    assert_eq!(body["desiredInputs"], json!(["domain"]));
    assert!(body["idempotencyKey"].as_str().unwrap().starts_with("sdk-"));
    assert!(body.get("desiredOutputs").is_none());
}

#[tokio::test]
async fn download_media_returns_bytes_with_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/runs/run_1/media"))
        .and(query_param("sig", "abc"))
        .and(header("accept", "*/*"))
        .and(header("authorization", format!("Bearer {TOKEN}").as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![1u8, 2, 3]))
        .mount(&server)
        .await;
    let looot = client(&server);
    let run: Run = serde_json::from_value(json!({ "runId": "run_1", "status": "completed", "result": { "media": { "downloadPath": "/v1/runs/run_1/media?sig=abc" } } })).unwrap();
    let bytes = looot.download_media(run.media_download_path().unwrap()).await.unwrap();
    assert_eq!(bytes, vec![1, 2, 3]);
    let absolute = format!("{}/v1/runs/run_1/media?sig=abc", server.uri());
    assert_eq!(looot.download_media(&absolute).await.unwrap(), vec![1, 2, 3]);
    let err = looot
        .download_media("https://elsewhere.example/file")
        .await
        .unwrap_err();
    assert_eq!(err.code, "validation_error");
    assert_eq!(
        server.received_requests().await.unwrap().len(),
        2,
        "the foreign host got nothing"
    );
}

#[tokio::test]
async fn wait_for_run_polls_until_terminal() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/runs/run_1"))
        .respond_with(ok(json!({ "runId": "run_1", "status": "running" })))
        .up_to_n_times(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/runs/run_1"))
        .respond_with(ok(
            json!({ "runId": "run_1", "status": "completed", "outcome": "miss" }),
        ))
        .mount(&server)
        .await;
    let run = client(&server)
        .wait_for_run_every("run_1", Duration::from_secs(5), Duration::from_millis(10))
        .await
        .unwrap();
    assert_eq!(run.status, Some(RunStatus::Completed));
    assert_eq!(run.outcome, Some(RunOutcome::Miss));
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn wait_for_run_times_out() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({ "runId": "run_1", "status": "pending_provider" })))
        .mount(&server)
        .await;
    let err = client(&server)
        .wait_for_run_every("run_1", Duration::from_millis(50), Duration::from_millis(10))
        .await
        .unwrap_err();
    assert_eq!(err.code, "wait_timeout");
}

// ---------- headers, config and error paths ----------

#[tokio::test]
async fn user_agent_and_agent_header() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({})))
        .mount(&server)
        .await;
    let looot = Looot::builder()
        .token(TOKEN)
        .base_url(format!("{}///", server.uri()))
        .agent("x".repeat(80))
        .build()
        .unwrap();
    assert!(!looot.base_url().ends_with('/'));
    looot.balance().await.unwrap();
    let request = only_request(&server).await;
    let ua = request.headers.get("user-agent").unwrap().to_str().unwrap();
    assert!(ua.starts_with(&format!("looot-rust/{VERSION} rustc/")), "{ua}");
    assert_eq!(
        request.headers.get("x-looot-agent").unwrap().to_str().unwrap().len(),
        64
    );
}

#[tokio::test]
async fn no_agent_header_unless_set() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({})))
        .mount(&server)
        .await;
    client(&server).balance().await.unwrap();
    assert!(only_request(&server).await.headers.get("x-looot-agent").is_none());
}

#[tokio::test]
async fn error_without_envelope_uses_http_status_and_header_request_id() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(404)
                .set_body_string("not here")
                .insert_header("x-request-id", "req_hdr"),
        )
        .mount(&server)
        .await;
    let err = client(&server).get_run("nope").await.unwrap_err();
    assert_eq!(err.status, 404);
    assert_eq!(err.code, "http_404");
    assert_eq!(err.message, "GET /v1/runs/nope failed with HTTP 404");
    assert_eq!(err.request_id.as_deref(), Some("req_hdr"));
    assert_eq!(err.body, Some(json!("not here")));
}

#[tokio::test]
async fn retryable_and_retry_hint_from_body_win_over_table() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "error": { "code": "runs_cursor_invalid", "message": "Bad cursor.", "retryable": true, "retryHint": "Page again with no cursor." } })))
        .mount(&server)
        .await;
    let err = client(&server)
        .list_runs(&ListRunsParams::new().cursor("bad"))
        .await
        .unwrap_err();
    assert_eq!(err.code, "runs_cursor_invalid");
    assert!(err.retryable);
    assert_eq!(err.retry_hint.as_deref(), Some("Page again with no cursor."));
}

#[tokio::test]
async fn retries_429_with_same_body_then_succeeds() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "0")
                .set_body_json(json!({ "error": { "code": "too_many_inflight_runs", "message": "Slow down." } })),
        )
        .up_to_n_times(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "runId": "run_1", "status": "completed" })))
        .mount(&server)
        .await;
    let looot = Looot::builder().token(TOKEN).base_url(server.uri()).build().unwrap();
    let run = looot.run(RunRequest::new("x", json!({}))).await.unwrap();
    assert_eq!(run.run_id, "run_1");
    let bodies: Vec<Value> = server.received_requests().await.unwrap().iter().map(body_of).collect();
    assert_eq!(bodies.len(), 3);
    assert_eq!(
        bodies[0]["idempotencyKey"], bodies[2]["idempotencyKey"],
        "a retry reuses the key"
    );
}

#[tokio::test]
async fn retries_stop_after_max_and_return_the_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503).insert_header("retry-after", "0").set_body_json(json!({ "error": { "code": "catalog_loading", "message": "Loading.", "requestId": "req_5" }, "retryAfterSeconds": 0 })))
        .mount(&server)
        .await;
    let looot = Looot::builder()
        .token(TOKEN)
        .base_url(server.uri())
        .max_retries(2)
        .build()
        .unwrap();
    let err = looot.catalog_overview(&CatalogOverviewParams::new()).await.unwrap_err();
    assert_eq!(err.code, "catalog_loading");
    assert!(err.retryable);
    assert_eq!(err.retry_after_seconds, Some(0.0));
    assert_eq!(server.received_requests().await.unwrap().len(), 3);
}

#[tokio::test]
async fn no_retry_on_4xx_or_billing_unavailable() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/balance"))
        .respond_with(
            ResponseTemplate::new(503)
                .insert_header("retry-after", "0")
                .set_body_json(json!({ "error": { "code": "billing_unavailable", "message": "x" } })),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/catalog/search"))
        .respond_with(
            ResponseTemplate::new(403)
                .set_body_json(json!({ "error": { "code": "forbidden", "message": "catalog.read scope required" } })),
        )
        .mount(&server)
        .await;
    let looot = Looot::builder()
        .token(TOKEN)
        .base_url(server.uri())
        .max_retries(2)
        .build()
        .unwrap();
    let billing = looot.balance().await.unwrap_err();
    assert!(!billing.retryable);
    let forbidden = looot.search(&SearchParams::new("x")).await.unwrap_err();
    assert_eq!((forbidden.status, forbidden.code.as_str()), (403, "forbidden"));
    assert_eq!(server.received_requests().await.unwrap().len(), 2, "no retries");
}

#[tokio::test]
async fn network_error_becomes_loooterror_status_0() {
    let looot = Looot::builder()
        .token(TOKEN)
        .base_url("http://127.0.0.1:9")
        .build()
        .unwrap();
    let err = looot.balance().await.unwrap_err();
    assert_eq!(err.status, 0);
    assert_eq!(err.code, "network_error");
    assert!(err.retryable);
    assert!(!err.message.contains(TOKEN));
}

#[tokio::test]
async fn timeout_becomes_loooterror_timeout() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ok(json!({})).set_delay(Duration::from_millis(500)))
        .mount(&server)
        .await;
    let looot = Looot::builder()
        .token(TOKEN)
        .base_url(server.uri())
        .timeout(Duration::from_millis(50))
        .build()
        .unwrap();
    let err = looot.balance().await.unwrap_err();
    assert_eq!((err.status, err.code.as_str()), (0, "timeout"));
    assert!(err.retryable);
}

#[tokio::test]
async fn invalid_json_on_2xx_is_invalid_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>"))
        .mount(&server)
        .await;
    let err = client(&server).balance().await.unwrap_err();
    assert_eq!((err.status, err.code.as_str()), (200, "invalid_response"));
}

#[test]
fn token_never_shows_in_debug() {
    let looot = Looot::builder().token(TOKEN).build().unwrap();
    let text = format!("{looot:?} {:?}", Looot::builder().token(TOKEN));
    assert!(!text.contains(TOKEN), "{text}");
    assert!(text.contains("<redacted>"));
    assert_eq!(looot.base_url(), DEFAULT_BASE_URL);
}

#[tokio::test]
async fn a_paid_run_with_changed_field_types_still_decodes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/v1/runs"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "runId": "run_1", "status": "failed", "actualCost": "0.0019", "replayed": "no",
            "error": { "code": "provider_error", "retryable": "yes", "providerStatus": 70000 },
            "route": { "chargedUsd": 0.0019, "capped": 0, "attempts": [{ "n": "1", "billed": 1, "ms": 380, "provider": "x" }] }
        })))
        .mount(&server)
        .await;
    let run = client(&server)
        .run_job(JobRunRequest::new("a.b", json!({})))
        .await
        .unwrap();
    assert_eq!(run.run_id, "run_1");
    assert_eq!((run.actual_cost, run.replayed), (None, None));
    let error = run.error.as_ref().unwrap();
    assert_eq!(
        (error.code.as_str(), error.retryable, error.provider_status),
        ("provider_error", None, None)
    );
    let route = run.route.as_ref().unwrap();
    assert_eq!((route.charged_usd, route.capped), (Some(0.0019), None));
    let attempt = &route.attempts[0];
    assert_eq!((attempt.n, attempt.billed, attempt.ms), (None, None, Some(380.0)));
    assert_eq!(attempt.provider.as_deref(), Some("x"));
}

#[test]
fn null_lists_and_ids_decode_as_empty() {
    let run: Run = serde_json::from_value(
        json!({ "runId": null, "status": "completed", "requestedJob": { "skipped": null }, "error": null }),
    )
    .unwrap();
    assert_eq!(run.run_id, "");
    assert!(run.requested_job.as_ref().unwrap().skipped.is_empty());
    assert!(run.is_success());
}
