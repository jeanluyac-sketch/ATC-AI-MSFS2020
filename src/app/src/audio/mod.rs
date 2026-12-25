//! Microphone and loudspeaker, on a thread of their own because opening a device takes about half a
//! second. Sound is recorded only while the pilot talks.

mod dsp;

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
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
/// How often the thread looks after open devices.
const CARE: Duration = Duration::from_millis(20);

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

#[derive(Clone, Debug, PartialEq)]
pub enum AudioEvent {
    /// Answer to `end_capture`: 16 kHz mono, empty when nothing was heard.
    Captured(Vec<i16>),
    /// Everything queued was played to the end; not sent after `stop` or a failure.
    Finished,
    /// In words for the pilot.
    Problem(String),
}

/// Device names, for the settings screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Devices {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

/// Asks Windows, which can be slow: do not call it from the session thread.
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

/// Shared by the handle, the thread and the sound callbacks. Clips and captures are numbered from 1.
#[derive(Default)]
struct Shared {
    /// Capture the button is asking for now; 0 is none.
    take: AtomicU64,
    /// Capture whose first sample has arrived.
    heard: AtomicU64,
    /// Last clip given to `play`.
    queued: AtomicU64,
    /// Clips up to this one were played or dropped.
    done: AtomicU64,
    /// Clips up to this one must not sound.
    cancelled: AtomicU64,
    captured: Mutex<Captured>,
    queue: Mutex<Queue>,
    /// `f32` bits: loudest sample of the last block, in or out.
    level: AtomicU32,
    /// Frames played since the queue ran dry.
    dry_frames: AtomicU32,
    input_lost: AtomicBool,
    output_lost: AtomicBool,
}

impl Shared {
    fn set_level(&self, v: f32) {
        self.level.store(v.to_bits(), Relaxed);
    }

    /// Silences every clip up to `last`.
    fn cancel(&self, last: u64) {
        self.cancelled.fetch_max(last, SeqCst);
        self.done.fetch_max(last, SeqCst);
    }
}

#[derive(Default)]
struct Captured {
    take: u64,
    rate: u32,
    samples: Vec<f32>,
}

#[derive(Default)]
struct Queue {
    clips: VecDeque<(u64, Vec<f32>)>,
    /// Next sample of the first clip.
    at: usize,
    /// Last sample played: silence starts from it, without a click.
    last: f32,
}

impl Queue {
    /// Clips up to `cancelled` are skipped; the numbers of the ended ones go to `done`.
    fn next(&mut self, cancelled: u64, done: &AtomicU64) -> f32 {
        while let Some((number, clip)) = self.clips.front() {
            if *number > cancelled
                && let Some(s) = clip.get(self.at)
            {
                self.at += 1;
                self.last = *s;
                return *s;
            }
            done.fetch_max(*number, SeqCst);
            self.clips.pop_front();
            self.at = 0;
        }
        self.last *= 0.97;
        self.last
    }
}

/// A panic elsewhere must not silence the radio.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

enum Order {
    Begin(u64),
    End(u64),
    Play(u64, AudioClip),
    /// Forget the recording that `stop` interrupted.
    Discard,
    Devices(Option<String>, Option<String>),
}

/// Handle to the sound thread, which ends when this is dropped. No method waits for a device.
pub struct Audio {
    shared: Arc<Shared>,
    orders: Sender<Order>,
    events: Receiver<AudioEvent>,
    last_take: AtomicU64,
}

impl Audio {
    /// `None` is the system default. Opens nothing; a missing device comes as a `Problem`, now and at
    /// each use, and the other one keeps working.
    pub fn start(input: Option<&str>, output: Option<&str>) -> Result<Audio, String> {
        let shared = Arc::<Shared>::default();
        let (orders, orders_rx) = channel();
        let (events_tx, events) = channel();
        let worker = Worker {
            input: input.map(Into::into),
            output: output.map(Into::into),
            shared: shared.clone(),
            events: events_tx,
        };
        thread::Builder::new()
            .name("audio".into())
            .spawn(move || worker.run(&orders_rx))
            .map_err(|e| format!("Não foi possível iniciar o som: {e}"))?;
        Ok(Audio {
            shared,
            orders,
            events,
            last_take: AtomicU64::new(0),
        })
    }

    pub fn poll(&self) -> Vec<AudioEvent> {
        self.events.try_iter().collect()
    }

