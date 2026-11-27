use std::path::PathBuf;

use weirdnet_media::MediaError;
use weirdnet_media::audio::{self, AudioFormat, Extract};
use weirdnet_media::ffmpeg::{Binaries, Exec, FakeMedia, FakeRunner, Input, Job, Limits, PrivateDir, Runner, Tool};
use weirdnet_media::pcm::{decode_wav, encode_wav, tone};
use weirdnet_media::probe::{self, parse_ffprobe};
use weirdnet_media::video::{
    self, ClipFormat, ClipRequest, FakeSource, FfmpegSource, FrameRequest, FrameSource, Marks, Mode, fit, label, parse_keyframes, parse_scenes,
    plan_frames,
};

fn mp4() -> Input {
    Input::bytes(b"not really an mp4".to_vec())
}

#[test]
fn jobs_refuse_urls_protocols_and_extra_inputs() {
    let l = Limits::default();
    let ok = Job::ffmpeg(mp4()).args(["-f", "wav", "pipe:1"]);
    assert!(ok.validate(&l).is_ok());
    let cases = [
        Job::ffmpeg(mp4()).args(["-i", "other.mp4", "-f", "wav", "pipe:1"]),
        Job::ffmpeg(mp4()).args(["-f", "wav", "http://example.com/x"]),
        Job::ffmpeg(mp4()).args(["-f", "wav", "out.wav"]),
        Job::ffmpeg(mp4()).args(["-vf", "movie=concat:a|b", "-f", "wav", "pipe:1"]).before_input(["-f", "concat"]),
        Job::ffmpeg(mp4()).before_input(["-f", "hls"]).args(["-f", "wav", "pipe:1"]),
        Job::ffmpeg(mp4()).args(["-protocol_whitelist", "file,http", "-f", "wav", "pipe:1"]),
        Job::ffmpeg(mp4()).args(["-filter_script", "x", "-f", "wav", "pipe:1"]),
        Job::ffmpeg(mp4()).args(["-f", "null", "pipe:2"]),
        Job::ffmpeg(mp4()).args(["-f", "wav", "-"]),
        Job::ffmpeg(Input::file("https://example.com/a.mp4")).args(["-f", "wav", "pipe:1"]),
        Job::ffprobe(mp4()).args(["-of", "json", "file:/etc/passwd"]),
        Job::ffprobe(mp4()).args(["-show_format", "subfile:,,start,0,end,0,,:x"]),
    ];
    for job in cases {
        assert!(matches!(job.validate(&l), Err(MediaError::Refused(_))), "{job:?}");
        assert!(FakeRunner::with_media(FakeMedia::video(1000, true)).exec(&job).is_err());
    }
    assert!(Job::ffmpeg(mp4()).args(["-f", "null", "-"]).validate(&l).is_ok());
    assert!(Job::ffmpeg(mp4()).before_input(["-f", "wav"]).args(["-f", "wav", "pipe:1"]).validate(&l).is_ok());
}

