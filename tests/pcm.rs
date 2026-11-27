use weirdnet_media::pcm::{self, Join, Pcm, TRANSCRIBE_RATE, concat, crossfade, decode_wav, encode_wav, normalize_wav, tone};
use weirdnet_media::probe::{SampleFormat, wav_header};

fn wav_with(format_tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8], extra_chunk: bool, data_size: Option<u32>) -> Vec<u8> {
    let mut out = b"RIFF\0\0\0\0WAVE".to_vec();
    if extra_chunk {
        out.extend_from_slice(b"LIST");
        out.extend_from_slice(&5u32.to_le_bytes());
        out.extend_from_slice(b"abcde\0"); // odd size, padded
    }
    let align = channels * bits / 8;
    if format_tag == 0xFFFE {
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&0xFFFEu16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(align)).to_le_bytes());
        out.extend_from_slice(&align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(&22u16.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM sub-format
        out.extend_from_slice(&[0u8; 14]);
    } else {
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&format_tag.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(align)).to_le_bytes());
        out.extend_from_slice(&align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_size.unwrap_or(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    out
}

#[test]
fn wav_round_trip() {
    let p = tone(24_000, 440.0, 250, 0.5);
    let wav = encode_wav(&p);
    let info = wav_header(&wav, None).unwrap();
    assert_eq!((info.sample_rate, info.channels, info.bits_per_sample, info.format), (24_000, 1, 16, SampleFormat::Int));
    assert_eq!(info.duration_ms(), 250);
    assert_eq!(decode_wav(&wav).unwrap(), p);
}

#[test]
fn decodes_every_sample_format() {
    // One frame, stereo: left = half scale positive, right = half scale negative.
    let s16: Vec<u8> = [16384i16, -16384].iter().flat_map(|s| s.to_le_bytes()).collect();
    let s24: Vec<u8> = [0x400000i32, -0x400000].iter().flat_map(|s| s.to_le_bytes()[..3].to_vec()).collect();
    let s32: Vec<u8> = [0x40000000i32, -0x40000000].iter().flat_map(|s| s.to_le_bytes()).collect();
    let f32b: Vec<u8> = [0.5f32, -0.5].iter().flat_map(|s| s.to_le_bytes()).collect();
    let f64b: Vec<u8> = [0.5f64, -0.5].iter().flat_map(|s| s.to_le_bytes()).collect();
    let u8b = vec![192u8, 64];
    for (tag, bits, data) in [(1u16, 16u16, s16.clone()), (1, 24, s24), (1, 32, s32), (3, 32, f32b), (3, 64, f64b), (1, 8, u8b), (0xFFFE, 16, s16)] {
        let wav = wav_with(tag, 2, 8000, bits, &data, true, None);
        let p = decode_wav(&wav).unwrap_or_else(|e| panic!("{tag:#x}/{bits}: {e}"));
        assert_eq!(p.channels, 2);
        assert_eq!(p.frames(), 1);
        assert!((i32::from(p.samples[0]) - 16384).abs() <= 2, "{tag:#x}/{bits}: {:?}", p.samples);
        assert!((i32::from(p.samples[1]) + 16384).abs() <= 2, "{tag:#x}/{bits}: {:?}", p.samples);
    }
}

#[test]
fn streamed_and_lying_sizes_count_what_is_there() {
    let data: Vec<u8> = (0..100i16).flat_map(|s| s.to_le_bytes()).collect();
    for size in [Some(0), Some(u32::MAX), Some(1_000_000)] {
        let wav = wav_with(1, 1, 16_000, 16, &data, false, size);
        assert_eq!(decode_wav(&wav).unwrap().frames(), 100);
    }
    // An odd trailing byte is ignored.
    let mut wav = wav_with(1, 1, 16_000, 16, &data, false, Some(201));
    wav.push(7);
    assert_eq!(decode_wav(&wav).unwrap().frames(), 100);
}

#[test]
fn header_fuzz_never_panics() {
    let good = encode_wav(&tone(16_000, 300.0, 20, 0.3));
    // Every truncation and every single-byte corruption of the header.
    for n in 0..good.len().min(80) {
        let _ = decode_wav(&good[..n]);
    }
    for i in 0..44 {
        for v in [0u8, 1, 0x7F, 0xFF] {
            let mut b = good.clone();
            b[i] = v;
            let _ = decode_wav(&b);
        }
    }
    // A cheap deterministic pseudo-random stream after a valid prefix.
    let mut x: u32 = 0x1234_5678;
    for len in 0..200usize {
        let mut b = b"RIFF\0\0\0\0WAVE".to_vec();
        for _ in 0..len {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            b.push(x as u8);
        }
        let _ = decode_wav(&b);
    }
}

#[test]
fn refuses_bad_headers() {
    assert!(decode_wav(b"not a wav at all").is_err());
    assert!(decode_wav(&wav_with(2, 1, 16_000, 16, &[0, 0], false, None)).is_err(), "ADPCM");
    assert!(decode_wav(&wav_with(1, 0, 16_000, 16, &[0, 0], false, None)).is_err(), "no channels");
    assert!(decode_wav(&wav_with(1, 1, 0, 16, &[0, 0], false, None)).is_err(), "no rate");
    assert!(decode_wav(&wav_with(1, 1, 16_000, 12, &[0, 0], false, None)).is_err(), "12-bit");
}

#[test]
fn resampling_keeps_length_and_tone() {
    for (from, to) in [(48_000u32, 16_000u32), (44_100, 16_000), (24_000, 16_000), (8_000, 16_000), (22_050, 48_000)] {
        let p = tone(from, 440.0, 1000, 0.5);
        let r = p.resample(to);
        assert_eq!(r.sample_rate, to);
        let expect = (p.frames() as u64 * u64::from(to) + u64::from(from) / 2) / u64::from(from);
        assert_eq!(r.frames() as u64, expect, "{from}->{to}");
        // The RMS of a sine at 0.5 is about 0.354; edges taper slightly.
        let rms = r.rms(r.frames() / 10, r.frames() * 9 / 10);
        assert!((rms - 0.3535).abs() < 0.02, "{from}->{to}: rms {rms}");
    }
}

#[test]
fn downsampling_removes_content_above_nyquist() {
    // 10 kHz can't exist at 16 kHz; it must be filtered, not folded down to 6 kHz.
    let r = tone(48_000, 10_000.0, 500, 0.5).resample(16_000);
    let rms = r.rms(r.frames() / 10, r.frames() * 9 / 10);
    assert!(rms < 0.02, "aliasing: rms {rms}");
}

#[test]
fn mono_mix_and_normalize() {
    let stereo = Pcm::new(48_000, 2, (0..4800).flat_map(|_| [1000i16, 3000]).collect());
    let mono = stereo.to_mono();
    assert_eq!(mono.channels, 1);
    assert!(mono.samples.iter().all(|s| *s == 2000));
    let wav = normalize_wav(&encode_wav(&stereo)).unwrap();
    let back = decode_wav(&wav).unwrap();
    assert_eq!((back.sample_rate, back.channels, back.duration_ms()), (TRANSCRIBE_RATE, 1, 100));
}

#[test]
fn slices_clamp() {
    let p = tone(16_000, 200.0, 1000, 0.2);
    assert_eq!(p.slice_ms(250, 500).duration_ms(), 250);
    assert_eq!(p.slice_ms(900, 5000).duration_ms(), 100);
    assert_eq!(p.slice_ms(2000, 3000).frames(), 0);
}

#[test]
fn crossfade_is_continuous_and_equal_power() {
    let a = Pcm::new(16_000, 1, vec![10_000; 1600]);
    let b = Pcm::new(16_000, 1, vec![10_000; 1600]);
    let x = crossfade(&a, &b, 10).unwrap();
    assert_eq!(x.frames(), 3200 - 160);
    // Equal power on correlated (identical) signals rises by up to sqrt(2) mid-fade, never drops.
    let max_step = x.samples.windows(2).map(|w| (i32::from(w[0]) - i32::from(w[1])).abs()).max().unwrap();
    assert!(max_step < 400, "jump of {max_step}");
    assert!(x.samples.iter().all(|s| *s >= 10_000 && *s <= 14_200));
}

#[test]
fn concat_with_joins_and_format_check() {
    let a = Pcm::silence(24_000, 1, 1000);
    let b = Pcm::silence(24_000, 1, 1000);
    let c = Pcm::silence(24_000, 1, 1000);
    let joined = concat(&[a.clone(), b.clone(), c], &[Join::Crossfade { ms: 10 }, Join::Pause { ms: 300 }]).unwrap();
    assert_eq!(joined.duration_ms(), 3000 - 10 + 300);
    assert_eq!(concat(&[a.clone(), b.clone()], &[]).unwrap().duration_ms(), 2000);
    let other = Pcm::silence(22_050, 1, 100);
    let err = concat(&[a, other], &[]).unwrap_err().to_string();
    assert!(err.contains("piece 2"), "{err}");
    assert_eq!(concat(&[], &[]).unwrap().frames(), 0);
    assert_eq!(pcm::wav_bytes(16_000, 1, 1000), 44 + 32_000);
}
