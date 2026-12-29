//! MouseBot CLI entry point.
//!
//! Supports running plans against either the headless `MockBackend` (default)
//! or the live Windows `DesktopBackend` (`--live`), as well as inspecting live
//! desktop windows, UIA accessibility trees, and screenshots.

use std::io::{self, Write};
use std::process::ExitCode;

use mousebot_agent::executor::{SafetyPolicy, execute_plan};
use mousebot_agent::{DesktopBackend, MockBackend, parse_and_count, run_sandbox_window_process};
use mousebot_core::{Config, init_tracing};
use mousebot_cursor::{ScreenResolution, ScreenshotScope, capture_screenshot, capture_snippet};
use mousebot_providers::{ByokConfig, probe_all_providers};
use mousebot_uia::UiaEngine;
use mousebot_voice::{list_input_devices, probe_microphone};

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
        "snapshot" => cmd_snapshot(&args[2..]),
        "windows" => cmd_windows(&args[2..]),
        "screenshot" => cmd_screenshot(&args[2..]),
        "providers" => cmd_providers(&args[2..]),
        "voice" => cmd_voice(&args[2..]),
        "sandbox-window" => cmd_sandbox_window(&args[2..]),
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
    println!("  mousebot run <plan-json> [--config <path>] [--live] [--allow-open]");
    println!("  mousebot snapshot [--max-nodes <n>] [--json]");
    println!("  mousebot windows [--json]");
    println!("  mousebot screenshot [--scope window|screen] [--res 96p..720p] [--out <path>]");
    println!("  mousebot providers [--json]");
    println!("  mousebot voice [--json]");
    println!("  mousebot sandbox-window --state-file <path>");
    println!("  mousebot version");
    println!();
    println!("COMMANDS:");
    println!("  run             Parse and execute a plan (sandboxed MockBackend by default)");
    println!("  snapshot        Capture the foreground window's UIA accessibility tree");
    println!("  windows         List visible top-level windows");
    println!(
        "  screenshot      Capture a scaled JPEG screenshot of the foreground window or screen"
    );
    println!("  providers       Probe installed CLI providers and BYOK API key configuration");
    println!("  sandbox-window  Launch the out-of-process Win32 sandbox target window");
    println!("  version         Print the MouseBot version");
}

fn run(args: &[String]) -> ExitCode {
    let mut plan_text: Option<String> = None;
    let mut config_path: Option<String> = None;
    let mut live = false;
    let mut allow_open = false;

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
            "--live" => live = true,
            "--allow-open" => allow_open = true,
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
        "config: provider={:?} model={:?} effort={:?} headless={} live={}",
        config.provider, config.model, config.effort, config.headless, live
    );
    println!("parsed {count} action(s):");
    for (i, action) in plan.iter().enumerate() {
        println!("  #{i}  {}", action.label());
    }

    let policy = SafetyPolicy {
        max_steps: config.max_steps as usize,
        refuse_consequential: !allow_open && config.safety_guard_on,
    };

    let exec_result = if live {
        match DesktopBackend::new() {
            Ok(b) => execute_plan(&plan, &b, &policy),
            Err(err) => {
                eprintln!("desktop backend init error: {err}");
                return ExitCode::from(1);
            }
        }
    } else {
        execute_plan(&plan, &MockBackend::new(), &policy)
    };

    match exec_result {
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

fn cmd_snapshot(args: &[String]) -> ExitCode {
    let mut max_nodes: usize = 64;
    let mut as_json = false;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--max-nodes" => {
                let Some(v) = iter.next().and_then(|s| s.parse::<usize>().ok()) else {
                    eprintln!("error: --max-nodes requires a positive integer");
                    return ExitCode::from(2);
                };
                max_nodes = v;
            }
            "--json" => as_json = true,
            other => {
                eprintln!("error: unexpected argument: {other}");
                return ExitCode::from(2);
            }
        }
    }

    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("runtime error: {err}");
            return ExitCode::from(1);
        }
    };

    let uia = match UiaEngine::start() {
        Ok(u) => u,
        Err(err) => {
            eprintln!("UIA init error: {err}");
            return ExitCode::from(1);
        }
    };

    match rt.block_on(uia.snapshot_foreground(max_nodes)) {
        Ok(snap) => {
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&snap).unwrap_or_default()
                );
            } else {
                println!(
                    "window: \"{}\" ({}) [{}x{}]",
                    snap.window.title,
                    snap.window.process_name,
                    snap.window.rect.width(),
                    snap.window.rect.height()
                );
                println!("nodes ({}):", snap.nodes.len());
                for node in &snap.nodes {
                    let (cx, cy) = node.rect.center();
                    println!(
                        "  [{}] {:10} \"{}\" @ ({}, {})",
                        node.id, node.role, node.name, cx, cy
                    );
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("snapshot error: {err}");
            ExitCode::from(1)
        }
    }
}