#[test]
fn runner_command_line_is_hardened() {
    let dir = PrivateDir::new().unwrap();
    let file = dir.write("clip.mp4", b"x").unwrap();
    let runner = Runner::new(Binaries::new("/opt/ff/ffmpeg", "/opt/ff/ffprobe"));
    let job = Job::ffmpeg(Input::file(&file)).before_input(["-ss", "1.000"]).args(["-f", "wav", "pipe:1"]);
    let (prog, args) = runner.command_line(&job).unwrap();
    assert_eq!(prog, PathBuf::from("/opt/ff/ffmpeg"));
    let args: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(&args[..4], ["-nostdin", "-hide_banner", "-loglevel", "error"]);
    let at = |s: &str| args.iter().position(|a| a == s).unwrap();
    assert_eq!(args[at("-protocol_whitelist") + 1], "file,pipe");
    assert!(args[at("-format_whitelist") + 1].split(',').all(|f| !["concat", "hls", "lavfi", "image2"].contains(&f)));
    assert!(at("-ss") < at("-i"));
    assert!(args[at("-i") + 1].starts_with("file:"));
    assert_eq!(args.last().unwrap(), "pipe:1");
    let probe = Job::ffprobe(Input::bytes(vec![1, 2, 3])).args(["-of", "json"]);
    let (prog, args) = runner.command_line(&probe).unwrap();
    assert_eq!(prog, PathBuf::from("/opt/ff/ffprobe"));
    assert_eq!(args.last().unwrap(), "pipe:0");
    assert!(!args.iter().any(|a| a == "-nostdin"));
    // Directories, missing files and oversized inputs are refused before anything runs.
    assert!(runner.command_line(&Job::ffmpeg(Input::file(dir.path())).args(["-f", "wav", "pipe:1"])).is_err());
    assert!(runner.command_line(&Job::ffmpeg(Input::file(dir.path().join("nope"))).args(["-f", "wav", "pipe:1"])).is_err());
    let small = runner.clone().with_limits(Limits::default().with_max_input_bytes(2));
    assert!(matches!(small.command_line(&Job::ffmpeg(Input::bytes(vec![0; 3])).args(["-f", "wav", "pipe:1"])), Err(MediaError::Limit(_))));
}

#[test]
fn missing_ffmpeg_is_unavailable() {
    let runner = Runner::new(Binaries::new("/nonexistent/ffmpeg", "/nonexistent/ffprobe"));
    let err = runner.exec(&Job::ffmpeg(Input::bytes(vec![0; 4])).args(["-f", "wav", "pipe:1"])).unwrap_err();
    assert!(matches!(err, MediaError::Unavailable(_)), "{err}");
    assert!(Binaries::locate_from(None, None, Some(std::ffi::OsStr::new(""))).is_none());
    if let Err(e) = Runner::locate(Some("WEIRDNET_MEDIA_TEST_UNSET_VAR")) {
        assert!(e.to_string().contains("WEIRDNET_MEDIA_TEST_UNSET_VAR"), "{e}");
    }
}

#[test]
fn private_dir_is_removed_and_private() {
    let path;
    {
        let d = PrivateDir::new().unwrap();
        path = d.path().to_path_buf();
        d.write("a.wav", b"RIFF").unwrap();
        assert!(d.write("../escape", b"x").is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o700);
        }
    }
    assert!(!path.exists());
}

