# Handoff

Running log for [weirdnet-media](https://github.com/WeirdBrains/weirdnet-media), newest first. Shared rules: the collective `AGENTS.md` and this repo's [AGENTS.md](AGENTS.md).

## 2026-11-27: seeded 0.1.0

What changed: the first version of the crate ([`08ce5c4`](https://github.com/WeirdBrains/weirdnet-media/commit/08ce5c4d112a936dfe3577d4651404674caeff60)), extracted for [Ymir](https://github.com/WeirdBrains/ymir) (speech and long-audio transcription) and [Bragi](https://github.com/WeirdBrains/bragi) (video frames), so neither keeps its own copy. Audio: `probe` (WAV headers in Rust, ffprobe otherwise), `pcm` (decode, mono, windowed-sinc resampling to 16 kHz, equal-power crossfade, `concat` with joins, WAV out), `vad::silence_cuts`, `transcribe::plan` / `prompt_from` / `realign`, `speak::TextPlan`, `subtitles` (SRT, WebVTT), `audio` (normalize, extract, encode). Video: `FrameSource`, `FfmpegSource`, `FakeSource`, `plan_frames` (uniform, scene, hybrid, keyframes, intervals), `extract_frames`, `thumbnail`, `soundtrack`, `clip`. Both use the hardened `ffmpeg::Runner` (protocol and demuxer allowlists, no URLs or shell, time, address-space, input and output limits, niceness, a Linux network namespace when allowed) behind the `Exec` trait, with `FakeRunner` / `FakeMedia` for tests. Dependencies: `serde`, `serde_json`, and `libc` on Unix. CI on Linux (with ffmpeg installed), macOS and Windows.

Checks run: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (42 tests: 39 on generated WAV fixtures and `FakeRunner`, 3 against a real ffmpeg, including hostile files: a text file named `.wav`, an `ffconcat` list, an HLS playlist pointing at a URL, an SDP file, a truncated FLAC, an output bound and a time limit), `cargo doc --no-deps` with `-D warnings`, `cargo package --locked`, `weirdnet_release.py validate`.

Not tested: no real model (transcriber or speech engine) on the plans; MP3 and Opus encoding depend on the ffmpeg build (skipped when the encoder is missing); the address-space limit and network namespace are best effort and not asserted; Windows and macOS run the real-ffmpeg tests only if their runners have ffmpeg. The token budget that turns a model's limits into a frame count stays in the apps, since it reads `weirdnet-agent` limits.

What's left and next: release 0.1.0 with `scripts/weirdnet_release.py --first` once CI is green, then add the crate to the [site](https://net.weirdbrains.com).
