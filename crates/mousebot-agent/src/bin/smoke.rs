//! Headless smoke test: parse a plan and run it against the mock backend.
//!
//! This binary turns the agent core into a usable CLI for CI and for
//! validating plans before a real desktop is involved.
//!
//! Usage:
//!   smoke "[{\"kind\":\"click\",\"target\":\"Submit\"},{\"kind\":\"done\"}]"

use std::io::{self, Write};
use std::process::ExitCode;

use mousebot_agent::executor::{SafetyPolicy, execute_plan};
use mousebot_agent::{MockBackend, parse_and_count};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let plan_text = match args.get(1) {
        Some(text) => text.clone(),
        None => {
            eprintln!("usage: smoke <plan-json>");
            eprintln!("  plan-json: a JSON array, envelope, or single action");
            return ExitCode::from(2);
        }
    };

    let (plan, count) = match parse_and_count(&plan_text) {
        Ok(ok) => ok,
        Err(err) => {
            eprintln!("plan error: {err}");
            return ExitCode::from(2);
        }
    };

    println!("parsed {count} action(s):");
    for (i, action) in plan.iter().enumerate() {
        println!("  #{i}  {}", action.label());
    }

    let backend = MockBackend::new();
    let policy = SafetyPolicy::default();

    match execute_plan(&plan, &backend, &policy) {
        Ok(report) => {
            println!("\nresult: {}", report.summary);
            println!(
                "executed {} step(s), attempted {}",
                report.executed_steps,
                report.attempted.len()
            );
            io::stdout().flush().unwrap();
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("result: {err}");
            ExitCode::from(1)
        }
    }
}
