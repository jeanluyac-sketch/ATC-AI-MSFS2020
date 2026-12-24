//! Microphone and loudspeaker. It is recorded only while the pilot talks.

mod dsp;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    Device, ErrorKind, FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig,
};

pub use dsp::Radio;

/// What the speech recogniser expects.
const VOICE_RATE: u32 = 16_000;
/// Longest transmission kept.
const MAX_CAPTURE_S: usize = 30;
/// How long the microphone stays open, with its samples dropped, waiting for the next use.
const KEEP_OPEN: Duration = Duration::from_secs(20);

/// Speech to play. `effect` is `None` on the intercom.
#[derive(Clone, Debug, PartialEq)]
pub struct AudioClip {
    /// Mono.
    pub pcm: Vec<i16>,
    pub rate: u32,
    /// 1 keeps the voice; 1.05 is 5% higher and faster.
    pub pitch: f32,
    pub effect: Option<Radio>,
    /// 0 to 1.
    pub volume: f32,
}

/// Device names, for the settings screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Devices {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

pub fn devices() -> Devices {
    let host = cpal::default_host();
    Devices {
        inputs: host.input_devices().map(names).unwrap_or_default(),
        outputs: host.output_devices().map(names).unwrap_or_default(),
    }
}

fn names(devices: impl Iterator<Item = Device>) -> Vec<String> {
    devices.filter_map(|d| name(&d)).collect()
}

fn name(device: &Device) -> Option<String> {
    Some(device.description().ok()?.name().to_string())
}

/// Shared with the sound callbacks.
#[derive(Default)]
struct Shared {
    captured: Mutex<Captured>,
    queue: Mutex<Queue>,
    /// `f32` bits: loudest sample of the last block, in or out.
    level: AtomicU32,
    /// Frames played since the queue ran dry.
    dry_frames: AtomicU32,
    input_lost: AtomicBool,
    output_lost: AtomicBool,
}

#[derive(Default)]
struct Captured {
    /// The button is down; otherwise the samples are dropped as they arrive.
    on: bool,
    samples: Vec<f32>,
}

#[derive(Default)]
struct Queue {
    clips: VecDeque<Vec<f32>>,
    /// Next sample of the first clip.
    at: usize,
    /// Last sample played: silence starts from it, without a click.
    last: f32,
}

impl Queue {
    fn next(&mut self) -> f32 {
        while let Some(clip) = self.clips.front() {
            if let Some(s) = clip.get(self.at) {
                self.at += 1;
                self.last = *s;
                return *s;
            }
            self.clips.pop_front();
            self.at = 0;
        }
        self.last *= 0.97;
        self.last
    }

    fn clear(&mut self) {
        self.clips.clear();
        self.at = 0;
    }
}

/// A panic elsewhere must not silence the radio.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Audio {
    input: Option<String>,
    output: Option<String>,
    shared: Arc<Shared>,
    /// With its sample rate. Stays open for `KEEP_OPEN` after a use: opening cuts the first word.
    capture: Option<(Stream, u32)>,
    capture_ended: Option<Instant>,
    /// Open from the first clip until about a second of silence; with its sample rate.
    playback: Option<(Stream, u32)>,
}

impl Audio {
    /// `None` is the system default. Opens nothing: a missing device is reported by `problems` and by
    /// the call that needs it, and only having neither is an error here.
    pub fn start(input: Option<&str>, output: Option<&str>) -> Result<Audio, String> {
        let audio = Audio {
            input: input.map(Into::into),
            output: output.map(Into::into),
            shared: Arc::default(),
            capture: None,
            capture_ended: None,
            playback: None,
        };
        let problems = audio.problems();
        if problems.len() == 2 {
            return Err(problems.join(" "));
        }
        Ok(audio)
    }

