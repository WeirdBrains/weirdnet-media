# Handoff

Running log for [weirdnet-media](https://github.com/WeirdBrains/weirdnet-media), newest first. Shared rules: the collective `AGENTS.md` and this repo's [AGENTS.md](AGENTS.md).

## 2026-11-29: release with the Rust weirdnet-release (helpers 0.5.0)

- What changed: Releases now go through the Rust `weirdnet-release` from weirdnet-project-helpers 0.5.0. The crate source is vendored in `scripts/weirdnet-release/` with `weirdnet-vendor` and run with `scripts/weirdnet-release/run`. The Python `scripts/weirdnet_release.py` is gone, and `release.toml` pins `helpers = "0.5.0"`. Docs, comments and any CI now name the new command.
- Commits: this change (see `git log`).
- Checks: Before and after, run offline on the branch (no hooks, no crates.io): `validate` was identical (exit 0) and `--dry-run` was identical (exit 0) against the old Python script. `weirdnet-vendor --check` passes. `cargo metadata` shows the same workspace members, and Cargo.lock is untouched. CI's validate step now runs scripts/weirdnet-release/run in the job that already sets up the Rust toolchain.
- Not tested: CI on GitHub (not pushed yet), a real release.
- Left: nothing for the release tool.
- Next: push when Michael approves.

## 2026-11-27: released 0.1.0

What changed: a Windows clippy fix (no unused `mut` in `PrivateDir`, [`a4f9b8a`](https://github.com/WeirdBrains/weirdnet-media/commit/a4f9b8a918b2216b760ceea8e5274d88593a7113)), then the first release with `scripts/weirdnet_release.py --first`. Release commit [`6c02d8a`](https://github.com/WeirdBrains/weirdnet-media/commit/6c02d8ac81fea323c864758f4592e42e94e48a09), tag [`v0.1.0`](https://github.com/WeirdBrains/weirdnet-media/releases/tag/v0.1.0), on [crates.io](https://crates.io/crates/weirdnet-media/0.1.0) and [docs.rs](https://docs.rs/weirdnet-media/0.1.0). The [site page](https://net.weirdbrains.com/crates/media) was added in [weirdnet-site `0bf1026`](https://github.com/WeirdBrains/weirdnet-site/commit/0bf10265d4bef99831aadc3cee4d1e9266e5b236).

Checks run: CI on [`a4f9b8a`](https://github.com/WeirdBrains/weirdnet-media/commit/a4f9b8a918b2216b760ceea8e5274d88593a7113) (green on Linux with ffmpeg, macOS and Windows), the release script's checks (fmt, clippy `-D warnings`, tests, docs), `cargo publish` verification, the site's example built and run against 0.1.0 from crates.io.

Not tested: as in the seed entry (no real transcriber or speech model; MP3/Opus depend on the ffmpeg build; the address-space limit and network namespace are best effort).

What's left and next: nothing for this release. Apps can move their own copies (the video sampler, interim media helpers) onto this crate.

## 2026-11-27: seeded 0.1.0

What changed: the first version of the crate ([`08ce5c4`](https://github.com/WeirdBrains/weirdnet-media/commit/08ce5c4d112a936dfe3577d4651404674caeff60)), extracted for [Ymir](https://github.com/WeirdBrains/ymir) (speech and long-audio transcription) and [Bragi](https://github.com/WeirdBrains/bragi) (video frames), so neither keeps its own copy. Audio: `probe` (WAV headers in Rust, ffprobe otherwise), `pcm` (decode, mono, windowed-sinc resampling to 16 kHz, equal-power crossfade, `concat` with joins, WAV out), `vad::silence_cuts`, `transcribe::plan` / `prompt_from` / `realign`, `speak::TextPlan`, `subtitles` (SRT, WebVTT), `audio` (normalize, extract, encode). Video: `FrameSource`, `FfmpegSource`, `FakeSource`, `plan_frames` (uniform, scene, hybrid, keyframes, intervals), `extract_frames`, `thumbnail`, `soundtrack`, `clip`. Both use the hardened `ffmpeg::Runner` (protocol and demuxer allowlists, no URLs or shell, time, address-space, input and output limits, niceness, a Linux network namespace when allowed) behind the `Exec` trait, with `FakeRunner` / `FakeMedia` for tests. Dependencies: `serde`, `serde_json`, and `libc` on Unix. CI on Linux (with ffmpeg installed), macOS and Windows.

Checks run: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (42 tests: 39 on generated WAV fixtures and `FakeRunner`, 3 against a real ffmpeg, including hostile files: a text file named `.wav`, an `ffconcat` list, an HLS playlist pointing at a URL, an SDP file, a truncated FLAC, an output bound and a time limit), `cargo doc --no-deps` with `-D warnings`, `cargo package --locked`, `weirdnet_release.py validate`.

Not tested: no real model (transcriber or speech engine) on the plans; MP3 and Opus encoding depend on the ffmpeg build (skipped when the encoder is missing); the address-space limit and network namespace are best effort and not asserted; Windows and macOS run the real-ffmpeg tests only if their runners have ffmpeg. The token budget that turns a model's limits into a frame count stays in the apps, since it reads `weirdnet-agent` limits.

What's left and next: release 0.1.0 with `scripts/weirdnet_release.py --first` once CI is green, then add the crate to the [site](https://net.weirdbrains.com).
