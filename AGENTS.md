# weirdnet-media agents

The collective `AGENTS.md` in `WeirdBrains/weirdnet-agents` is mandatory and wins on conflict.

- No app-specific types or names. Apps implement the traits (`Exec`, `FrameSource`).
- Never weaken the runner's hardening (allowlists, no URLs, no shell, limits) without a matching hostile-input test.
- Build outside the source checkout, with `CARGO_TARGET_DIR` on a scratch disk; clean targets afterwards.
