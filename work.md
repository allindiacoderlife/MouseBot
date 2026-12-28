# Work plan — what I'm doing now

Project: MouseBot (the real, own version of the reference in `docs/`).

State (verified just now):
- `mousebot-core`: enriched with `Config` (provider, model, effort, max_steps, headless, safety_guard_on), `ConfigError`, `init_tracing`, `Effort`, `ProviderKind`. 11 tests pass.
- `mousebot-agent`: `Action`, `plan` parser, `Backend`/`MockBackend`, `execute_plan` with safety guard. 24 tests pass.
- `mousebot-app`: new `mousebot` CLI binary (`run`, `version`), headless sandbox runner. Compiles and runs.

## Verified just now (all green)
- `cargo test --workspace --locked` → 35 passed
- `cargo fmt --all -- --check` → clean
- `cargo clippy --workspace --locked -- -D warnings` → clean
- `cargo run -p mousebot-app -- version` → works
- `cargo run -p mousebot-app -- run '[...]'` → works

## Steps

1. **Commit** — the work above is untracked/modified. User said they commit manually, so I won't commit unless asked.
2. **Push** — only when user asks (not outward-facing by default).
3. **Optional next build step** — add a `smoke` plan-validation harness (or a config file for the app).

## Commands (run each once, in order, and check output before moving on)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo test --workspace --locked
cargo run -q -p mousebot-app -- version
cargo run -q -p mousebot-app -- run '[{"kind":"click","target":"Submit"},{"kind":"done"}]'
```
