//! The blocking client against a mock server. Built only with `--features blocking`.

use looot::blocking::Looot;
use looot::{CatalogOverviewParams, JobRunRequest, Prefer, RunStatus};
use serde_json::json;
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[test]
fn blocking_client_runs_a_job_and_reads_the_overview() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let server = rt.block_on(MockServer::start());
    rt.block_on(
        Mock::given(method("GET"))
            .and(path("/v1/catalog/overview"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "revision": "1", "categories": [] })))
            .mount(&server),
    );
    rt.block_on(
        Mock::given(method("POST"))
            .and(path("/v1/runs"))
            .and(query_param("wait", "20"))
            .and(body_json(json!({
                "endpointId": "job:people.email.verify",
                "input": { "email": "jane.doe@example.com" },
                "idempotencyKey": "k1",
                "fallback": { "prefer": "cheapest" }
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "runId": "run_1", "status": "completed" })))
            .mount(&server),
    );

    let inner = looot::Looot::builder()
        .token("test-token")
        .base_url(server.uri())
        .build()
        .unwrap();
    let client = Looot::from_async(inner).unwrap();
    let overview = client.catalog_overview(&CatalogOverviewParams::new()).unwrap();
    assert_eq!(overview.revision, Some(json!("1")));
    let run = client
        .run_job(
            JobRunRequest::new("people.email.verify", json!({ "email": "jane.doe@example.com" }))
                .prefer(Prefer::Cheapest)
                .idempotency_key("k1")
                .wait(20),
        )
        .unwrap();
    assert_eq!(run.status, Some(RunStatus::Completed));
}
