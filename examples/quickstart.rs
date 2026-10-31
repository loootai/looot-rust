//! Finds a work email with job:people.email.find, after checking the balance.
//! Paid: run it only with your own token. `LOOOT_TOKEN=cs_ms_... cargo run --example quickstart`
use looot::{JobRunRequest, Looot};
use serde_json::json;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let looot = Looot::new()?;
    let balance = looot.balance().await?;
    if balance.available.unwrap_or(0.0) < 0.10 {
        let link = balance
            .top_up_link
            .as_ref()
            .and_then(|l| l.url())
            .unwrap_or("https://looot.ai/usage");
        println!("Add credit first: {link}");
        return Ok(());
    }
    let input = json!({ "first_name": "Jane", "last_name": "Doe", "domain": "example.com" });
    let run = looot
        .run_job(JobRunRequest::new("people.email.find", input).fallback(true).wait(20))
        .await?;
    println!(
        "status {:?}, outcome {:?}, cost {:?}",
        run.status, run.outcome, run.actual_cost
    );
    if let Some(error) = &run.error {
        println!("{}: {}", error.code, error.retry_hint.as_deref().unwrap_or(""));
    }
    println!("{}", run.result.unwrap_or_default());
    Ok(())
}
