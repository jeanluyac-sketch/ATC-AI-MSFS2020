//! Pure sound processing: resampling, pitch and the VHF radio effect (doc 10 §3.6).
//! Levels are starting values, to be tuned by ear.

use std::f32::consts::{PI, SQRT_2};

/// Highest output level, -1 dBFS.
const CEILING: f32 = 0.891;

/// How a transmission sounds on the pilot's radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radio {
    /// 0 is a clean voice, 1 the heaviest effect.
    pub strength: f32,
    /// Distance to the station over its range: 0 beside it, 1 at the limit.
    pub distance_ratio: f32,
}

fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

pub fn from_i16(pcm: &[i16]) -> Vec<f32> {
    pcm.iter().map(|&s| f32::from(s) / 32768.0).collect()
}

/// The float to integer cast saturates and turns NaN into 0.
pub fn to_i16(x: &[f32]) -> Vec<i16> {
    x.iter().map(|s| (s * 32767.0).round() as i16).collect()
}

/// Band-limited resampling by windowed sinc.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    /// Zero crossings kept on each side.
    const LOBES: usize = 12;
    const STEPS: usize = 256;
    if from == to || from == 0 || to == 0 || x.is_empty() {
        return x.to_vec();
    }
    // Table of the right half of the kernel; the extra entries serve the interpolation.
    let table: Vec<f32> = (0..LOBES * STEPS + 2)
        .map(|i| {
            let t = i as f32 / STEPS as f32;
            if i == 0 {
                return 1.0;
            }
            if t >= LOBES as f32 {
                return 0.0;
            }
            let window = 0.5 + 0.5 * (PI * t / LOBES as f32).cos();
            (PI * t).sin() / (PI * t) * window
        })
        .collect();
    // Going down, the cutoff follows the new rate; 0.95 leaves room for the slope.
    let cutoff = 0.95 * (f64::from(to) / f64::from(from)).min(1.0);
    let reach = LOBES as f64 / cutoff;
    let len = (x.len() as u64 * u64::from(to) / u64::from(from)) as usize;
    (0..len)
        .map(|n| {
            let pos = n as f64 * f64::from(from) / f64::from(to);
            let first = (pos - reach).ceil().max(0.0) as usize;
            let last = ((pos + reach).floor() as usize).min(x.len() - 1);
            let sum: f32 = (first..=last)
                .map(|i| {
                    let at = ((i as f64 - pos).abs() * cutoff) as f32 * STEPS as f32;
                    let k = (at as usize).min(LOBES * STEPS);
                    let part = at - k as f32;
                    x[i] * (table[k] + (table[k + 1] - table[k]) * part)
                })
                .sum();
            sum * cutoff as f32
        })
        .collect()
}

