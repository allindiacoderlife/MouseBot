# MouseBot

**Pure-Rust computer-use desktop automation agent** with a Liquid Glass Companion UI, Dynamic Notch HUD, local offline speech recognition, UI Automation DOM inspection, and multi-provider AI orchestration.

## Features

- **Liquid Glass Companion & Dynamic Notch**: Hardware-accelerated desktop UI built with GPUI + `gpui-liquid-glass` on Windows (and Rune on other platforms), featuring a collapsible Dynamic Notch HUD, system tray integration, and global voice hotkey (`Alt+Shift+Space`).
- **Local Offline Voice Control**: Built-in streaming speech-to-text and 3-word mid-flight voice steering with zero cloud audio dependency:
  - **TinyASR** (`EN+RU+UK`, INT4)
  - **Cohere Transcribe 2 Nano** (`14 languages`, Q4_K_M)
  - **Moonshine Medium** (`EN`, Q8_0)
  - **GigaAM v4** (`RU+EN`, Q8_0)
- **Accessibility-First Automation**: Out-of-process Windows UI Automation (UIA) tree inspection paired with smooth animated cursor glides and keyboard/mouse input synthesis.
- **BYOS & BYOK Providers**: Works with subscription CLIs (**Antigravity**, **Codex**, **Claude**, **Cursor**, **OpenCode**, **Grok**, **Kiro**, **Pi**) and direct API keys (**OpenAI**, **Anthropic**, **Gemini**).
- **MCP Server & Benchmarks**: Built-in Model Context Protocol server (`stdio` or Streamable HTTP) and deterministic sandbox / Dive Arena evaluation suites.

## Workspace

| Crate | Purpose |
| --- | --- |
| `mousebot-app` | Main `mousebot` binary: Companion UI, Dynamic Notch, system tray, CLI, MCP server, and signed self-updater. |
| `mousebot-core` | Shared config (`AppConfig`, `ProviderKind`, `SpeechModel`, `ReasoningEffort`), `TraceStore`, `SteeringHub`, and `NetworkMonitor`. |
| `mousebot-agent` | `AgentHarness`, `ToolExecutor`, safety guards, sandbox target window, and Dive Arena benchmark suite. |
| `mousebot-providers` | Multi-provider engine, warm CLI sessions, BYOK API clients, and model discovery. |
| `mousebot-uia` | Out-of-process UIA accessibility DOM extraction, event watching, and screen capture. |
| `mousebot-cursor` | Animated agent cursor overlay, input synthesis, and installed app catalog. |
| `mousebot-voice` | `cpal` 16 kHz microphone capture, VAD, TinyASR & `transcribe.cpp` GGUF inference, and live word steering. |

## Quick Start

### Build & Test

```bash
cargo build --workspace --locked
cargo test --workspace --locked
```

### Launch the Desktop App

```bash
cargo run -p mousebot-app
```

### CLI Commands

```bash
# Run a live desktop automation task
cargo run -p mousebot-app -- run "Open Notepad and type hello"

# Inspect the foreground window's UIA accessibility tree
cargo run -p mousebot-app -- uia-dump

# Probe available BYOS CLIs and models
cargo run -p mousebot-app -- providers --discover

# Test microphone capture or local speech-to-text
cargo run -p mousebot-app -- test-mic
cargo run -p mousebot-app -- test-stt

# Run the deterministic sandbox benchmark suite
cargo run -p mousebot-app -- test-suite --mode sandbox
cargo run -p mousebot-app -- arena

# Start the built-in MCP server (stdio, or --http 127.0.0.1:8787)
cargo run -p mousebot-app -- mcp
```

## License

MIT — see [LICENSE](LICENSE).
