//! MouseBot CLI entry point.
//!
//! This binary turns the agent core (plan parsing, deterministic execution,
//! safety guard) into a runnable headless runner. The real desktop backend
//! (Windows UIA, providers) is intentionally not wired in yet — that is the
//! next step, and it will replace the sandbox backend with a real one.

use std::io::{self, Write};
use std::process::ExitCode;

use mousebot_agent::executor::{SafetyPolicy, execute_plan};
use mousebot_agent::{MockBackend, parse_and_count};
use mousebot_core::{Config, init_tracing};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    init_tracing();
    let args: Vec<String> = std::env::args().collect();

    if args.len() < 2 || args[1] == "help" || args[1] == "--help" || args[1] == "-h" {
        print_usage();
        return if args.len() < 2 {
            ExitCode::from(2)
        } else {
            ExitCode::SUCCESS
        };
    }

    match args[1].as_str() {
        "version" | "--version" | "-V" => {
            println!("mousebot {VERSION}");
            ExitCode::SUCCESS
        }
        "run" => run(&args[2..]),
        other => {
            eprintln!("unknown command: {other}");
            eprintln!();
            print_usage();
            ExitCode::from(2)
        }
    }
}

fn print_usage() {
    println!("mousebot {VERSION} — ultra-fast pure-Rust desktop automation agent");
    println!();
    println!("USAGE:");
    println!("  mousebot run <plan-json> [--config <path>]");
    println!("  mousebot version");
    println!();
    println!("COMMANDS:");
    println!("  run      Parse and execute a plan against the sandbox backend");
    println!("  version  Print the MouseBot version");
    println!();
    println!("OPTIONS (for 'run'):");
    println!("  --config <path>  Load a Config from this JSON file (validated before running)");
    println!();
    println!("PLAN JSON:");
    println!("  A JSON array, an envelope {{\"actions\": [...]}}, or a single action object.");
    println!("  Example: [{{\"kind\":\"click\",\"target\":\"Submit\"}},{{\"kind\":\"done\"}}]");
}

fn run(args: &[String]) -> ExitCode {
    let mut plan_text: Option<String> = None;
    let mut config_path: Option<String> = None;

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--config" => {
                if let Some(path) = iter.next() {
                    config_path = Some(path.clone());
                } else {
                    eprintln!("error: --config requires a path argument");
                    return ExitCode::from(2);
                }
            }
            "--help" | "-h" => {
                print_usage();
                return ExitCode::SUCCESS;
            }
            other => {
                if plan_text.is_some() {
                    eprintln!("error: unexpected argument: {other}");
                    return ExitCode::from(2);
                }
                plan_text = Some(other.to_string());
            }
        }
    }

    let plan_text = match plan_text {
        Some(text) => text,
        None => {
            eprintln!("error: missing plan JSON");
            print_usage();
            return ExitCode::from(2);
        }
    };

    let config = match config_path.as_deref() {
        Some(path) => {
            let path = std::path::PathBuf::from(path);
            match Config::from_file(&path) {
                Ok(cfg) => {
                    if let Err(err) = cfg.validate() {
                        eprintln!("config invalid: {err}");
                        return ExitCode::from(2);
                    }
                    cfg
                }
                Err(err) => {
                    eprintln!("error loading config: {err}");
                    return ExitCode::from(2);
                }
            }
        }
        None => Config::default(),
    };

    let (plan, count) = match parse_and_count(&plan_text) {
        Ok(ok) => ok,
        Err(err) => {
            eprintln!("plan error: {err}");
            return ExitCode::from(2);
        }
    };

    println!(
        "config: provider={:?} model={:?} effort={:?} headless={}",
        config.provider, config.model, config.effort, config.headless
    );
    println!("parsed {count} action(s):");
    for (i, action) in plan.iter().enumerate() {
        println!("  #{i}  {}", action.label());
    }

    let backend = MockBackend::new();
    let policy = SafetyPolicy {
        max_steps: config.max_steps as usize,
        ..SafetyPolicy::default()
    };

    match execute_plan(&plan, &backend, &policy) {
        Ok(report) => {
            println!();
            println!("result: {}", report.summary);
            println!(
                "executed {} step(s), attempted {}",
                report.executed_steps,
                report.attempted.len()
            );
            io::stdout().flush().unwrap();
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!();
            eprintln!("result: {err}");
            ExitCode::from(1)
        }
    }
}
