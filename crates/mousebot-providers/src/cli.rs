//! CLI subprocess provider runners (ACP, Claude stream, Codex, etc.).

use crate::discovery::{clean_provider_env, command_for_provider, resolve_executable};
use crate::types::{TurnRequest, TurnResponse};
use anyhow::{Context, Result, anyhow};
use mousebot_core::ProviderKind;
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

/// Runs a single prompt turn via an installed CLI provider (`claude`, `codex`, `agy`, etc.).
pub async fn run_cli_turn(kind: ProviderKind, req: &TurnRequest) -> Result<TurnResponse> {
    let started = Instant::now();
    let cmd_name = command_for_provider(kind);
    let exe = resolve_executable(cmd_name)
        .ok_or_else(|| anyhow!("provider CLI `{cmd_name}` not found on PATH"))?;

    let combined_prompt = if req.system_prompt.trim().is_empty() {
        req.user_prompt.clone()
    } else {
        format!("{}\n\n{}", req.system_prompt, req.user_prompt)
    };

    let mut cmd = Command::new(&exe);
    cmd.env_clear().envs(clean_provider_env());
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    match kind {
        ProviderKind::Claude => {
            cmd.args(["-p", "--output-format", "text"]);
            if !req.model.is_empty() {
                cmd.args(["--model", &req.model]);
            }
        }
        ProviderKind::Codex => {
            cmd.args(["exec", "-"]);
            if !req.model.is_empty() {
                cmd.args(["--model", &req.model]);
            }
        }
        ProviderKind::Antigravity | ProviderKind::OpenCode | ProviderKind::Kiro => {
            cmd.args(["-p", &combined_prompt]);
        }
        _ => {
            cmd.args(["-p", &combined_prompt]);
        }
    }

    let mut child = cmd
        .spawn()
        .with_context(|| format!("failed to spawn `{cmd_name}`"))?;

    if matches!(kind, ProviderKind::Claude | ProviderKind::Codex)
        && let Some(mut stdin) = child.stdin.take()
    {
        stdin.write_all(combined_prompt.as_bytes()).await?;
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(Duration::from_secs(60), child.wait_with_output())
        .await
        .map_err(|_| anyhow!("provider CLI `{cmd_name}` timed out after 60s"))??;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "`{cmd_name}` exited with {}: {}",
            output.status,
            stderr.trim()
        ));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(TurnResponse {
        text,
        model: req.model.clone(),
        latency_ms: started.elapsed().as_millis() as u64,
    })
}