    /// What is missing now, in words for the pilot.
    pub fn problems(&self) -> Vec<String> {
        [
            find_input(self.input.as_deref()).err(),
            find_output(self.output.as_deref()).err(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// Starts recording. Tell the pilot to talk only when `capturing` turns true.
    pub fn begin_capture(&mut self) -> Result<(), String> {
        if self.capture.is_none() || self.shared.input_lost.load(Relaxed) {
            self.capture = None;
            self.capture = Some(self.open_input()?);
        }
        self.capture_ended = None;
        *lock(&self.shared.captured) = Captured {
            on: true,
            samples: Vec::new(),
        };
        Ok(())
    }

    /// The first sample since `begin_capture` has arrived: nothing said from now on is lost.
    pub fn capturing(&self) -> bool {
        let captured = lock(&self.shared.captured);
        captured.on && !captured.samples.is_empty()
    }

    /// Stops recording and returns what was said, 16 kHz mono.
    pub fn end_capture(&mut self) -> Vec<i16> {
        let captured = std::mem::take(&mut *lock(&self.shared.captured));
        let Some((_, rate)) = self.capture.as_ref().filter(|_| captured.on) else {
            return Vec::new();
        };
        self.capture_ended = Some(Instant::now());
        self.set_level(0.0);
        dsp::to_i16(&dsp::resample(&captured.samples, *rate, VOICE_RATE))
    }

    fn open_input(&self) -> Result<(Stream, u32), String> {
        let device = find_input(self.input.as_deref())?;
        let fail = |e: cpal::Error| format!("Não foi possível abrir o microfone: {e}");
        let config = device.default_input_config().map_err(fail)?;
        let (format, config) = (config.sample_format(), config.config());
        self.shared.input_lost.store(false, Relaxed);
        let shared = self.shared.clone();
        let stream = match format {
            SampleFormat::F32 => input_stream::<f32>(&device, config, shared),
            SampleFormat::I16 => input_stream::<i16>(&device, config, shared),
            SampleFormat::I32 => input_stream::<i32>(&device, config, shared),
            other => return Err(format!("Formato de microfone não aceito: {other}.")),
        }
        .map_err(fail)?;
        stream.play().map_err(fail)?;
        Ok((stream, config.sample_rate))
    }

    fn close_unused_input(&mut self) {
        if self.capture_ended.is_some_and(|t| t.elapsed() >= KEEP_OPEN) {
            self.capture = None;
            self.capture_ended = None;
        }
    }

    /// Queues a clip after the ones already waiting.
    pub fn play(&mut self, clip: AudioClip) -> Result<(), String> {
        self.close_unused_output();
        if self.playback.is_none() {
            self.playback = Some(self.open_output()?);
        }
        let Some((_, rate)) = &self.playback else {
            return Ok(());
        };
        let ready = render(&clip, *rate);
        lock(&self.shared.queue).clips.push_back(ready);
        self.shared.dry_frames.store(0, Relaxed);
        Ok(())
    }

    /// Silence from the next block on; everything queued is dropped.
    pub fn stop(&mut self) {
        lock(&self.shared.queue).clear();
    }

    /// Loudest recent sample, 0 to 1, of the microphone or the loudspeaker.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Relaxed)).min(1.0)
    }

    /// Something is playing or waiting. Call it regularly: it also closes devices left unused.
    pub fn busy(&mut self) -> bool {
        self.close_unused_input();
        self.close_unused_output();
        !lock(&self.shared.queue).clips.is_empty()
    }

    fn close_unused_output(&mut self) {
        let Some((_, rate)) = &self.playback else {
            return;
        };
        let lost = self.shared.output_lost.load(Relaxed);
        if lost || self.shared.dry_frames.load(Relaxed) > *rate {
            self.playback = None;
            self.stop();
            self.set_level(0.0);
        }
    }

    fn set_level(&self, v: f32) {
        self.shared.level.store(v.to_bits(), Relaxed);
    }

    fn open_output(&self) -> Result<(Stream, u32), String> {
        let device = find_output(self.output.as_deref())?;
        let fail = |e: cpal::Error| format!("Não foi possível abrir a saída de som: {e}");
        let config = device.default_output_config().map_err(fail)?;
        let (format, config) = (config.sample_format(), config.config());
        self.shared.output_lost.store(false, Relaxed);
        self.shared.dry_frames.store(0, Relaxed);
        let shared = self.shared.clone();
        let stream = match format {
            SampleFormat::F32 => output_stream::<f32>(&device, config, shared),
            SampleFormat::I16 => output_stream::<i16>(&device, config, shared),
            SampleFormat::I32 => output_stream::<i32>(&device, config, shared),
            other => return Err(format!("Formato de saída de som não aceito: {other}.")),
        }
        .map_err(fail)?;
        stream.play().map_err(fail)?;
        Ok((stream, config.sample_rate))
    }
}

/// Effect, pitch, volume and rate conversion, all before the clip reaches the sound callback.
fn render(clip: &AudioClip, rate: u32) -> Vec<f32> {
    let mut x = dsp::from_i16(&clip.pcm);
    let pitch = if clip.pitch.is_finite() {
        clip.pitch.clamp(0.5, 2.0)
    } else {
        1.0
    };
    let played_at = (clip.rate as f32 * pitch).round() as u32;
    if let Some(effect) = clip.effect {
        x = dsp::radio(&x, played_at, effect);
    }
    let volume = if clip.volume.is_finite() {
        clip.volume.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut y = dsp::resample(&x, played_at, rate);
    y.iter_mut().for_each(|s| *s *= volume);
    y
}

fn find_input(wanted: Option<&str>) -> Result<Device, String> {
    let host = cpal::default_host();
    match wanted {
        None => host
            .default_input_device()
            .ok_or_else(|| "Nenhum microfone encontrado.".into()),
        Some(n) => (host.input_devices().ok())
            .and_then(|mut all| all.find(|d| name(d).as_deref() == Some(n)))
            .ok_or_else(|| format!("Microfone \"{n}\" não encontrado.")),
    }
}

fn find_output(wanted: Option<&str>) -> Result<Device, String> {
    let host = cpal::default_host();
    match wanted {
        None => host
            .default_output_device()
            .ok_or_else(|| "Nenhuma saída de som encontrada.".into()),
        Some(n) => (host.output_devices().ok())
            .and_then(|mut all| all.find(|d| name(d).as_deref() == Some(n)))
            .ok_or_else(|| format!("Saída de som \"{n}\" não encontrada.")),
    }
}

fn harmless(e: &cpal::Error) -> bool {
    use ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
    matches!(e.kind(), Xrun | DeviceChanged | RealtimeDenied)
}

fn input_stream<T>(
    device: &Device,
    config: StreamConfig,
    shared: Arc<Shared>,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    let on_error = shared.clone();
    let limit = config.sample_rate as usize * MAX_CAPTURE_S;
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            let mut captured = lock(&shared.captured);
            if !captured.on {
                return;
            }
            let mut peak = 0.0f32;
            for frame in data.chunks_exact(channels) {
                let sum: f32 = frame.iter().map(|s| f32::from_sample(*s)).sum();
                let mono = sum / channels as f32;
                peak = peak.max(mono.abs());
                if captured.samples.len() < limit {
                    captured.samples.push(mono);
                }
            }
            shared.level.store(peak.to_bits(), Relaxed);
        },
        // A lost microphone just ends the recording early; the next one opens it again.
        move |e| {
            if !harmless(&e) {
                on_error.input_lost.store(true, Relaxed);
            }
        },
        None,
    )
}

fn output_stream<T>(
    device: &Device,
    config: StreamConfig,
    shared: Arc<Shared>,
) -> Result<Stream, cpal::Error>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = usize::from(config.channels).max(1);
    let on_error = shared.clone();
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let mut queue = lock(&shared.queue);
            let mut peak = 0.0f32;
            for frame in data.chunks_exact_mut(channels) {
                let s = queue.next();
                peak = peak.max(s.abs());
                // Front left and right only.
                for (c, out) in frame.iter_mut().enumerate() {
                    *out = T::from_sample(if c < 2 { s } else { 0.0 });
                }
            }
            shared.level.store(peak.to_bits(), Relaxed);
            if queue.clips.is_empty() {
                let frames = (data.len() / channels) as u32;
                let dry = shared.dry_frames.load(Relaxed);
                shared.dry_frames.store(dry.saturating_add(frames), Relaxed);
            }
        },
        move |e| {
            if !harmless(&e) {
                on_error.output_lost.store(true, Relaxed);
            }
        },
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(pcm: Vec<i16>) -> AudioClip {
        AudioClip {
            pcm,
            rate: 24_000,
            pitch: 1.0,
            effect: None,
            volume: 0.5,
        }
    }

    #[test]
    fn audio_can_move_to_the_session_thread() {
        fn send<T: Send>() {}
        send::<Audio>();
    }

    #[test]
    fn queue_plays_in_order_and_stops_without_a_click() {
        let mut q = Queue::default();
        q.clips.extend([vec![0.1, 0.2], vec![], vec![0.3, 0.9]]);
        assert_eq!([q.next(), q.next(), q.next()], [0.1, 0.2, 0.3]);
        q.clear();
        let after: Vec<f32> = (0..480).map(|_| q.next()).collect();
        assert!(after[0] < 0.3 && after[0] > 0.25);
        assert!(after[479] < 1e-6);
    }

    #[test]
    fn render_applies_pitch_and_volume() {
        let y = render(&clip(vec![16384; 2400]), 48_000);
        assert_eq!(y.len(), 4800);
        assert!((y[2400] - 0.25).abs() < 0.01);
        let higher = AudioClip {
            pitch: 1.05,
            ..clip(vec![0; 25_200])
        };
        assert_eq!(render(&higher, 48_000).len(), 48_000);
        let odd = AudioClip {
            pitch: f32::NAN,
            volume: f32::NAN,
            rate: 0,
            ..clip(vec![9; 10])
        };
        assert!(render(&odd, 48_000).iter().all(|s| *s == 0.0));
    }

    /// Opens and closes whatever this machine has; the recording is thrown away.
    #[test]
    fn devices_open_and_close() {
        println!("{:?}", devices().outputs.len());
        assert!(Audio::start(Some("no such device"), Some("no such device")).is_err());
        let Ok(mut audio) = Audio::start(None, None) else {
            return;
        };
        for state in ["closed", "open"] {
            let start = Instant::now();
            if audio.begin_capture().is_err() {
                println!("no microphone");
                break;
            }
            let opened = start.elapsed();
            while !audio.capturing() && start.elapsed() < Duration::from_secs(3) {
                std::thread::sleep(Duration::from_millis(1));
            }
            let (first, heard) = (start.elapsed(), audio.capturing());
            println!("{state}: returned {opened:?}, first sample {first:?}, heard {heard}");
            audio.end_capture();
            assert!(!audio.capturing());
            // Still open, but nothing is kept.
            std::thread::sleep(Duration::from_millis(100));
            assert!(lock(&audio.shared.captured).samples.is_empty());
        }
        assert!(audio.end_capture().is_empty());
        audio.capture_ended = Instant::now().checked_sub(KEEP_OPEN);
        audio.busy();
        assert!(audio.capture.is_none());

        if audio
            .play(AudioClip {
                volume: 0.0,
                ..clip(vec![0; 240_000])
            })
            .is_ok()
        {
            assert!(audio.busy());
            audio.stop();
            assert!(!audio.busy());
        }
    }
}
