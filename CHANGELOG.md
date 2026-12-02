# Changelog

## [Unreleased]

## [0.2.0] - 2026-12-02

### Added

- `waveform`: an immutable `f32` `Waveform` (clones share the samples) with gain, fades, peak and RMS normalise, a peak ceiling, pan, mono and stereo, slicing and `mix`.
- `Waveform::from_pcm` and `to_pcm`, lossless for every `i16`; `from_wav` (8 to 32-bit integer, 32 and 64-bit float) and `to_wav` (16-bit, 24-bit, 32-bit float).
- A dependency on `weirdnet-dsp` 0.1 for the fades and level maths.

## [0.1.0] - 2026-11-27

### Added

- `probe`: WAV headers in pure Rust (`wav_header`, `wav_file`, `WavInfo`); `probe::probe` (WAV in Rust, other containers through ffprobe), `parse_ffprobe`, `MediaInfo`, `VideoStream`, `AudioStream`.
- `pcm`: `Pcm`, `decode_wav`, `encode_wav`, `normalize_wav`, mono mixing, windowed-sinc resampling, `slice_ms`, `rms`, equal-power `crossfade`, `concat` with `Join`, `wav_bytes`, `tone`.
- `vad`: `silence_cuts`, `silence_cuts_with`, `CutConfig`, `frame_rms`, `cuts_from_rms`.
- `transcribe`: `plan`, `plan_with`, `TranscribeLimits`, `Plan`, `Piece`, `prompt_from`, `realign`, `Segment` (with `coarse`), `PieceTranscript`, `Transcript`.
- `speak`: `TextPlan` (paragraph, sentence, clause and word splitting; script turns kept whole), `SpeechText`, `ScriptTurn`, `TextLimits`, `TextPiece`, joins for stitching.
- `subtitles`: `srt`, `vtt`, `srt_time`, `vtt_time`.
- `ffmpeg`: the hardened `Runner` (protocol and demuxer allowlists, no URLs or shell, time, address-space, output and input limits, niceness, a Linux network namespace when allowed), `Job`, `Input`, `Tool`, `Limits`, `Binaries`, the `Exec` trait, `FakeRunner` and `FakeMedia`, `PrivateDir`.
- `audio`: `normalize`, `normalize_pcm`, `extract` with `Extract`, `encode` with `AudioFormat`.
- `video`: `FrameSource`, `FfmpegSource`, `FakeSource`, `VideoProbe`, `plan_frames` with `Mode` and `Marks`, `extract_frames` with `FrameRequest`, `thumbnail`, `soundtrack`, `clip` with `ClipRequest` and `ClipFormat`, `fit`, `label`, `clip_range`, `parse_scenes`, `parse_keyframes`, `is_video_path`.
