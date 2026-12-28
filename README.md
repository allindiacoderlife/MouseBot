# MouseBot

**Ultra-fast pure-Rust desktop automation agent.**

Status: **in active build**. The workspace skeleton is up; crates are being added one by one.

## Workspace

| Crate | Purpose |
| --- | --- |
| `mousebot-core` | Shared vocabulary: version metadata, `Config` (provider, model, effort, safety), `ProviderKind`, `Effort`, tracing setup. |
| `mousebot-agent` | Model-facing layer: `Action`, `plan` parser, `Backend` trait with an in-memory `MockBackend`, and a deterministic `execute_plan` with fail-fast semantics and a safety guard. |

## Quick start

```bash
cargo build --workspace --locked
cargo test --workspace --locked
```

A headless smoke test parses a plan and runs it against the mock backend:

```bash
cargo run -q -p mousebot-agent --bin smoke -- '[{"kind":"click","target":"Submit"},{"kind":"done"}]'
```

## License

MIT — see [LICENSE](LICENSE).