    /// Tell the pilot to talk only when `capturing` turns true.
    pub fn begin_capture(&self) {
        let take = self.last_take.fetch_add(1, SeqCst) + 1;
        self.shared.take.store(take, SeqCst);
        self.order(Order::Begin(take));
    }

    /// Stops recording now; `Captured` follows, unless `stop` had already cancelled the capture.
    pub fn end_capture(&self) {
        let take = self.shared.take.swap(0, SeqCst);
        if take != 0 {
            self.order(Order::End(take));
        }
    }

    /// The first sample of this capture has arrived: nothing said from now on is lost.
    pub fn capturing(&self) -> bool {
        let take = self.shared.take.load(SeqCst);
        take != 0 && self.shared.heard.load(SeqCst) == take
    }

    /// Queues a clip after the ones already waiting.
    pub fn play(&self, clip: AudioClip) {
        let number = self.shared.queued.fetch_add(1, SeqCst) + 1;
        self.order(Order::Play(number, clip));
    }

    /// Silence from the next block on, whatever the thread is doing. Drops everything queued and
    /// cancels a capture in progress.
    pub fn stop(&self) {
        self.shared.cancel(self.shared.queued.load(SeqCst));
        self.shared.take.store(0, SeqCst);
        self.order(Order::Discard);
    }

    /// Changing a device drops what it was playing or recording.
    pub fn set_devices(&self, input: Option<&str>, output: Option<&str>) {
        self.order(Order::Devices(
            input.map(Into::into),
            output.map(Into::into),
        ));
    }

    /// Something is playing or waiting to play.
    pub fn busy(&self) -> bool {
        self.shared.done.load(SeqCst) < self.shared.queued.load(SeqCst)
    }

    /// Loudest recent sample, 0 to 1, of the microphone or the loudspeaker.
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Relaxed)).min(1.0)
    }

    fn order(&self, order: Order) {
        let _ = self.orders.send(order);
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        // The thread may be busy opening a device: it closes everything when it sees the end.
        self.stop();
    }
}

struct Worker {
    input: Option<String>,
    output: Option<String>,
    shared: Arc<Shared>,
    events: Sender<AudioEvent>,
}

/// Open devices with their sample rates. They live on the thread's stack.
#[derive(Default)]
struct Open {
    capture: Option<(Stream, u32)>,
    /// Since when the microphone is open without use.
    unused_since: Option<Instant>,
    /// Closed after about a second of silence.
    playback: Option<(Stream, u32)>,
    /// Last clip handed to the output and not yet announced as finished; 0 is none.
    playing: u64,
}

