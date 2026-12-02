//! WAV reading and writing for [`Waveform`].
//!
//! Reading takes 8-bit unsigned, 16, 24 and 32-bit signed integer, and 32 and 64-bit float, any channel count, plain and
//! extensible headers, chunks in any order with padding, and streamed sizes (a data size of zero or `0xFFFFFFFF`, or one that runs past
//! the end of the bytes, means "to the end"). Input is untrusted: sizes are checked against the bytes actually there and nothing is
//! allocated from a header's claim.
//!
//! Writing produces 16-bit PCM, 24-bit PCM or 32-bit float, little endian, with a 16-byte `fmt` chunk (18 bytes and a `fact` chunk for float).

use crate::waveform::{Waveform, WaveformError};

/// The sample format to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WavFormat {
    /// 16-bit integer, rounded to nearest and clamped.
    Pcm16,
    /// 24-bit integer, rounded to nearest and clamped.
    Pcm24,
    /// 32-bit float, exact. Values beyond full scale are kept.
    Float32,
}

fn wav_err(why: impl Into<String>) -> WaveformError {
    WaveformError::Wav(why.into())
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl Waveform {
    /// Reads a WAV file's bytes. See the module docs for what is accepted.
    pub fn from_wav(bytes: &[u8]) -> Result<Waveform, WaveformError> {
        if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
            return Err(wav_err("no RIFF/WAVE header"));
        }
        let mut pos = 12usize;
        let mut fmt: Option<(u16, u16, u32, u16)> = None; // (tag, channels, rate, bits)
        while pos + 8 <= bytes.len() {
            let id = &bytes[pos..pos + 4];
            let size = u32_at(bytes, pos + 4).unwrap_or(0);
            let body = pos + 8;
            if id == b"fmt " {
                if size < 16 || body + 16 > bytes.len() {
                    return Err(wav_err("the fmt chunk is truncated"));
                }
                let mut tag = u16_at(bytes, body).unwrap_or(0);
                let channels = u16_at(bytes, body + 2).unwrap_or(0);
                let rate = u32_at(bytes, body + 4).unwrap_or(0);
                let bits = u16_at(bytes, body + 14).unwrap_or(0);
                if tag == 0xFFFE {
                    // WAVE_FORMAT_EXTENSIBLE: the real tag is the first two bytes of the sub-format GUID at offset 24.
                    if size < 40 || body + 26 > bytes.len() {
                        return Err(wav_err("the extensible fmt chunk is truncated"));
                    }
                    tag = u16_at(bytes, body + 24).unwrap_or(0);
                }
                fmt = Some((tag, channels, rate, bits));
            } else if id == b"data" {
                let (tag, channels, rate, bits) = fmt.ok_or_else(|| wav_err("the data chunk comes before the fmt chunk"))?;
                let available = bytes.len() - body;
                let len = if size == 0 || size == u32::MAX || size as usize > available { available } else { size as usize };
                return decode(tag, channels, rate, bits, &bytes[body..body + len]);
            }
            // Chunks are padded to an even size.
            let next = body.saturating_add(size as usize).saturating_add(size as usize & 1);
            if next <= pos {
                break;
            }
            pos = next;
        }
        Err(wav_err(if fmt.is_none() { "no fmt chunk" } else { "no data chunk" }))
    }

    /// The WAV file's bytes in `format`.
    pub fn to_wav(&self, format: WavFormat) -> Vec<u8> {
        let (tag, bits, width): (u16, u16, usize) = match format {
            WavFormat::Pcm16 => (1, 16, 2),
            WavFormat::Pcm24 => (1, 24, 3),
            WavFormat::Float32 => (3, 32, 4),
        };
        let ch = self.channels();
        let data_len = self.samples().len() * width;
        let float = tag == 3;
        let fmt_len: u32 = if float { 18 } else { 16 };
        let header = 12 + 8 + fmt_len as usize + if float { 12 } else { 0 } + 8;
        let mut out = Vec::with_capacity(header + data_len + 1);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((header - 8 + data_len + (data_len & 1)) as u32).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&fmt_len.to_le_bytes());
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&ch.to_le_bytes());
        out.extend_from_slice(&self.sample_rate().to_le_bytes());
        out.extend_from_slice(&(self.sample_rate() * u32::from(ch) * width as u32).to_le_bytes());
        out.extend_from_slice(&(ch * width as u16).to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());
        if float {
            out.extend_from_slice(&0u16.to_le_bytes()); // cbSize
            out.extend_from_slice(b"fact");
            out.extend_from_slice(&4u32.to_le_bytes());
            out.extend_from_slice(&(self.frames() as u32).to_le_bytes());
        }
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(data_len as u32).to_le_bytes());
        for s in self.samples() {
            match format {
                WavFormat::Pcm16 => {
                    let v = if s.is_nan() { 0 } else { (s * 32768.0).round().clamp(-32768.0, 32767.0) as i16 };
                    out.extend_from_slice(&v.to_le_bytes());
                }
                WavFormat::Pcm24 => {
                    let v = if s.is_nan() { 0 } else { (f64::from(*s) * 8_388_608.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32 };
                    out.extend_from_slice(&v.to_le_bytes()[..3]);
                }
                WavFormat::Float32 => out.extend_from_slice(&s.to_le_bytes()),
            }
        }
        if data_len & 1 == 1 {
            out.push(0);
        }
        out
    }
}

