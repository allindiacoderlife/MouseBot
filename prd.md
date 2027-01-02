# MouseBot — Product Requirements Document

**Ultra-fast pure-Rust desktop automation agent.**

## Vision

MouseBot is a native Windows (and eventually macOS/Linux) desktop automation agent that lets users control their PC via voice or text commands. It's designed to be fast, safe, and work with existing AI subscriptions (Codex, Claude, Antigravity, etc.) or direct API keys.

## Current State (v0.1.0)

### Completed
- **`mousebot-core`**: Config (provider, model, effort, max_steps, headless, safety_guard_on), ProviderKind, Effort, ConfigError, init_tracing
- **`mousebot-agent`**: Action (Click/Type/Key/Scroll/Open/Verify/Done), plan parser (lenient JSON), Backend trait, MockBackend, DesktopBackend, out-of-process Win32 `SandboxHandle` / `SandboxState`, and full Phase 3 agent loop (`harness`, `controller`, `executor`, `gate`, `verify`, `settle`, `prepare`, `prompt`, `model_profile`, `plan_guard`, `task_record`, `local`, `search`, `tictactoe`, `bot`, `agenda`, `lens_flow`, `numbers`, `shapes`)
- **`mousebot-app`**: CLI binary with `run` (`--live`, `--allow-open`), `snapshot`, `windows`, `screenshot`, `providers`, `voice`, `notch`, `companion`, `mcp`, `updates`, `sandbox-window`, and `version` commands
- **`mousebot-providers`**: Provider discovery (`probe_all_providers`, `clean_provider_env`), `ReadinessCache`, `StreamingActionParser`, BYOK HTTP clients (OpenAI/Anthropic/Gemini), and CLI runners (ACP/Claude/Codex)
- **`mousebot-uia`**: UIA types (Rect, WindowInfo, UiNode, UiSnapshot, UiAction, UiLayer, BrowserTab, TargetVerification, verify_live_target) and Windows `UiaEngine` (snapshots, window listing, browser tabs, pattern execution)
- **`mousebot-cursor`**: Win32 `SendInput` mouse/keyboard input and GDI screenshot/snippet capture (`capture_raw_bgra_frame`, `capture_screenshot`, `capture_snippet`)
- **`mousebot-voice`**: WASAPI/`cpal` device discovery & probing, `Resampler16k`, `AudioRingBuffer`, `SimpleVad`, `SileroVad`, `ContextSpeechCorrector`, `IncrementalWordSteerer`, `SpeakerVerifier`, `SpeechFeedbackGuard`, `TranscribeEngine`

### Not Started
- UIA watcher / out-of-process helper / Chromium wake-up / macOS AX
- Cursor clipboard, app catalog, Set-of-Mark, overlay, CV watch
- UI (notch, companion app, tray, hotkey)
- Full agent loop (harness, controller, gate, settle, prepare, prompt, model_profile, plan_guard, task_record, local, search, tictactoe, bot, agenda, lens_flow, numbers, shapes)

## Architecture (based on reference)

### Crates

1. **`mousebot-core`** — Shared types, config, memory, network, paths, steering, trace
2. **`mousebot-agent`** — Agent loop: harness, controller, executor, gate, verify, settle, prepare, prompt, model_profile, plan_guard, task_record, local, search, tictactoe, bot, agenda, lens_flow, numbers, shapes, sandbox
3. **`mousebot-app`** — CLI + GUI: notch, companion app, tray, hotkey, MCP server, install, updates, package
4. **`mousebot-cursor`** — Input, screenshot, clipboard, apps, lens, overlay, panel, som, annotate, cv_watch, typography
5. **`mousebot-providers`** — ACP, BYOK, Claude stream, Codex app, discovery, readiness, stream parser
6. **`mousebot-uia`** — UIA engine, watcher, types, helper, chromium, ax (macOS)
7. **`mousebot-voice`** — Capture, corrector, ffi, resampler, ring, silero, speaker, speech_out, steerer, vad

### Key Components

#### Agent Loop
- **Harness**: Orchestrates the agent run, manages session state, handles interruptions
- **Controller**: Deterministic decision-making (local shortcuts, finite-choice ranking)
- **Executor**: Executes tools (click, type, scroll, etc.) against the desktop
- **Gate**: Safety gate (cancel-generation fencing, deduplication, readiness, navigation barriers, window binding, consequential-action authorization)
- **Verify**: Workflow verification predicates (YouTube Popular tab, WhatsApp chat ready, etc.)
- **Settle**: Change-driven settle detector (ignores ticking clocks, detects meaningful UI changes)
- **Prepare**: Concurrent session preparation (UIA snapshot, provider readiness, network health)
- **Prompt**: System prompt for the planner model
- **Model Profile**: Per-model prompt profiles (GPT-6 Luna Low, Gemini Helium Low, Claude Haiku, Local VLM)
- **Plan Guard**: Execution guards for cheap models (per-step assertions, quick-click pipelining, window-pinned stream guard)
- **Task Record**: Structured task record, pending draft slots, target/window binding
- **Local**: Deterministic shortcuts for complete, unambiguous requests
- **Search**: Time-bounded move selection for computer opponents (chess)
- **Tic-Tac-Toe**: Near-instant pure-Rust Google Tic-Tac-Toe local engine
- **Bot**: Read the computer board from accessibility snapshot (chess)
- **Agenda**: Only user events can change the stack; each paused goal owns its progress
- **Lens Flow**: Dive Lens agent resolver (ShowMe / AssistMe / DoIt)
- **Numbers**: Zero-LLM "Show numbers" / "Click number 7" voice command engine
- **Shapes**: Translate geometric strokes into editable native elements
- **Sandbox**: Out-of-process test window for deterministic testing

