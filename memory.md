# MouseBot — Deployment Memory

Project memory for the GitHub deployment setup. Update this as the deployment matures.

## Repo metadata

| Field | Value |
|-------|-------|
| Project | MouseBot (`mousebot-core` + `mousebot-agent` + `mousebot-app` crates) |
| Repository | `allindiacoderlife/MouseBot` |
| Local root | `D:\PROGRAMMING\RUST\MouseBot` |
| License | MIT |
| Workspace version | 0.1.0 |
| Toolchain | Rust 1.99.1 (pinned, see `rust-toolchain.toml`) |

## Status (as of 2026-12-28)

- **Git repository: initialized.** 3 commits on `main`:
  - `15d9972` — init: project setup
  - `ec8dd94` — add mousebot-agent crate and update docs
  - `81524ff` — add mousebot-agent crate with action, backend, executor, and plan modules
- **Remote:** `origin` → `https://github.com/allindiacoderlife/MouseBot.git`
- **GitHub repository:** created and pushable (pushed 2 commits after the audit, but still behind local `main` by 2).
- **CI workflow: written** at `.github/workflows/ci.yml` (fmt → clippy → build → test), **NOT** including a docs-check step (dropped along the way — needs re-adding).
- **Releases / packaging: NOT set up.** No release workflow.

## Crates (done and tested)

### `mousebot-core`
- `VERSION`, `PRODUCT_NAME`, `TAGLINE` constants
- `Effort` (`Low | Medium | High`) + `ProviderKind` (Codex, Claude, Antigravity, OpenCode, Cursor, Grok, Kiro, Pi, OpenAI-compatible, Anthropic, Gemini)
- `Config` — serde-backed, with `from_file`/`save_to` round-trip, missing-field defaults, and `validate()` (model required, `max_steps >= 1`)
- `ConfigError` (Read/Write/Parse/Invalid)
- `init_tracing()` — idempotent tracing-subscriber setup with `mousebot=info` default filter

### `mousebot-agent`
- `Action` — Click / Type / Key / Scroll / Open / Verify / Done (serde kind-tagged)
- `plan::parse_plan` — lenient JSON parsing (bare array, `{"actions": [...]}` envelope, single action) with balanced-brace extraction so surrounding prose doesn't break it
- `Backend` trait + `MockBackend` (records executed actions, configurable verify results, configurable error)
- `executor::execute_plan` — fail-fast deterministic runner with `SafetyPolicy` (refuse consequential actions, step limit) and a `ExecutionReport` summary
- `smoke` binary — headless CLI: parse a plan and run it against the mock backend

### `mousebot-app` (new)
- `mousebot` CLI binary (`src/main.rs`)
- Subcommands: `run <plan-json> [--config <path>]`, `version`
- Headless sandbox runner: parses a plan, loads + validates a `Config`, executes against the mock backend, prints a report
- Exits 2 on parse/usage/config errors, 1 on guard/action failures, 0 on success

## Local verification (passed locally, 2026-12-28)

- `cargo test --workspace --locked` → **35 passed**, 0 failed
- `cargo fmt --all -- --check` → clean
- `cargo clippy --workspace --locked -- -D warnings` → clean
- `cargo run -p mousebot-app -- version` → works
- `cargo run -p mousebot-app -- run '\[{...}\]'` → works
- `cargo run -p mousebot-app -- run '\[{...}\]' --config /tmp/config-test.json` → loads + validates config
- `cargo run -p mousebot-app -- run '\[{...}\]'` with consequential action → exits 1 (guard refuses)
- `cargo run -q -p mousebot-app -- run 'not json at all'` → exits 2

## Files changed in the setup pass

### `.gitignore`
Added `target/` (94 MB of local build artifacts were previously commit-able). Kept `docs/` and `artifacts/`. `.env`, `config.local.json`, `*.pdb`, `*.log` were already covered.

### `rust-toolchain.toml`
Added `components = ["rustfmt", "clippy"]` alongside `profile = "minimal"`. The minimal profile alone caused `cargo fmt`/`cargo clippy` to fail locally AND in CI (both are required by the workflow but silently absent).

### `.github/workflows/ci.yml`
Rewritten from a bare build+test to:
1. `actions/checkout@v4`
2. `dtolnay/rust-toolchain@master` — pin `1.99.1` + `rustfmt`/`clippy` components
3. `Swatinem/rust-cache@v2` — cache cargo artifacts
4. `cargo fmt --all -- --check`
5. `cargo clippy --workspace --locked -- -D warnings`
6. `cargo build --workspace --locked`
7. `cargo test --workspace --locked`

NOTE: A docs-check step (`cargo doc` with `RUSTDOCFLAGS="-D warnings"`) was added during the session but was NOT preserved in the committed file — needs re-adding.

Preserved: `permissions: contents: read`, `concurrency` group with cancel-in-progress, `persist-credentials: false`, triggers on push/PR to `main`, `workflow_dispatch`.

## Known gaps / what's still needed (blocked on you)

1. **Commit the untracked work.** `crates/mousebot-app/`, modified `Cargo.toml`, `Cargo.lock`, `crates/mousebot-core/Cargo.toml`, `crates/mousebot-core/src/lib.rs` are in the working tree. User said they commit manually.
2. **Push to origin.** `main` is 2 commits ahead of `origin/main`.
3. **Re-add docs-check step** to the CI workflow (fmt → clippy → build → doc check → test).
4. **Verify the CI run** actually triggers and passes on the GitHub repo.
5. **Optional:** a release workflow (`release.yml`) to build `--release` and attach artifacts / GitHub Releases.
6. **Optional:** add a coverage step once the crate surface grows.

## Next build step (the "make your own" roadmap)

Step 2 — a real `mousebot-agent` backend + validation harness (sandboxed, no desktop required):
- `MockBackend` is the foundation; add a deterministic replay/replay-gate suite mirroring the reference `arena` pattern (`arena --trials N`)
- `mousebot-agent` stays provider-agnostic; a `mousebot-providers` crate comes later

Step 3 — desktop control (needs a live Windows desktop; do NOT pretend this is done headlessly):
- `mousebot-uia` (UIA extraction), `mousebot-cursor` (input/screenshots), `mousebot-app` (notch/tray/hotkey)
- Windows installer packaging + a `release.yml`

## How to run the local checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
cargo run -q -p mousebot-app -- version
cargo run -q -p mousebot-app -- run '[{"kind":"click","target":"Submit"},{"kind":"done"}]'
```
