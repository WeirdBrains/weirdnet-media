# Changelog

## [Unreleased]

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