#### UIA Engine
- **Engine**: UIA DOM extractor, live browser tab discovery/switching, Chromium/Electron accessibility wake-up, bounded modal-safe pattern executor
- **Watcher**: Live event watcher (focus, foreground, DOM changes)
- **Types**: UiNode, UiSnapshot, UiAction, UiLayer, Rect, WindowInfo, BrowserTab
- **Helper**: Out-of-process UIA helper bound to a supervisor job
- **Chromium**: Chromium/Electron accessibility wake-up
- **Ax** (macOS): macOS Accessibility (AXUIElement)

#### Cursor/Input
- **Input**: Mouse click, drag, scroll, keyboard shortcuts, text typing, cursor animation
- **Screenshot**: GDI capture, region snippets, Set-of-Mark badges
- **Clipboard**: Read/write text, files, images
- **Apps**: App catalog, installed app discovery
- **Lens**: Dive Lens (point/circle/box/arrow/multiselect gestures)
- **Overlay**: Cursor animator, click-through annotations
- **Panel**: macOS panel (main thread)
- **Som**: Set-of-Mark numbered badges
- **Annotate**: Screen annotations (boxes, circles, arrows, labels)
- **Cv Watch**: Computer vision loop (96×54 pixels, brightness, Sobel edges, 48 tiles)
- **Typography**: Text rendering

#### Providers
- **ACP**: Antigravity (`agy acp`), OpenCode (`opencode acp`), Cursor, Kiro
- **BYOK**: OpenAI, Anthropic, Gemini API keys
- **Claude Stream**: Claude Code (`claude -p --input-format stream-json --output-format stream-json`)
- **Codex App**: Codex (`codex app-server`)
- **Discovery**: BYOS CLI discovery, model probing
- **Readiness**: Scoped readiness cache
- **Stream Parser**: Balanced-brace JSON decision parser, streamed action execution

#### Voice
- **Capture**: WASAPI microphone capture via `cpal`
- **Corrector**: Context-aware speech corrector
- **Ffi**: transcribe.cpp (Moonshine Medium, GigaAM v4)
- **Resampler**: 16 kHz resampler
- **Ring**: Audio ring buffer
- **Silero**: Silero VAD (voice activity detection)
- **Speaker**: Speaker verification
- **Speech Out**: TTS feedback
- **Steerer**: Live steering (roughly every three words)
- **Vad**: Simple VAD

#### UI
- **Notch**: Dynamic Notch overlay (compact/detailed modes)
- **Companion**: Full Companion Observability App (timeline, models, tests)
- **Tray**: System tray (open, quit)
- **Hotkey**: Global hotkey (Alt+Shift+Space)
- **MCP**: MCP server (stdio, Streamable HTTP)
- **Install**: Windows installer, macOS DMG
- **Updates**: GitHub releases, Ed25519 signing
- **Package**: Windows installer, macOS DMG

## Roadmap

### Phase 1: Core Agent Loop (Current)
- [x] Config, ProviderKind, Effort
- [x] Action, plan parser, Backend trait, MockBackend
- [x] execute_plan with safety guard
- [x] CLI binary (run, version)

### Phase 2: Desktop Control
- [x] UIA types (Rect, WindowInfo, UiNode, UiSnapshot, UiAction, UiLayer, BrowserTab, TargetVerification, verify_live_target)
- [x] UIA engine (Windows UI Automation extraction)
- [x] Cursor/input (mouse, keyboard, GDI screenshots)
- [x] Live `DesktopBackend` + CLI `run --live`, `snapshot`, `windows`, `screenshot`
- [x] Providers (ACP, BYOK, Claude, Codex, discovery, readiness, stream parser)
- [x] Sandbox (out-of-process test window)

### Phase 3: Agent Loop
- [x] Harness, controller, executor, gate, verify, settle, prepare
- [x] Prompt, model_profile, task_record, numbers
- [x] Plan guard, local shortcuts, search, tictactoe, bot, agenda, lens_flow, shapes

### Phase 4: Voice
- [x] Capture, corrector, ffi, resampler, ring, silero, speaker, speech_out, steerer, vad

### Phase 5: UI
- [x] Notch, companion app, tray, hotkey
- [x] MCP server
- [x] Install, updates, package

### Phase 6: Cross-Platform
- [x] macOS support (AXUIElement, Screen Recording, menu bar tray)
- [x] Linux support (AT-SPI2, X11/Wayland)

## Safety & Security

- **Consequential-action authorization**: Send, Post, Buy, Delete require explicit user confirmation
- **Cancel-generation fencing**: Late responses from old generations can NEVER act
- **Deduplication**: Streamed actions are NEVER replayed on final echo
- **Provider readiness gating**: Unknown/failed readiness holds desktop actions
- **Navigation invalidation barrier**: Element IDs from before navigation cannot dispatch until DOM refreshes
- **Window & target-identity binding checks**: Actions are bound to specific windows/entities
- **Zero-auto-retry protection**: Consequential actions are never retried automatically
- **Protected controls**: Password/credential controls are marked `Protected` and never reach the prompt

## Performance Targets

- **Warm turn latency**: < 3.5s (Gemini Helium Low)
- **Cold end-to-end**: < 9s (including CLI boot)
- **Stop to cancel acknowledgement**: < 50ms
- **Stable local intent to dispatch**: < 100ms
- **Complete streamed action to dispatch**: < 30ms
- **Relevant screen event to eligible next action**: < 100ms
- **Stale / duplicate / unauthorized actions**: 0

## License

MIT
