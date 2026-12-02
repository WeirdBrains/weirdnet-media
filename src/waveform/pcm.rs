//! Conversion to and from [`crate::pcm::Pcm`] (interleaved 16-bit).

use crate::pcm::Pcm;
use crate::waveform::{Waveform, WaveformError};

impl Waveform {
    /// A waveform from 16-bit PCM: each sample is divided by 32768, so `-32768` is exactly `-1.0` and the conversion back is exact
    /// ([`Waveform::to_pcm`] of this is the original, for every possible sample value).
    pub fn from_pcm(pcm: &Pcm) -> Result<Waveform, WaveformError> {
        Waveform::new(pcm.sample_rate, pcm.channels, pcm.samples.iter().map(|s| f32::from(*s) / 32768.0).collect::<Vec<f32>>())
    }

    /// 16-bit PCM: scaled by 32768, rounded to nearest and clamped to the 16-bit range. NaN becomes zero.
    pub fn to_pcm(&self) -> Pcm {
        let samples = self.samples().iter().map(|s| if s.is_nan() { 0 } else { (s * 32768.0).round().clamp(-32768.0, 32767.0) as i16 }).collect();
        Pcm::new(self.sample_rate(), self.channels(), samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_i16_survives_the_round_trip() {
        let all: Vec<i16> = (i16::MIN..=i16::MAX).collect();
        let pcm = Pcm::new(48_000, 1, all.clone());
        let w = Waveform::from_pcm(&pcm).unwrap();
        assert_eq!(w.samples()[0], -1.0);
        assert!(w.samples().iter().all(|s| (-1.0..1.0).contains(s)));
        assert_eq!(w.to_pcm().samples, all);
    }

    #[test]
    fn rate_and_channels_carry_over() {
        let pcm = Pcm::new(44_100, 2, vec![0, 100, -100, 200]);
        let w = Waveform::from_pcm(&pcm).unwrap();
        assert_eq!((w.sample_rate(), w.channels(), w.frames()), (44_100, 2, 2));
        let back = w.to_pcm();
        assert_eq!((back.sample_rate, back.channels), (44_100, 2));
    }

    #[test]
    fn out_of_range_and_nan_are_clamped() {
        let w = Waveform::new(48_000, 1, vec![2.0, -2.0, f32::NAN, 1.0, 0.5]).unwrap();
        assert_eq!(w.to_pcm().samples, vec![32767, -32768, 0, 32767, 16384]);
    }

    #[test]
    fn bad_pcm_is_an_error() {
        assert_eq!(Waveform::from_pcm(&Pcm::new(0, 1, vec![0])), Err(WaveformError::ZeroSampleRate));
        assert_eq!(Waveform::from_pcm(&Pcm::new(48_000, 2, vec![0; 3])), Err(WaveformError::UnalignedSamples { samples: 3, channels: 2 }));
    }
}
