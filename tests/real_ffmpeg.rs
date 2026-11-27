//! Runs only where ffmpeg and ffprobe are installed (or `WEIRDNET_MEDIA_FFMPEG` names an ffmpeg
//! binary with ffprobe beside it); elsewhere each test returns early and says so.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use weirdnet_media::MediaError;
use weirdnet_media::audio::{self, AudioFormat, Extract};
use weirdnet_media::ffmpeg::{Binaries, Exec, Input, Job, Limits, PrivateDir, Runner};
use weirdnet_media::pcm::{decode_wav, tone};
use weirdnet_media::probe;
use weirdnet_media::transcribe::{TranscribeLimits, plan};
use weirdnet_media::video::{self, ClipRequest, FfmpegSource, FrameRequest, FrameSource, Mode};

fn runner() -> Option<Runner> {
    match Binaries::locate(Some("WEIRDNET_MEDIA_FFMPEG")) {
        Some(b) => Some(Runner::new(b)),
        None => {
            eprintln!("ffmpeg not installed; skipping");
            None
        }
    }
}

/// A 5 s 320x240 test pattern with a 440 Hz tone, made directly with ffmpeg's lavfi (which the
/// runner itself refuses).
fn make_video(bin: &Binaries, dir: &Path, name: &str, extra: &[&str]) -> Option<PathBuf> {
    let out = dir.join(name);
    let status = Command::new(&bin.ffmpeg)
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y"])
        .args(["-f", "lavfi", "-i", "testsrc=duration=5:size=320x240:rate=25"])
        .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=5"])
        .args(["-shortest", "-g", "25"])
        .args(extra)
        .arg(&out)
        .status()
        .ok()?;
    if status.success() {
        Some(out)
    } else {
        eprintln!("this ffmpeg can't make {name}; skipping that part");
        None
    }
}

#[test]
fn audio_round_trip_through_real_ffmpeg() {
    let Some(r) = runner() else { return };
    let source = tone(44_100, 440.0, 3_000, 0.4);
    let flac = audio::encode(&r, &source, AudioFormat::Flac, 4 << 20).unwrap();
    assert!(flac.starts_with(b"fLaC"));
    let input = Input::bytes(flac.clone());
    let info = probe::probe(&r, &input).unwrap();
    assert_eq!(info.format, "flac");
    let a = info.audio.unwrap();
    assert_eq!((a.sample_rate, a.channels), (Some(44_100), Some(1)));
    // From a pipe and from a file, to 16 kHz mono.
    let p = audio::normalize_pcm(&r, &input, 60_000).unwrap();
    assert_eq!((p.sample_rate, p.channels), (16_000, 1));
    assert!(p.duration_ms().abs_diff(3_000) <= 30, "{}", p.duration_ms());
    let dir = PrivateDir::new().unwrap();
    let path = dir.write("tone.flac", &flac).unwrap();
    let p2 = audio::normalize_pcm(&r, &Input::file(&path), 60_000).unwrap();
    assert_eq!(p2.frames(), p.frames());
    let rms = p.rms(1_600, p.frames() - 1_600);
    assert!((rms - 0.4 / 2f64.sqrt()).abs() < 0.03, "rms {rms}");
    // Optional encoders.
    for f in [AudioFormat::Mp3, AudioFormat::Opus] {
        match audio::encode(&r, &source, f, 4 << 20) {
            Ok(b) => assert!(!b.is_empty()),
            Err(MediaError::Failed { .. }) => eprintln!("{f:?} encoder missing in this ffmpeg"),
            Err(e) => panic!("{f:?}: {e}"),
        }
    }
}

