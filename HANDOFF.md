# Handoff

Running log for [weirdnet-media](https://github.com/WeirdBrains/weirdnet-media), newest first. Shared rules: the collective `AGENTS.md` and this repo's [AGENTS.md](AGENTS.md).

## 2026-12-02: released 0.2.0

What changed: the `waveform` module below, released as 0.2.0 (a new public module, so a minor bump) with `scripts/weirdnet-release/run`. Release commit [`22d17f7`](https://github.com/WeirdBrains/weirdnet-media/commit/22d17f745e6e1e3efeabdbeb4fb9cd9ff9984f8e), tag [`v0.2.0`](https://github.com/WeirdBrains/weirdnet-media/releases/tag/v0.2.0), on [crates.io](https://crates.io/crates/weirdnet-media/0.2.0) and [docs.rs](https://docs.rs/weirdnet-media/0.2.0).

Checks run: CI on the commit before the release (green on Linux with ffmpeg, macOS and Windows), the release tool's checks (fmt, clippy `-D warnings`, tests, docs), `cargo publish` verification.

Not tested: as in the entry below.

What's left and next: nothing for this release. [weirdnet-audio-plugin](https://github.com/WeirdBrains/weirdnet-audio-plugin) and [weirdnet-audio-engine](https://github.com/WeirdBrains/weirdnet-audio-engine) depend on it.

## 2026-12-02: the `waveform` module

What changed: a new `waveform` module, an immutable `f32` `Waveform` (clones share the samples) with gain, fades, normalise, a peak ceiling, pan, mono and stereo, slicing, `mix`, lossless conversion to and from `Pcm`, and WAV read (8 to 32-bit integer, 32 and 64-bit float) and write (16-bit, 24-bit, 32-bit float). It is additive: `Pcm`, `encode_wav` and `decode_wav` are untouched. It brings one dependency, [weirdnet-dsp](https://github.com/WeirdBrains/weirdnet-dsp) 0.1 (biquads, fades, level maths; no dependencies of its own). The code was written and tested in an app first (the audio crates [weirdnet-audio-plugin](https://github.com/WeirdBrains/weirdnet-audio-plugin) and [weirdnet-audio-engine](https://github.com/WeirdBrains/weirdnet-audio-engine) build on it) and moved here as 42 unit tests plus a doc example.

Checks run: `cargo fmt --check`, `cargo clippy --all-targets -D warnings`, `cargo test` (the 42 new unit tests and the existing suites, including the real-ffmpeg tests), `cargo doc --no-deps` with `-D warnings`. The all-`i16` round trip, the interop with `encode_wav` and `decode_wav` in both directions, and bit-flip and truncation fuzzing of the WAV reader (must never panic) are among the new tests.

Also changed: releasing moved from the Python `scripts/weirdnet_release.py` to the vendored Rust `scripts/weirdnet-release/` (helpers 0.5.1), as the collective rules ask; CI runs its `validate`.

Not tested: the new module on Windows and macOS beyond CI; no listening tests.

What's left and next: release 0.2.0 with `scripts/weirdnet-release/run` once CI is green.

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
