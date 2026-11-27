use weirdnet_media::pcm::{Pcm, concat, tone};
use weirdnet_media::subtitles::{srt, srt_time, vtt, vtt_time};
use weirdnet_media::transcribe::{PieceTranscript, Segment, TranscribeLimits, plan, prompt_from, realign};
use weirdnet_media::vad::{CutConfig, frame_rms, silence_cuts, silence_cuts_with};

/// Speech-like bursts of tone with a 200 ms silence every `gap_every` ms.
fn bursts(total_ms: u64, gap_every: u64) -> (Pcm, Vec<u64>) {
    let mut pieces = Vec::new();
    let mut gaps = Vec::new();
    let mut t = 0;
    while t < total_ms {
        let len = gap_every.min(total_ms - t);
        pieces.push(tone(16_000, 220.0, len.saturating_sub(200), 0.5));
        pieces.push(Pcm::silence(16_000, 1, 200.min(len)));
        gaps.push(t + len.saturating_sub(200));
        t += len;
    }
    (concat(&pieces, &[]).unwrap(), gaps)
}

#[test]
fn rms_frames() {
    let p = concat(&[tone(16_000, 220.0, 300, 0.5), Pcm::silence(16_000, 1, 300)], &[]).unwrap();
    let r = frame_rms(&p, 30);
    assert_eq!(r.len(), 20);
    assert!(r[..10].iter().all(|e| *e > 0.3));
    assert!(r[10..].iter().all(|e| *e == 0.0));
}

#[test]
fn cuts_land_in_silences_and_fit_the_window() {
    let (p, gaps) = bursts(95_000, 7_000);
    let max = 30_000;
    let cuts = silence_cuts(&p, max);
    assert!(!cuts.is_empty());
    let mut prev = 0;
    for c in &cuts {
        assert!(*c > prev && c - prev <= max, "piece {prev}..{c} over {max}");
        assert!(gaps.iter().any(|g| *c >= *g && *c < g + 200), "cut {c} not in a silence");
        // In the last fifth of its window.
        assert!(*c >= prev + max - max / 5);
        prev = *c;
    }
    assert!(p.duration_ms() - prev <= max);
}

#[test]
fn no_cut_when_it_fits_and_hard_cut_without_silence() {
    let p = tone(16_000, 220.0, 10_000, 0.5);
    assert!(silence_cuts(&p, 10_000).is_empty());
    let cuts = silence_cuts_with(&p, 3_000, CutConfig::default().with_search_percent(20));
    assert_eq!(cuts.len(), 3);
    let mut prev = 0;
    for c in cuts {
        assert!(c - prev <= 3_000);
        prev = c;
    }
}

#[test]
fn plan_whole_chunked_and_refused() {
    let (p, _) = bursts(65_000, 5_000);
    // Fits: one piece.
    let whole = plan(&p, &TranscribeLimits::new(Some(120), None)).unwrap();
    assert!(whole.is_whole());
    // Over the window: silence-aware pieces that tile the clip.
    let chunked = plan(&p, &TranscribeLimits::new(Some(30), Some(32 << 20))).unwrap();
    assert!(chunked.pieces.len() >= 3);
    assert_eq!(chunked.pieces[0].start_ms, 0);
    assert_eq!(chunked.pieces.last().unwrap().end_ms, p.duration_ms());
    for w in chunked.pieces.windows(2) {
        assert_eq!(w[0].end_ms, w[1].start_ms, "no gap, no overlap");
    }
    assert!(chunked.pieces.iter().all(|x| x.len_ms() <= 30_000));
    let wav = chunked.piece_wav(&p, 0).unwrap();
    assert_eq!(wav.len() as u64, 44 + chunked.pieces[0].len_ms() * 32);
    // The request limit narrows the window.
    let narrow = plan(&p, &TranscribeLimits::new(Some(60), Some(400_000))).unwrap();
    assert!(narrow.pieces.iter().all(|x| 44 + x.len_ms() * 32 <= 400_000));
    // No audio_max_seconds: whole when it fits the request, else refused naming the setting.
    assert!(plan(&p, &TranscribeLimits::default()).unwrap().is_whole());
    let err = plan(&p, &TranscribeLimits::new(None, Some(1 << 20))).unwrap_err().to_string();
    assert!(err.contains("audio_max_seconds"), "{err}");
    assert!(plan(&p, &TranscribeLimits::new(Some(30), Some(10_000))).is_err());
}

#[test]
fn prompts_are_the_tail_at_a_word() {
    assert_eq!(prompt_from("  short  "), "short");
    let long = "alpha beta gamma delta ".repeat(20);
    let p = prompt_from(&long);
    assert!(p.chars().count() <= 200);
    assert!(long.trim_end().ends_with(&p));
    assert!(["alpha", "beta", "gamma", "delta"].iter().any(|w| p.starts_with(w)), "{p}");
}

#[test]
fn realign_shifts_and_marks_coarse() {
    let (p, _) = bursts(65_000, 5_000);
    let chunked = plan(&p, &TranscribeLimits::new(Some(30), None)).unwrap();
    let n = chunked.pieces.len();
    let mut results = vec![PieceTranscript::new("hello there", vec![Segment::new(0, 1_000, "hello"), Segment::new(1_000, 99_000, "there")])];
    results.push(PieceTranscript::new("general kenobi", vec![]));
    while results.len() < n {
        results.push(PieceTranscript::new("", vec![]));
    }
    let t = realign(&chunked, &results).unwrap();
    assert_eq!(t.text, "hello there general kenobi");
    assert_eq!(t.segments[0], Segment::new(0, 1_000, "hello"));
    assert_eq!(t.segments[1].end_ms, chunked.pieces[0].end_ms, "clamped to its piece");
    let coarse = &t.segments[2];
    assert!(coarse.coarse && t.coarse);
    assert_eq!((coarse.start_ms, coarse.end_ms), (chunked.pieces[1].start_ms, chunked.pieces[1].end_ms));
    assert_eq!(t.segments.len(), 3, "empty pieces add nothing");
    assert!(realign(&chunked, &results[..1]).is_err());
    let json = serde_json::to_string(&t.segments[0]).unwrap();
    assert!(!json.contains("coarse"), "{json}");
}

#[test]
fn subtitles() {
    assert_eq!(srt_time(3_723_456), "01:02:03,456");
    assert_eq!(vtt_time(61_001), "00:01:01.001");
    let segs = vec![
        Segment::new(0, 1500, "Hello <world> & you"),
        Segment::new(1500, 1500, "   "),
        Segment { start_ms: 2000, end_ms: 9000, text: "a --> b\n\nnext".into(), coarse: true },
    ];
    assert_eq!(srt(&segs), "1\n00:00:00,000 --> 00:00:01,500\nHello <world> & you\n\n2\n00:00:02,000 --> 00:00:09,000\na -> b\nnext\n\n");
    let v = vtt(&segs);
    assert!(v.starts_with("WEBVTT\n\n00:00:00.000 --> 00:00:01.500\nHello &lt;world&gt; &amp; you\n\n"), "{v}");
    assert!(v.contains("NOTE coarse"));
    assert!(v.contains("a --&gt; b\nnext"));
}