#[test]
fn probe_parsing() {
    let info = parse_ffprobe(FakeMedia::video(12_345, true).ffprobe_json().as_bytes()).unwrap();
    assert_eq!(info.duration_ms, Some(12_345));
    let v = info.video.unwrap();
    assert_eq!((v.width, v.height, v.fps), (1920, 1080, Some(30.0)));
    assert!(info.audio.is_some());
    for refused in ["hls", "concat", "image2", "png_pipe", "lavfi"] {
        let json = format!(r#"{{"format":{{"format_name":"{refused}"}},"streams":[{{"codec_type":"video","width":2,"height":2}}]}}"#);
        assert!(matches!(parse_ffprobe(json.as_bytes()), Err(MediaError::Refused(_))), "{refused}");
    }
    // Cover art is not a video track.
    let art = r#"{"format":{"format_name":"mp3","duration":"3.5"},"streams":[{"codec_type":"audio","codec_name":"mp3"},{"codec_type":"video","width":500,"height":500,"disposition":{"attached_pic":1}}]}"#;
    let info = parse_ffprobe(art.as_bytes()).unwrap();
    assert!(info.video.is_none());
    assert_eq!(info.duration_ms, Some(3500));
    assert!(parse_ffprobe(b"{}").is_err());
    assert!(parse_ffprobe(b"garbage").is_err());
    assert!(parse_ffprobe(br#"{"format":{"format_name":"mp3"},"streams":[]}"#).is_err());
}

#[test]
fn wav_is_probed_in_rust_and_others_through_ffprobe() {
    let fake = FakeRunner::with_media(FakeMedia::audio("mp3", 4_000));
    let wav = Input::bytes(encode_wav(&tone(22_050, 440.0, 1_500, 0.3)));
    let info = probe::probe(&fake, &wav).unwrap();
    assert_eq!((info.format.as_str(), info.duration_ms), ("wav", Some(1_500)));
    assert!(fake.calls().is_empty(), "no child for a WAV");
    let info = probe::probe(&fake, &Input::bytes(b"ID3....".to_vec())).unwrap();
    assert_eq!((info.format.as_str(), info.duration_ms), ("mp3", Some(4_000)));
    assert_eq!(fake.calls()[0].tool, Tool::Ffprobe);
}

#[test]
fn normalize_and_extract_through_the_runner() {
    let fake = FakeRunner::with_media(FakeMedia::audio("ogg", 2_500));
    // WAV: in Rust.
    let wav = Input::bytes(encode_wav(&tone(48_000, 440.0, 1_000, 0.3)));
    let p = audio::normalize_pcm(&fake, &wav, 60_000).unwrap();
    assert_eq!((p.sample_rate, p.channels, p.duration_ms()), (16_000, 1, 1_000));
    assert!(fake.calls().is_empty());
    assert!(audio::normalize_pcm(&fake, &wav, 500).is_err(), "over the length limit");
    // Anything else: ffmpeg to 16 kHz mono WAV, first audio stream, no video.
    let out = audio::normalize(&fake, &Input::bytes(b"OggS....".to_vec()), 60_000).unwrap();
    let back = decode_wav(&out).unwrap();
    assert_eq!((back.sample_rate, back.channels, back.duration_ms()), (16_000, 1, 2_500));
    let job = &fake.calls()[0];
    for a in ["-vn", "0:a:0", "pcm_s16le", "16000", "pipe:1"] {
        assert!(job.has_arg(a), "{a} in {job:?}");
    }
    assert_eq!(job.arg_value("-ac"), Some("1"));
    // A range from a video's soundtrack, bounded output.
    let vid = FakeRunner::with_media(FakeMedia::video(60_000, true));
    let out = audio::extract(&vid, &mp4(), &Extract::transcribe(600_000).range(5_000, 2_000)).unwrap();
    assert_eq!(decode_wav(&out).unwrap().duration_ms(), 2_000);
    let job = &vid.calls()[0];
    assert_eq!((job.arg_value("-ss"), job.arg_value("-t")), (Some("5.000"), Some("2.000")));
    assert!(job.max_output.unwrap() >= 44 + 64_000 && job.max_output.unwrap() < 80_000);
    // No sound: the failure surfaces.
    let silent = FakeRunner::with_media(FakeMedia::video(1_000, false));
    assert!(audio::extract(&silent, &mp4(), &Extract::transcribe(1_000)).is_err());
}

#[test]
fn encode_formats() {
    let fake = FakeRunner::with_media(FakeMedia::audio("wav", 0));
    let p = tone(24_000, 440.0, 200, 0.3);
    assert_eq!(audio::encode(&fake, &p, AudioFormat::Wav, 1 << 20).unwrap(), encode_wav(&p));
    assert!(audio::encode(&fake, &p, AudioFormat::Wav, 10).is_err());
    for (f, muxer) in [(AudioFormat::Mp3, "mp3"), (AudioFormat::Opus, "ogg"), (AudioFormat::Flac, "flac")] {
        let out = audio::encode(&fake, &p, f, 1 << 20).unwrap();
        assert!(String::from_utf8_lossy(&out).starts_with(&format!("FAKE {muxer}")));
    }
    let calls = fake.calls();
    assert_eq!(calls.len(), 3);
    assert!(calls.iter().all(|j| matches!(j.input, Input::Bytes(_)) && j.before_input == ["-f", "wav"]));
    assert_eq!(AudioFormat::from_name("OGG"), Some(AudioFormat::Opus));
    assert_eq!(AudioFormat::Mp3.mime(), "audio/mpeg");
}

#[test]
fn frame_planning() {
    assert_eq!(plan_frames(Mode::Uniform, (0, 10_000), 4, &Marks::default()), [1250, 3750, 6250, 8750]);
    assert!(plan_frames(Mode::Uniform, (0, 10_000), 0, &Marks::default()).is_empty());
    let marks = Marks { scenes: vec![(2_000, 0.9), (2_100, 0.95), (7_000, 0.5), (12_000, 1.0)], keyframes: vec![0, 2_000, 4_000, 6_000, 8_000] };
    let scene = plan_frames(Mode::Scene, (0, 10_000), 3, &marks);
    assert_eq!(scene, [0, 2_100, 7_000], "strongest first, deduped within 250 ms, inside the range");
    let hybrid = plan_frames(Mode::Hybrid, (0, 10_000), 4, &marks);
    assert_eq!(hybrid.len(), 4);
    assert!(hybrid.contains(&2_500) && hybrid.contains(&7_500), "uniform backbone {hybrid:?}");
    assert_eq!(plan_frames(Mode::Keyframes, (0, 10_000), 3, &marks), [2_000, 4_000, 8_000]);
    assert_eq!(plan_frames(Mode::Keyframes, (0, 10_000), 5, &marks), [0, 2_000, 4_000, 6_000, 8_000]);
    assert_eq!(plan_frames(Mode::Keyframes, (0, 10_000), 6, &marks).len(), 6, "topped up");
    assert_eq!(plan_frames(Mode::Every { ms: 3_000 }, (1_000, 10_000), 10, &marks), [1_000, 4_000, 7_000]);
    for mode in [Mode::Uniform, Mode::Scene, Mode::Hybrid, Mode::Keyframes, Mode::Every { ms: 100 }] {
        for n in [1, 2, 7, 50] {
            let t = plan_frames(mode, (500, 9_500), n, &marks);
            assert!(t.len() <= n as usize && t.windows(2).all(|w| w[0] < w[1]) && t.iter().all(|x| (500..9_500).contains(x)), "{mode:?} {n}: {t:?}");
        }
    }
}

#[test]
fn fit_label_and_parsers() {
    assert_eq!(fit(1920, 1080, Some(896)), (896, 504));
    assert_eq!(fit(1080, 1920, Some(512)), (288, 512));
    assert_eq!(fit(641, 361, None), (640, 360));
    assert_eq!(fit(100, 50, Some(4096)), (100, 50));
    assert_eq!(label(7_550), "[00:07.5]");
    assert_eq!(label(3_662_000), "[61:02.0]");
    let scenes = parse_scenes("frame:0 pts:1 pts_time:1.5\nlavfi.scene_score=0.42\nframe:1 pts:2 pts_time:3.25\nlavfi.scene_score=0.9\n");
    assert_eq!(scenes, [(1_500, 0.42), (3_250, 0.9)]);
    assert_eq!(parse_keyframes("0.000000,K__\n0.040000,___\n2.002000,K_\nN/A,K__\n"), [0, 2_002]);
}

#[test]
fn frames_from_fake_source_and_fake_runner_agree() {
    let req = FrameRequest::new(4).max_edge(896).mode(Mode::Hybrid);
    let fake = FakeSource::new(20_000, true).with_scenes(vec![(4_000, 0.8), (13_000, 0.6)]);
    let (probe, frames) = video::extract_frames(&fake, &req).unwrap();
    assert_eq!((probe.width, probe.duration_ms), (1920, 20_000));
    assert_eq!(frames.len(), 4);
    assert!(frames.iter().all(|f| f.frame.mime == "image/jpeg" && f.frame.bytes.starts_with(&[0xFF, 0xD8])));
    assert!(String::from_utf8_lossy(&frames[0].frame.bytes[3..]).ends_with("@896x504"));

    let runner = FakeRunner::with_media(FakeMedia::video(20_000, true).with_scenes(vec![(4_000, 0.8), (13_000, 0.6)]));
    let source = FfmpegSource::new(&runner, mp4());
    let (_, frames2) = video::extract_frames(&source, &req).unwrap();
    assert_eq!(frames.iter().map(|f| f.at_ms).collect::<Vec<_>>(), frames2.iter().map(|f| f.at_ms).collect::<Vec<_>>());
    let calls = runner.calls();
    assert_eq!(calls[0].tool, Tool::Ffprobe);
    assert!(calls[1].arg_value("-vf").unwrap().contains("gt(scene,0.3)"));
    let frame_job = &calls[2];
    assert_eq!(frame_job.arg_value("-vf"), Some("scale=896:504"));
    assert_eq!(frame_job.arg_value("-frames:v"), Some("1"));
    assert!(frame_job.has_arg("-an") && frame_job.before_input[0] == "-ss");

    // Keyframes through ffprobe packets.
    let (_, kf) = video::extract_frames(&source, &FrameRequest::new(3).mode(Mode::Keyframes)).unwrap();
    assert_eq!(kf.iter().map(|f| f.at_ms).collect::<Vec<_>>(), [4_000, 10_000, 16_000]);
    // The byte bound.
    assert!(matches!(video::extract_frames(&fake, &FrameRequest::new(10).max_total_bytes(40)), Err(MediaError::Limit(_))));
    // Ranges.
    let (_, ranged) = video::extract_frames(&fake, &FrameRequest::new(2).range(10_000, 12_000)).unwrap();
    assert_eq!(ranged.iter().map(|f| f.at_ms).collect::<Vec<_>>(), [10_500, 11_500]);
    assert!(video::extract_frames(&fake, &FrameRequest::new(2).range(30_000, 40_000)).is_err());
}

#[test]
fn thumbnail_soundtrack_and_clip() {
    let fake = FakeSource::new(60_000, true);
    let t = video::thumbnail(&fake, None, Some(320)).unwrap();
    assert_eq!(t.at_ms, 6_000);
    assert!(String::from_utf8_lossy(&t.frame.bytes).ends_with("@320x180"));
    let wav = video::soundtrack(&fake, Some((1_000, 4_000))).unwrap().unwrap();
    assert_eq!(decode_wav(&wav).unwrap().duration_ms(), 3_000);
    assert_eq!(video::soundtrack(&FakeSource::new(1_000, false), None).unwrap(), None);
    let runner = FakeRunner::with_media(FakeMedia::video(60_000, true));
    let source = FfmpegSource::new(&runner, mp4());
    let wav = source.audio(2_000, 1_500).unwrap();
    assert_eq!(decode_wav(&wav).unwrap().duration_ms(), 1_500);

    let out = video::clip(&runner, &mp4(), &ClipRequest::new(5_000, 10_000, 8 << 20)).unwrap();
    assert!(String::from_utf8_lossy(&out).starts_with("FAKE mp4 ss=5000 t=10000"));
    let job = runner.calls().last().unwrap().clone();
    assert_eq!(job.arg_value("-c"), Some("copy"));
    assert!(job.arg_value("-movflags").unwrap().contains("empty_moov"));
    assert_eq!(job.max_output, Some(8 << 20));
    video::clip(&runner, &mp4(), &ClipRequest::new(0, 1_000, 1 << 20).format(ClipFormat::Webm).without_audio()).unwrap();
    let job = runner.calls().last().unwrap().clone();
    assert!(!job.has_arg("0:a:0?") && job.arg_value("-f") == Some("webm"));
    assert!(video::clip(&runner, &mp4(), &ClipRequest::new(0, 0, 1)).is_err());
    assert!(video::is_video_path(std::path::Path::new("a/B.MKV")) && !video::is_video_path(std::path::Path::new("a.wav")));
}

#[test]
fn fake_runner_rules_and_audio_only_video_probe() {
    let fake = FakeRunner::new().on_ffprobe(FakeMedia::audio("mp3", 1_000).ffprobe_json()).on_arg("-frames:v", vec![0xFF, 0xD8]);
    let source = FfmpegSource::new(&fake, mp4());
    assert!(source.probe().is_err(), "no video stream");
    assert!(source.frame_at(0, 2, 2).is_ok());
    let none = FakeRunner::new();
    assert!(matches!(none.exec(&Job::ffmpeg(mp4()).args(["-f", "wav", "pipe:1"])), Err(MediaError::Unavailable(_))));
}