/// Second-order filter (RBJ cookbook), transposed direct form II.
#[derive(Clone, Copy)]
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    fn new(high_pass: bool, hz: f32, q: f32, rate: f32) -> Self {
        let w = 2.0 * PI * hz.min(rate * 0.45) / rate;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / (2.0 * q);
        let a0 = 1.0 + alpha;
        let (edge, middle) = if high_pass {
            ((1.0 + cos) / 2.0, -(1.0 + cos))
        } else {
            ((1.0 - cos) / 2.0, 1.0 - cos)
        };
        Self {
            b: [edge / a0, middle / a0, edge / a0],
            a: [-2.0 * cos / a0, (1.0 - alpha) / a0],
            z: [0.0; 2],
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// VHF voice band: 300 Hz (2nd order) to 3,000 Hz (4th order), Butterworth.
#[derive(Clone, Copy)]
struct Band([Biquad; 3]);

impl Band {
    fn new(rate: f32) -> Self {
        Self([
            Biquad::new(true, 300.0, 1.0 / SQRT_2, rate),
            Biquad::new(false, 3000.0, 0.5412, rate),
            Biquad::new(false, 3000.0, 1.3066, rate),
        ])
    }

    fn step(&mut self, x: f32) -> f32 {
        self.0.iter_mut().fold(x, |v, f| f.step(v))
    }
}

/// White noise from a fixed seed: the same clip always sounds the same.
struct Noise(u32);

impl Noise {
    fn step(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// Voice band, light compression, noise that grows with distance and squelch at both ends.
/// The result is longer than the input by the squelch opening and tail.
pub fn radio(voice: &[f32], rate: u32, radio: Radio) -> Vec<f32> {
    let strength = unit(radio.strength);
    if strength == 0.0 || voice.is_empty() || rate == 0 {
        return voice.to_vec();
    }
    let rate = rate as f32;
    let samples = |ms: f32| (rate * ms / 1000.0) as usize;
    let (open, tail, click) = (samples(30.0), samples(120.0), samples(6.0));

    let clean = |s: &f32| if s.is_finite() { *s } else { 0.0 };
    let peak = voice.iter().map(|s| clean(s).abs()).fold(0.0, f32::max);
    let gain = if peak > 1e-3 { db(-3.0) / peak } else { 1.0 };
    // Double strength is 6 dB more noise; 0.5 is the reference.
    let noise_gain = db(-42.0 + 20.0 * unit(radio.distance_ratio)) * 2.0 * strength;
    let squelch_gain = noise_gain.max(db(-30.0));
    let drive = 1.0 + strength;
    let attack = (-1.0 / (0.005 * rate)).exp();
    let release = (-1.0 / (0.080 * rate)).exp();
    let threshold = db(-20.0);

    let mut noise = Noise(0x9E37_79B9);
    let (mut voice_band, mut noise_band) = (Band::new(rate), Band::new(rate));
    let mut level = 0.0f32;
    let total = open + voice.len() + tail;
    (0..total)
        .map(|n| {
            let speaking = (open..open + voice.len()).contains(&n);
            let dry = if speaking {
                clean(&voice[n - open]) * gain
            } else {
                0.0
            };
            let band = voice_band.step(dry);
            let coef = if band.abs() > level { attack } else { release };
            level = band.abs() + coef * (level - band.abs());
            // 3:1 above the threshold, then 6 dB back.
            let squeeze = (level.max(threshold) / threshold).powf(-2.0 / 3.0) * 2.0;
            let soft = (band * squeeze * drive).tanh() / drive.tanh();
            // Bursts of noise when the squelch opens and closes.
            let burst = if n < click || (total - tail..total - tail + click).contains(&n) {
                db(-14.0) * strength
            } else {
                0.0
            };
            let hiss = if speaking { noise_gain } else { squelch_gain } + burst;
            // About 3.2 brings the filtered noise back to the level of white noise.
            let out = soft + noise_band.step(noise.step()) * hiss * 3.2;
            out.clamp(-CEILING, CEILING)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, rate: u32, amplitude: f32) -> Vec<f32> {
        (0..rate)
            .map(|n| (2.0 * PI * hz * n as f32 / rate as f32).sin() * amplitude)
            .collect()
    }

    /// Amplitude of one frequency, away from the edges of the signal.
    fn amplitude(x: &[f32], hz: f32, rate: u32) -> f32 {
        let x = &x[x.len() / 4..x.len() * 3 / 4];
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (n, s) in x.iter().enumerate() {
            let w = 2.0 * std::f64::consts::PI * f64::from(hz) * n as f64 / f64::from(rate);
            re += f64::from(*s) * w.cos();
            im += f64::from(*s) * w.sin();
        }
        (2.0 * re.hypot(im) / x.len() as f64) as f32
    }

    fn band_gain_db(hz: f32, rate: u32) -> f32 {
        let mut band = Band::new(rate as f32);
        let y: Vec<f32> = tone(hz, rate, 0.5).iter().map(|s| band.step(*s)).collect();
        20.0 * (amplitude(&y, hz, rate) / 0.5).log10()
    }

    #[test]
    fn band_passes_voice_and_cuts_the_rest() {
        for rate in [16_000, 24_000, 44_100] {
            for hz in [600.0, 1000.0, 2000.0] {
                assert!(band_gain_db(hz, rate).abs() < 1.0, "{hz} at {rate}");
            }
            for hz in [300.0, 3000.0] {
                assert!((band_gain_db(hz, rate) + 3.0).abs() < 0.5, "{hz} at {rate}");
            }
            assert!(band_gain_db(100.0, rate) < -15.0);
            assert!(band_gain_db(6000.0, rate) < -22.0);
        }
    }

    #[test]
    fn resampling_keeps_voice_and_removes_aliases() {
        for (from, to) in [(48_000, 16_000), (44_100, 16_000), (24_720, 48_000)] {
            let y = resample(&tone(1000.0, from, 0.5), from, to);
            assert_eq!(y.len(), to as usize);
            assert!(
                (amplitude(&y, 1000.0, to) - 0.5).abs() < 0.01,
                "{from} {to}"
            );
        }
        // 12 kHz would fold back to 4 kHz.
        let y = resample(&tone(12_000.0, 48_000, 0.5), 48_000, 16_000);
        assert!(y.iter().skip(100).take(15_000).all(|s| s.abs() < 0.005));
        assert!(resample(&[], 48_000, 16_000).is_empty());
    }

    #[test]
    fn radio_never_clips_nor_produces_nan() {
        let loud = vec![1.0f32; 4000];
        let bad = vec![f32::NAN, f32::INFINITY, 1e30, -1e30, 0.0];
        let settings = [0.0, 0.5, 1.0, 7.0, f32::NAN];
        for voice in [loud, bad, tone(1000.0, 24_000, 1.0), vec![0.0; 100]] {
            for strength in [0.1, 0.5, 1.0, 9.0, f32::INFINITY] {
                for distance_ratio in settings {
                    let effect = Radio {
                        strength,
                        distance_ratio,
                    };
                    for rate in [8000, 24_000, 44_100] {
                        let y = radio(&voice, rate, effect);
                        if effect.strength.is_finite() {
                            assert!(y.iter().all(|s| s.abs() <= CEILING), "{effect:?}");
                        }
                    }
                }
            }
        }
        assert_eq!(to_i16(&[2.0, -2.0, f32::NAN]), [32767, -32768, 0]);
    }

    #[test]
    fn noise_grows_with_distance_and_strength_zero_is_clean() {
        let voice = tone(1000.0, 24_000, 0.3);
        let power = |strength, distance_ratio| {
            let y = radio(
                &vec![0.0; 24_000],
                24_000,
                Radio {
                    strength,
                    distance_ratio,
                },
            );
            let y = &y[6000..18_000];
            (y.iter().map(|s| s * s).sum::<f32>() / y.len() as f32).sqrt()
        };
        assert!(power(0.5, 1.0) > 5.0 * power(0.5, 0.0));
        assert!(power(1.0, 0.5) > 1.5 * power(0.5, 0.5));
        let clean = Radio {
            strength: 0.0,
            distance_ratio: 1.0,
        };
        assert_eq!(radio(&voice, 24_000, clean), voice);
    }

    #[test]
    fn compression_brings_levels_together() {
        // A loud second followed by one 20 dB lower.
        let mut voice = tone(1000.0, 24_000, 0.7);
        voice.extend(tone(1000.0, 24_000, 0.07));
        let y = radio(
            &voice,
            24_000,
            Radio {
                strength: 0.2,
                distance_ratio: 0.0,
            },
        );
        let loud = amplitude(&y[..24_000], 1000.0, 24_000);
        let quiet = amplitude(&y[24_000..48_000], 1000.0, 24_000);
        assert!(loud / quiet < 6.0, "{}", loud / quiet);
        assert!(loud > quiet);
    }
}