impl Worker {
    fn run(mut self, orders: &Receiver<Order>) {
        let mut open = Open::default();
        self.check(true, true);
        loop {
            let order = if open.capture.is_none() && open.playback.is_none() {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            } else {
                orders.recv_timeout(CARE)
            };
            match order {
                Ok(order) => self.obey(order, &mut open),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.care(&mut open);
        }
    }

    fn obey(&mut self, order: Order, open: &mut Open) {
        match order {
            Order::Begin(take) => {
                // Already released or stopped: not worth opening.
                if self.shared.take.load(SeqCst) != take {
                    return;
                }
                if open.capture.is_none() {
                    match self.open_input() {
                        Ok(capture) => open.capture = Some(capture),
                        Err(why) => return self.problem(why),
                    }
                }
                let rate = open.capture.as_ref().map_or(0, |(_, rate)| *rate);
                *lock(&self.shared.captured) = Captured {
                    take,
                    rate,
                    samples: Vec::new(),
                };
            }
            Order::End(take) => {
                let mut captured = lock(&self.shared.captured);
                let recorded = if captured.take == take {
                    std::mem::take(&mut *captured)
                } else {
                    Captured::default()
                };
                self.shared.set_level(0.0);
                drop(captured);
                let voice = dsp::resample(&recorded.samples, recorded.rate, VOICE_RATE);
                self.send(AudioEvent::Captured(dsp::to_i16(&voice)));
            }
            Order::Play(number, clip) => self.play(number, &clip, open),
            Order::Discard => {
                let mut captured = lock(&self.shared.captured);
                if captured.take != self.shared.take.load(SeqCst) {
                    *captured = Captured::default();
                    self.shared.set_level(0.0);
                }
            }
            Order::Devices(input, output) => {
                let changed = (input != self.input, output != self.output);
                (self.input, self.output) = (input, output);
                if changed.0 {
                    open.capture = None;
                }
                if changed.1 {
                    self.close_output(open);
                }
                self.check(changed.0, changed.1);
            }
        }
    }

    fn play(&self, number: u64, clip: &AudioClip, open: &mut Open) {
        let stopped = || self.shared.cancelled.load(SeqCst) >= number;
        if stopped() {
            return;
        }
        if open.playback.is_none() {
            match self.open_output() {
                Ok(playback) => open.playback = Some(playback),
                Err(why) => {
                    self.shared.done.fetch_max(number, SeqCst);
                    return self.problem(why);
                }
            }
        }
        let Some((_, rate)) = &open.playback else {
            return;
        };
        let ready = render(clip, *rate);
        if !stopped() {
            lock(&self.shared.queue).clips.push_back((number, ready));
            self.shared.dry_frames.store(0, Relaxed);
            open.playing = number;
        }
    }

    /// Announces the end of the speech, notices lost devices and closes the unused ones.
    fn care(&self, open: &mut Open) {
        let shared = &self.shared;
        if open.playing != 0 && shared.done.load(SeqCst) >= open.playing {
            if shared.cancelled.load(SeqCst) >= open.playing {
                open.playing = 0;
            } else if shared.queued.load(SeqCst) == open.playing {
                open.playing = 0;
                self.send(AudioEvent::Finished);
            }
        }

        if open.capture.is_some() && shared.input_lost.load(Relaxed) {
            open.capture = None;
            if shared.take.load(SeqCst) != 0 {
                self.problem("O microfone parou de funcionar.".into());
            }
        }
        if shared.take.load(SeqCst) != 0 || open.capture.is_none() {
            open.unused_since = None;
        } else if open.unused_since.get_or_insert_with(Instant::now).elapsed() >= KEEP_OPEN {
            open.capture = None;
        }

        if let Some((_, rate)) = &open.playback {
            let unused = shared.dry_frames.load(Relaxed) > *rate;
            if shared.output_lost.load(Relaxed) {
                let interrupted = open.playing != 0;
                self.close_output(open);
                if interrupted {
                    self.problem("A saída de som parou de funcionar.".into());
                }
            } else if unused {
                self.close_output(open);
            }
        }
    }

    /// Drops the clips already handed to the output, never the ones still in the orders.
    fn close_output(&self, open: &mut Open) {
        open.playback = None;
        self.shared.cancel(open.playing);
        open.playing = 0;
        *lock(&self.shared.queue) = Queue::default();
        self.shared.set_level(0.0);
    }

    fn check(&self, input: bool, output: bool) {
        if input && let Err(why) = find_input(self.input.as_deref()) {
            self.problem(why);
        }
        if output && let Err(why) = find_output(self.output.as_deref()) {
            self.problem(why);
        }
    }

    fn problem(&self, why: String) {
        self.send(AudioEvent::Problem(why));
    }

    fn send(&self, event: AudioEvent) {
        let _ = self.events.send(event);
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
            let take = shared.take.load(SeqCst);
            if take == 0 || take != captured.take {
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
            shared.heard.store(take, SeqCst);
            shared.set_level(peak);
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
            let cancelled = shared.cancelled.load(SeqCst);
            let mut peak = 0.0f32;
            for frame in data.chunks_exact_mut(channels) {
                let s = queue.next(cancelled, &shared.done);
                peak = peak.max(s.abs());
                // Front left and right only.
                for (c, out) in frame.iter_mut().enumerate() {
                    *out = T::from_sample(if c < 2 { s } else { 0.0 });
                }
            }
            shared.set_level(peak);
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
        let (mut q, done) = (Queue::default(), AtomicU64::new(0));
        let clips = [
            (1, vec![0.1, 0.2]),
            (2, vec![]),
            (3, vec![0.3, 0.9]),
            (4, vec![0.4]),
        ];
        q.clips.extend(clips);
        assert_eq!([(); 3].map(|()| q.next(0, &done)), [0.1, 0.2, 0.3]);
        assert_eq!(done.load(SeqCst), 2);
        // Stopped: clips up to 4 are silent, a later one plays.
        let after: Vec<f32> = (0..480).map(|_| q.next(4, &done)).collect();
        assert!(after[0] < 0.3 && after[0] > 0.25);
        assert!(after[479] < 1e-6);
        assert_eq!(done.load(SeqCst), 4);
        q.clips.push_back((5, vec![0.5]));
        assert_eq!(q.next(4, &done), 0.5);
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

    /// The goal is 5 ms; the margin is for a loaded machine. Opening a device takes hundreds.
    fn quick(what: &str, call: impl FnOnce()) {
        let start = Instant::now();
        call();
        let took = start.elapsed();
        assert!(took < Duration::from_millis(50), "{what} took {took:?}");
    }

    /// Time until `ready`, or `None` after 5 s.
    fn wait(ready: impl Fn() -> bool) -> Option<Duration> {
        let start = Instant::now();
        while !ready() {
            if start.elapsed() > Duration::from_secs(5) {
                return None;
            }
            thread::sleep(Duration::from_millis(1));
        }
        Some(start.elapsed())
    }

    fn next_event(audio: &Audio) -> AudioEvent {
        audio.events.recv_timeout(Duration::from_secs(5)).unwrap()
    }

    #[test]
    fn missing_devices_are_reported_and_nothing_hangs() {
        let audio = Audio::start(Some("no such device"), Some("no such device")).unwrap();
        for _ in 0..2 {
            assert!(matches!(next_event(&audio), AudioEvent::Problem(_)));
        }
        audio.play(clip(vec![0; 100]));
        assert!(matches!(next_event(&audio), AudioEvent::Problem(_)));
        assert!(!audio.busy());
        audio.begin_capture();
        assert!(matches!(next_event(&audio), AudioEvent::Problem(_)));
        assert!(!audio.capturing());
        audio.end_capture();
        assert_eq!(next_event(&audio), AudioEvent::Captured(vec![]));
        audio.end_capture();
        audio.begin_capture();
        audio.stop();
        audio.end_capture();
        thread::sleep(Duration::from_millis(100));
        assert!(
            !audio
                .poll()
                .iter()
                .any(|e| matches!(e, AudioEvent::Captured(_)))
        );
    }

    /// Uses the real microphone, if any; the recording is thrown away. Prints the times.
    #[test]
    fn microphone() {
        let audio = Audio::start(None, None).unwrap();
        for state in ["closed", "open"] {
            quick("begin_capture", || audio.begin_capture());
            let Some(first) = wait(|| audio.capturing()) else {
                return println!("no microphone: {:?}", audio.poll());
            };
            println!("microphone {state}: first sample after {first:?}");
            quick("end_capture", || audio.end_capture());
            assert!(!audio.capturing());
            let AudioEvent::Captured(voice) = next_event(&audio) else {
                panic!("expected the recording");
            };
            assert!(voice.len() < 6 * VOICE_RATE as usize);
            // Still open, but nothing is kept.
            thread::sleep(Duration::from_millis(50));
            assert!(lock(&audio.shared.captured).samples.is_empty());
        }
        audio.begin_capture();
        assert!(wait(|| audio.capturing()).is_some());
        quick("stop", || audio.stop());
        assert!(!audio.capturing());
        audio.end_capture();
        assert!(wait(|| lock(&audio.shared.captured).take == 0).is_some());
        assert_eq!(audio.poll(), []);
    }

    /// Uses the real loudspeaker, if any, with silent clips. Prints the times.
    #[test]
    fn loudspeaker() {
        let audio = Audio::start(None, None).unwrap();
        let playing = || lock(&audio.shared.queue).at > 0;
        for state in ["closed", "open"] {
            quick("play", || audio.play(clip(vec![0; 240_000])));
            assert!(audio.busy());
            let Some(first) = wait(playing) else {
                return println!("no loudspeaker: {:?}", audio.poll());
            };
            println!("loudspeaker {state}: playing after {first:?}");
            quick("stop", || audio.stop());
            assert!(!audio.busy());
            let silence = wait(|| audio.shared.dry_frames.load(Relaxed) > 0).unwrap();
            println!("stop: silent block after {silence:?}");
        }
        // Stopped while still in the orders: never heard.
        audio.play(clip(vec![0; 240_000]));
        audio.stop();
        audio.play(clip(vec![0; 2400]));
        assert_eq!(next_event(&audio), AudioEvent::Finished);
        assert!(!audio.busy());
        assert_eq!(audio.poll(), []);
    }
}
