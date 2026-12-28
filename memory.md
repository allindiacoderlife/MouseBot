# MouseBot — Deployment Memory

Project memory for the GitHub deployment setup. Update this as the deployment matures.

## Repo metadata

| Field | Value |
|-------|-------|
| Project | MouseBot (`mousebot-core` crate) |
| Repository | `allindiacoderlife/MouseBot` |
| Local root | `D:\PROGRAMMING\RUST\MouseBot` |
| License | MIT |
| Workspace version | 0.1.0 |
| Toolchain | Rust 1.99.1 (pinned, see `rust-toolchain.toml`) |

## Status (as of 2026-12-28)

- **Git repository: NOT initialized.** `git init` was never run. No commits, no remote. (A temporary `git init` was created during the setup audit and then removed — the directory is as-found.)
- **GitHub repository: NOT created.** `gh api repos/allindiacoderlife/MouseBot` → 404. The `repository` field in `Cargo.toml` points at a repo that does not exist yet.
- **CI workflow: written** at `.github/workflows/ci.yml` (fmt → clippy → build → test), but has **never executed** because there is no remote/repo.
- **Releases / packaging: NOT set up.** No release workflow.

## Local verification (passed locally, 2026-12-28)

- `cargo build --workspace --locked` → Finished
- `cargo test --workspace --locked` → 2 passed, 0 failed
- `cargo fmt --all -- --check` → clean
- `cargo clippy --workspace --locked -- -D warnings` → clean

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

Preserved: `permissions: contents: read`, `concurrency` group with cancel-in-progress, `persist-credentials: false`, triggers on push/PR to `main`, `workflow_dispatch`.

## Known gaps / what's still needed (blocked on you)

1. **Initialize + commit the repo.** `git init && git add -A && git commit` — needs your review before anything is pushed.
2. **Create the GitHub repo.** `gh repo create allindiacoderlife/MouseBot ...` — decided visibility (public/private) first.
3. **Wire the remote** and push.
4. **Verify the CI run** actually triggers and passes on the GitHub repo.
5. **Optional:** a release workflow (`release.yml`) to build `--release` and attach artifacts / GitHub Releases.
6. **Optional:** add `cargo doc`/link check and a coverage step once the crate surface grows.

## How to run the local checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
```