#[test]
fn video_frames_sound_and_clips() {
    let Some(r) = runner() else { return };
    let dir = PrivateDir::new().unwrap();
    let Some(mp4) = make_video(r.binaries(), dir.path(), "pattern.mp4", &["-c:v", "mpeg4", "-c:a", "aac"]) else { return };
    let source = FfmpegSource::new(&r, Input::file(&mp4));
    let probe = source.probe().unwrap();
    assert_eq!((probe.width, probe.height), (320, 240));
    assert!(probe.duration_ms.abs_diff(5_000) < 150, "{}", probe.duration_ms);
    assert!(probe.has_audio);
    assert!(probe.fps.is_some_and(|f| (f - 25.0).abs() < 0.1));

    for mode in [Mode::Uniform, Mode::Scene, Mode::Hybrid, Mode::Keyframes, Mode::Every { ms: 1_000 }] {
        let (_, frames) = video::extract_frames(&source, &FrameRequest::new(3).max_edge(160).mode(mode)).unwrap();
        assert!(!frames.is_empty() && frames.len() <= 3, "{mode:?}");
        for f in &frames {
            assert!(f.frame.bytes.starts_with(&[0xFF, 0xD8]), "{mode:?}");
        }
    }
    let keys = source.keyframes().unwrap();
    assert!(keys.len() >= 4 && keys[0] == 0, "{keys:?}");
    let thumb = video::thumbnail(&source, None, Some(64)).unwrap();
    assert!(thumb.frame.bytes.len() > 100);

    let wav = video::soundtrack(&source, Some((1_000, 3_000))).unwrap().unwrap();
    let pcm = decode_wav(&wav).unwrap();
    assert_eq!((pcm.sample_rate, pcm.channels), (16_000, 1));
    assert!(pcm.duration_ms().abs_diff(2_000) <= 30, "{}", pcm.duration_ms());
    let whole = audio::normalize_pcm(&r, &Input::file(&mp4), 60_000).unwrap();
    assert!(plan(&whole, &TranscribeLimits::new(Some(2), None)).unwrap().pieces.len() >= 3);

    let clip = video::clip(&r, &Input::file(&mp4), &ClipRequest::new(1_000, 2_000, 8 << 20)).unwrap();
    let clip_path = dir.write("clip.mp4", &clip).unwrap();
    let info = probe::probe(&r, &Input::file(&clip_path)).unwrap();
    assert!(info.video.is_some() && info.audio.is_some());
    // A fragmented MP4 in memory opens from the pipe too.
    let info = probe::probe(&r, &Input::bytes(clip)).unwrap();
    assert!(info.video.is_some());

    if let Some(mkv) = make_video(r.binaries(), dir.path(), "pattern.mkv", &["-c:v", "mjpeg", "-c:a", "flac"]) {
        let info = probe::probe(&r, &Input::file(&mkv)).unwrap();
        assert!(info.format.contains("matroska"));
    }
}

#[test]
fn hostile_inputs_fail_closed() {
    let Some(r) = runner() else { return };
    let dir = PrivateDir::new().unwrap();
    let text = dir.write("notes.wav", b"just some text, not audio\n").unwrap();
    assert!(probe::probe(&r, &Input::file(&text)).is_err());
    assert!(audio::normalize_pcm(&r, &Input::file(&text), 10_000).is_err());
    let secret = dir.write("secret.txt", b"secret").unwrap();
    let concat = dir.write("list.wav", format!("ffconcat version 1.0\nfile '{}'\n", secret.display()).as_bytes()).unwrap();
    assert!(probe::probe(&r, &Input::file(&concat)).is_err());
    let hls = dir.write("live.m3u8", b"#EXTM3U\n#EXT-X-TARGETDURATION:10\n#EXTINF:10,\nhttp://192.0.2.1/seg.ts\n#EXT-X-ENDLIST\n").unwrap();
    assert!(probe::probe(&r, &Input::file(&hls)).is_err());
    assert!(audio::normalize_pcm(&r, &Input::file(&hls), 10_000).is_err());
    let sdp = dir.write("stream.mp4", b"v=0\no=- 0 0 IN IP4 192.0.2.1\ns=x\nc=IN IP4 192.0.2.1\nt=0 0\nm=audio 5004 RTP/AVP 0\n").unwrap();
    assert!(probe::probe(&r, &Input::file(&sdp)).is_err());

    // A truncated file: whatever ffmpeg makes of it, nothing hangs or panics.
    let flac = audio::encode(&r, &tone(16_000, 300.0, 2_000, 0.3), AudioFormat::Flac, 4 << 20).unwrap();
    let cut = dir.write("cut.flac", &flac[..flac.len() / 3]).unwrap();
    let _ = audio::normalize_pcm(&r, &Input::file(&cut), 10_000);

    // A long clip with a short output bound: stopped at the bound.
    let long = audio::encode(&r, &tone(16_000, 300.0, 60_000, 0.3), AudioFormat::Flac, 16 << 20).unwrap();
    let err = audio::extract(&r, &Input::bytes(long.clone()), &Extract::transcribe(1_000)).unwrap_err();
    assert!(matches!(err, MediaError::Limit(_)), "{err}");
    // And the time limit.
    let slow = r.clone().with_limits(Limits::default().with_timeout(Duration::from_millis(1)));
    let err = audio::extract(&slow, &Input::bytes(long), &Extract::transcribe(120_000)).unwrap_err();
    assert!(matches!(err, MediaError::Timeout { .. }), "{err}");
    // Failures keep at most 2 KiB of stderr.
    let err = r.exec(&Job::ffmpeg(Input::file(&text)).args(["-f", "wav", "pipe:1"])).unwrap_err();
    if let MediaError::Failed { stderr, .. } = err {
        assert!(stderr.len() <= 2048 + 3);
    }
}