fn cmd_windows(args: &[String]) -> ExitCode {
    let as_json = args.iter().any(|a| a == "--json");
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("runtime error: {err}");
            return ExitCode::from(1);
        }
    };
    let uia = match UiaEngine::start() {
        Ok(u) => u,
        Err(err) => {
            eprintln!("UIA init error: {err}");
            return ExitCode::from(1);
        }
    };
    match rt.block_on(uia.list_windows()) {
        Ok(wins) => {
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&wins).unwrap_or_default()
                );
            } else {
                for w in &wins {
                    let fg = if w.is_foreground { "*" } else { " " };
                    println!("{fg} [0x{:x}] {} — \"{}\"", w.hwnd, w.process_name, w.title);
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("windows error: {err}");
            ExitCode::from(1)
        }
    }
}

fn cmd_screenshot(args: &[String]) -> ExitCode {
    let mut scope = ScreenshotScope::Window;
    let mut res = ScreenResolution::P360;
    let mut out_path: Option<String> = None;

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--scope" => {
                let Some(s) = iter.next() else {
                    eprintln!("error: --scope requires 'window' or 'screen'");
                    return ExitCode::from(2);
                };
                scope = match s.to_ascii_lowercase().as_str() {
                    "screen" => ScreenshotScope::Screen,
                    "window" => ScreenshotScope::Window,
                    _ => {
                        eprintln!("error: --scope must be 'window' or 'screen'");
                        return ExitCode::from(2);
                    }
                };
            }
            "--res" => {
                let Some(r) = iter.next() else {
                    eprintln!("error: --res requires a resolution (e.g. 360p, 720p)");
                    return ExitCode::from(2);
                };
                res = ScreenResolution::from_str_loose(r);
            }
            "--out" => {
                let Some(p) = iter.next() else {
                    eprintln!("error: --out requires a file path");
                    return ExitCode::from(2);
                };
                out_path = Some(p.clone());
            }
            other => {
                eprintln!("error: unexpected argument: {other}");
                return ExitCode::from(2);
            }
        }
    }

    if let Some(path) = out_path.as_deref() {
        match capture_snippet(None, None, 0, res, false, Some(path)) {
            Ok(snip) => {
                println!(
                    "saved {} ({}x{}, {} bytes base64) to {}",
                    snip.mime_type,
                    snip.width,
                    snip.height,
                    snip.base64_data.len(),
                    path
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("screenshot error: {err}");
                ExitCode::from(1)
            }
        }
    } else {
        match capture_screenshot(scope, res) {
            Ok(shot) => {
                println!(
                    "captured {} ({}x{}, {} bytes base64)",
                    shot.mime_type,
                    shot.width,
                    shot.height,
                    shot.base64_data.len()
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("screenshot error: {err}");
                ExitCode::from(1)
            }
        }
    }
}

fn cmd_providers(args: &[String]) -> ExitCode {
    let as_json = args.iter().any(|a| a == "--json");
    let statuses = probe_all_providers(&ByokConfig::default());
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&statuses).unwrap_or_default()
        );
    } else {
        for s in &statuses {
            let mark = if s.available { "+" } else { "-" };
            println!("[{mark}] {:18} ({})", s.label, s.detail);
        }
    }
    ExitCode::SUCCESS
}

fn cmd_voice(args: &[String]) -> ExitCode {
    let as_json = args.iter().any(|a| a == "--json");
    let devices = list_input_devices();
    let probe = probe_microphone(None).ok();
    if as_json {
        let payload = serde_json::json!({
            "devices": devices,
            "default_probe": probe.map(|(name, rate, ch)| serde_json::json!({
                "name": name,
                "sample_rate": rate,
                "channels": ch,
            })),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_default()
        );
    } else {
        println!("input devices ({}):", devices.len());
        for d in &devices {
            println!("  - {d}");
        }
        match probe {
            Some((name, rate, ch)) => {
                println!("default mic: \"{name}\" ({rate} Hz, {ch} ch)");
            }
            None => println!("default mic: none detected"),
        }
    }
    ExitCode::SUCCESS
}

fn cmd_sandbox_window(args: &[String]) -> ExitCode {
    let mut state_file: Option<String> = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == "--state-file" {
            state_file = iter.next().cloned();
        } else {
            eprintln!("error: unexpected argument: {arg}");
            return ExitCode::from(2);
        }
    }
    let Some(path) = state_file else {
        eprintln!("error: --state-file <path> is required");
        return ExitCode::from(2);
    };
    match run_sandbox_window_process(std::path::Path::new(&path)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("sandbox-window error: {err}");
            ExitCode::from(1)
        }
    }
}