fn decode(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Result<Waveform, WaveformError> {
    if channels == 0 {
        return Err(wav_err("zero channels"));
    }
    if rate == 0 {
        return Err(wav_err("zero sample rate"));
    }
    let width = usize::from(bits / 8);
    if width == 0 || !bits.is_multiple_of(8) {
        return Err(wav_err(format!("{bits}-bit samples are not supported")));
    }
    let frame = width * usize::from(channels);
    let data = &data[..data.len() - data.len() % frame];
    let samples: Vec<f32> = match (tag, bits) {
        (1, 8) => data.iter().map(|b| (f32::from(*b) - 128.0) / 128.0).collect(),
        (1, 16) => data.as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0).collect(),
        (1, 24) => data.as_chunks::<3>().0.iter().map(|c| (i32::from_le_bytes([0, c[0], c[1], c[2]]) >> 8) as f32 / 8_388_608.0).collect(),
        (1, 32) => data.as_chunks::<4>().0.iter().map(|c| (f64::from(i32::from_le_bytes(*c)) / 2_147_483_648.0) as f32).collect(),
        (3, 32) => data.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect(),
        (3, 64) => data.as_chunks::<8>().0.iter().map(|c| f64::from_le_bytes(*c) as f32).collect(),
        (t, b) => return Err(wav_err(format!("format tag {t} with {b}-bit samples is not supported"))),
    };
    // Float WAVs can hold NaN or infinity; a Waveform keeps finite samples only, so they become silence.
    let samples = samples.into_iter().map(|s| if s.is_finite() { s } else { 0.0 }).collect::<Vec<f32>>();
    Waveform::new(rate, channels, samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Waveform {
        let t = Waveform::tone(44_100, 440.0, 1000, 0.8).unwrap();
        let u = Waveform::tone(44_100, 1234.0, 1000, 0.3).unwrap();
        Waveform::new(44_100, 2, t.samples().iter().zip(u.samples()).flat_map(|(a, b)| [*a, *b]).collect::<Vec<f32>>()).unwrap()
    }

    #[test]
    fn float32_round_trip_is_exact() {
        let w = fixture();
        let back = Waveform::from_wav(&w.to_wav(WavFormat::Float32)).unwrap();
        assert_eq!(back, w);
    }

    #[test]
    fn float32_keeps_values_beyond_full_scale() {
        let w = Waveform::new(48_000, 1, vec![1.5, -2.5, 0.0]).unwrap();
        assert_eq!(Waveform::from_wav(&w.to_wav(WavFormat::Float32)).unwrap(), w);
    }

    #[test]
    fn pcm16_and_pcm24_round_trip_within_a_step() {
        let w = fixture();
        let b16 = Waveform::from_wav(&w.to_wav(WavFormat::Pcm16)).unwrap();
        let b24 = Waveform::from_wav(&w.to_wav(WavFormat::Pcm24)).unwrap();
        let max_err = |a: &Waveform, b: &Waveform| a.samples().iter().zip(b.samples()).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
        assert!(max_err(&w, &b16) <= 0.5 / 32768.0 + 1e-7);
        assert!(max_err(&w, &b24) <= 0.5 / 8_388_608.0 + 1e-7);
        assert_eq!((b16.sample_rate(), b16.channels(), b16.frames()), (44_100, 2, 1000));
    }

    #[test]
    fn pcm_writing_clamps_and_survives_nan() {
        let w = Waveform::new(48_000, 1, vec![2.0, -2.0, f32::NAN]).unwrap();
        let b = Waveform::from_wav(&w.to_wav(WavFormat::Pcm16)).unwrap();
        assert_eq!(b.samples(), &[32767.0 / 32768.0, -1.0, 0.0]);
        let b = Waveform::from_wav(&w.to_wav(WavFormat::Pcm24)).unwrap();
        assert_eq!(b.samples(), &[8_388_607.0 / 8_388_608.0, -1.0, 0.0]);
    }

    #[test]
    fn pcm16_files_round_trip_through_pcm_exactly() {
        let all: Vec<i16> = (-2000..2000).map(|x| (x * 16) as i16).collect();
        let pcm = crate::pcm::Pcm::new(48_000, 1, all);
        let wav = crate::pcm::encode_wav(&pcm);
        let w = Waveform::from_wav(&wav).unwrap();
        assert_eq!(w.to_pcm(), pcm, "weirdnet-media's 16-bit WAV reads back to the same samples");
        assert_eq!(Waveform::from_wav(&w.to_wav(WavFormat::Pcm16)).unwrap(), w);
        assert_eq!(crate::pcm::decode_wav(&w.to_wav(WavFormat::Pcm16)).unwrap(), pcm, "and weirdnet-media reads ours");
    }

    #[test]
    fn writes_the_expected_header() {
        let w = Waveform::new(8000, 2, vec![0.0; 6]).unwrap();
        let b = w.to_wav(WavFormat::Pcm16);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize, b.len() - 8);
        assert_eq!(&b[8..16], b"WAVEfmt ");
        assert_eq!(u16_at(&b, 20), Some(1), "PCM");
        assert_eq!(u16_at(&b, 22), Some(2));
        assert_eq!(u32_at(&b, 24), Some(8000));
        assert_eq!(u32_at(&b, 28), Some(8000 * 2 * 2), "byte rate");
        assert_eq!(u16_at(&b, 32), Some(4), "block align");
        assert_eq!(&b[36..40], b"data");
        assert_eq!(b.len(), 44 + 12);
        let f = w.to_wav(WavFormat::Float32);
        assert_eq!(u16_at(&f, 20), Some(3), "IEEE float");
        assert!(f.windows(4).any(|x| x == b"fact"));
    }

    #[test]
    fn odd_data_is_padded_and_read_back() {
        let w = Waveform::new(8000, 1, vec![0.5, -0.5, 0.25]).unwrap();
        let b = w.to_wav(WavFormat::Pcm24); // 9 data bytes, odd
        assert_eq!(b.len() % 2, 0, "the file is padded to an even length");
        assert_eq!(Waveform::from_wav(&b).unwrap().frames(), 3);
    }

    #[test]
    fn reads_other_integer_widths() {
        // 8-bit unsigned: 128 is silence.
        let b8 = raw_wav(1, 1, 8000, 8, &[128, 255, 0]);
        let w = Waveform::from_wav(&b8).unwrap();
        assert_eq!(w.samples(), &[0.0, 127.0 / 128.0, -1.0]);
        // 32-bit integer.
        let mut d = Vec::new();
        for v in [i32::MIN, 0, i32::MAX] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        let w = Waveform::from_wav(&raw_wav(1, 1, 8000, 32, &d)).unwrap();
        assert_eq!(w.samples()[0], -1.0);
        assert_eq!(w.samples()[1], 0.0);
        assert!((w.samples()[2] - 1.0).abs() < 1e-6);
        // 64-bit float.
        let mut d = Vec::new();
        for v in [0.5f64, -0.25] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        assert_eq!(Waveform::from_wav(&raw_wav(3, 1, 8000, 64, &d)).unwrap().samples(), &[0.5, -0.25]);
    }

    fn raw_wav(tag: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&tag.to_le_bytes());
        b.extend_from_slice(&channels.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * u32::from(channels) * u32::from(bits / 8)).to_le_bytes());
        b.extend_from_slice(&(channels * bits / 8).to_le_bytes());
        b.extend_from_slice(&bits.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(data);
        b
    }

    #[test]
    fn reads_extensible_headers_and_skips_unknown_chunks() {
        let data: Vec<u8> = [0.5f32, -0.5].iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF\0\0\0\0WAVE");
        b.extend_from_slice(b"LIST");
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(b"abc\0"); // 3 bytes plus one pad byte
        b.extend_from_slice(b"fmt ");
        b.extend_from_slice(&40u32.to_le_bytes());
        b.extend_from_slice(&0xFFFEu16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&48_000u32.to_le_bytes());
        b.extend_from_slice(&(48_000u32 * 4).to_le_bytes());
        b.extend_from_slice(&4u16.to_le_bytes());
        b.extend_from_slice(&32u16.to_le_bytes());
        b.extend_from_slice(&22u16.to_le_bytes()); // cbSize
        b.extend_from_slice(&32u16.to_le_bytes()); // valid bits
        b.extend_from_slice(&4u32.to_le_bytes()); // channel mask
        b.extend_from_slice(&3u16.to_le_bytes()); // sub-format: IEEE float
        b.extend_from_slice(&[0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xAA, 0, 0x38, 0x9B, 0x71]);
        b.extend_from_slice(b"data");
        b.extend_from_slice(&8u32.to_le_bytes());
        b.extend_from_slice(&data);
        let w = Waveform::from_wav(&b).unwrap();
        assert_eq!((w.sample_rate(), w.channels()), (48_000, 1));
        assert_eq!(w.samples(), &[0.5, -0.5]);
    }

    #[test]
    fn streamed_and_oversized_data_sizes_read_to_the_end() {
        let data: Vec<u8> = [0.25f32, 0.5, 0.75].iter().flat_map(|s| s.to_le_bytes()).collect();
        for claimed in [0u32, u32::MAX, 1_000_000] {
            let mut b = raw_wav(3, 1, 8000, 32, &data);
            let at = b.len() - data.len() - 4;
            b[at..at + 4].copy_from_slice(&claimed.to_le_bytes());
            assert_eq!(Waveform::from_wav(&b).unwrap().samples(), &[0.25, 0.5, 0.75], "claimed {claimed}");
        }
    }

    #[test]
    fn a_trailing_partial_frame_is_dropped() {
        let b = raw_wav(1, 2, 8000, 16, &[0, 0, 0, 0, 1, 0]); // 1.5 stereo frames
        assert_eq!(Waveform::from_wav(&b).unwrap().frames(), 1);
    }

    #[test]
    fn non_finite_floats_become_silence() {
        let data: Vec<u8> = [f32::NAN, f32::INFINITY, 0.5].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(Waveform::from_wav(&raw_wav(3, 1, 8000, 32, &data)).unwrap().samples(), &[0.0, 0.0, 0.5]);
    }

    #[test]
    fn rejects_garbage_with_clear_errors() {
        let is_wav_err = |r: Result<Waveform, WaveformError>| matches!(r, Err(WaveformError::Wav(_)));
        assert!(is_wav_err(Waveform::from_wav(b"")));
        assert!(is_wav_err(Waveform::from_wav(b"RIFF1234AVI LIST")));
        assert!(is_wav_err(Waveform::from_wav(&[0u8; 100])));
        assert!(is_wav_err(Waveform::from_wav(&raw_wav(1, 0, 8000, 16, &[0, 0]))), "zero channels");
        assert!(is_wav_err(Waveform::from_wav(&raw_wav(1, 1, 0, 16, &[0, 0]))), "zero rate");
        assert!(is_wav_err(Waveform::from_wav(&raw_wav(1, 1, 8000, 12, &[0, 0]))), "12-bit");
        assert!(is_wav_err(Waveform::from_wav(&raw_wav(1, 1, 8000, 0, &[0, 0]))), "0-bit");
        assert!(is_wav_err(Waveform::from_wav(&raw_wav(2, 1, 8000, 16, &[0, 0]))), "ADPCM");
        assert!(is_wav_err(Waveform::from_wav(&raw_wav(3, 1, 8000, 16, &[0, 0]))), "16-bit float");
        let mut no_data = raw_wav(1, 1, 8000, 16, &[]);
        no_data.truncate(36);
        assert!(is_wav_err(Waveform::from_wav(&no_data)), "no data chunk");
        let mut data_first = Vec::new();
        data_first.extend_from_slice(b"RIFF\0\0\0\0WAVEdata\x02\0\0\0\0\0");
        assert!(is_wav_err(Waveform::from_wav(&data_first)), "data before fmt");
        let truncated_fmt = &raw_wav(1, 1, 8000, 16, &[0, 0])[..30];
        assert!(is_wav_err(Waveform::from_wav(truncated_fmt)));
        assert!(!WaveformError::Wav("x".into()).to_string().is_empty());
    }

    #[test]
    fn never_panics_on_truncations_and_bit_flips() {
        let good = fixture().to_wav(WavFormat::Float32);
        for cut in 0..good.len().min(120) {
            let _ = Waveform::from_wav(&good[..cut]);
        }
        let mut seed = 0x1234_5678u32;
        for _ in 0..2000 {
            let mut b = good[..96].to_vec();
            for _ in 0..3 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let i = (seed >> 8) as usize % b.len();
                b[i] ^= (seed >> 3) as u8;
            }
            let _ = Waveform::from_wav(&b);
        }
    }
}
