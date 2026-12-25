//! Voice in and out: push-to-talk, recognition, and one speech at a time, never over the pilot.

use std::collections::VecDeque;
use std::sync::mpsc::TryRecvError;

use atc_contracts::atc::{Callsign, Lang, Profile, Speaker, Station};
use atc_contracts::geo::distance_nm;
use atc_contracts::ui::{PttKind, VoiceStatus};
use atc_contracts::voice::VoiceReply;
use atc_engine::{PilotTx, TurnPlan, TxFrom};
use atc_phrase::{Parsed, PilotRequest, RenderCtx, hints, parse, pilot_request};

use super::deps::{Install, Voice};
use super::{MAX_VOICE_SCALE, Session};
use crate::audio::{AudioClip, AudioEvent, Radio};
use crate::ptt::PttEvent;
use crate::speakable::{speakable, with_pauses};

/// Below this the transmission does not go out. An unknown request never gets over 0.3.
const MIN_CONFIDENCE: f32 = 0.5;
/// 0.3 s at 16 kHz: a touch on the button.
const MIN_SAMPLES: usize = 4_800;
/// The recording must arrive within this real time after the button is released.
const CAPTURE_WAIT_S: f64 = 5.0;
/// Distance where the radio effect is the strongest.
// shortcut: one range for every station, use the station's own once the directory gives it.
const FAR_NM: f64 = 60.0;
/// Voice of the PM, fixed like the ones of the stations.
const PM: &str = "PM";

struct Speech {
    text: String,
    lang: Lang,
    /// Chooses the voice.
    who: String,
    /// `None` on the intercom.
    station: Option<Station>,
}

/// One crew sentence that went through the voice and back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub said: String,
    pub heard: String,
    /// Same request, same values and same call sign.
    pub understood: bool,
}

/// The crew's sentences go to the engine only as the recogniser heard them.
#[derive(Default)]
pub(super) struct Relay {
    waiting: Option<(u64, String)>,
    heard: Vec<Heard>,
}

#[derive(Default)]
pub(super) struct Talk {
    last_id: u64,
    /// The voice files of the language of this flight are on the disk.
    installed: bool,
    /// The same for the profile chosen in the settings, which may be for the next flight.
    chosen_installed: bool,
    downloading: Option<u8>,
    held: Option<PttKind>,
    /// Released buttons whose recording has not arrived, and until when to wait.
    captures: VecDeque<(PttKind, f64)>,
    /// Being recognised.
    hearing: Vec<(u64, PttKind)>,
    waiting: VecDeque<Speech>,
    synth: Option<(u64, Speech)>,
    ready: Option<(AudioClip, Option<Station>)>,
    /// Station of the last clip given to the loudspeaker.
    playing: Option<Station>,
    told_fast: bool,
    told_broken: bool,
    /// The voice was started again by hand and did not speak since.
    retried: bool,
    /// The microphone gave a problem, already told, in this press of the button.
    mic_failed: bool,
    /// An instruction was waiting for its readback at the last look.
    owed: bool,
    /// The last call of the crew that a voice said, written.
    pub(super) crew_said: String,
    pub(super) relay: Option<Relay>,
}

fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Voice (10), speed (0.95 to 1.10) and pitch (0.95 to 1.05): always the same for the same id.
fn voice_of(id: &str) -> (u32, f32, f32) {
    let h = fnv1a(id);
    let voice = (h % 10) as u32;
    let speed = 0.95 + (h / 10 % 16) as f32 * 0.01;
    let pitch = 0.95 + (h / 160 % 11) as f32 * 0.01;
    (voice, speed, pitch)
}

impl Session {
    fn next_id(&mut self) -> u64 {
        self.talk.last_id += 1;
        self.talk.last_id
    }

    /// The pilot is talking or being understood, or a voice is about to sound or sounding.
    pub(super) fn busy(&self) -> bool {
        let t = &self.talk;
        self.pilot_has_the_turn()
            || self.thinking.is_some()
            || !t.waiting.is_empty()
            || t.synth.is_some()
            || t.ready.is_some()
            || self.deps.audio.as_ref().is_some_and(|a| a.busy())
    }

    fn pilot_has_the_turn(&self) -> bool {
        let t = &self.talk;
        t.held.is_some() || !t.captures.is_empty() || !t.hearing.is_empty()
    }

    fn voice_works(&self) -> bool {
        let up = |v: &dyn Voice| !matches!(v.status(), VoiceStatus::Unavailable(_));
        self.talk.installed
            && self.talk.downloading.is_none()
            && self.deps.voice.as_deref().is_some_and(up)
            && self.deps.audio.is_some()
    }

    pub(super) fn check_voice(&mut self) {
        let voice = self.deps.voice.as_ref();
        let has = |lang| voice.is_some_and(|v| v.installed(lang));
        self.talk.installed = has(self.profile.lang());
        self.talk.chosen_installed = has(self.settings.profile.lang());
    }

    /// Loading the recogniser takes seconds, so it starts before the pilot needs it.
    pub(super) fn warm_up(&mut self) {
        let lang = self.profile.lang();
        if self.crew() || self.guard.stopped() || !self.voice_works() {
            return;
        }
        if let Some(v) = &mut self.deps.voice {
            v.warm_up(lang);
        }
    }

    pub(super) fn install_voice(&mut self, lang: Lang) {
        self.silence();
        let Some(v) = &mut self.deps.voice else {
            return self.notify("O programa de voz não está disponível.");
        };
        // The files are there and only the program failed: starting it again is enough, once.
        let failed = matches!(v.status(), VoiceStatus::Unavailable(_));
        if failed && v.installed(lang) && !std::mem::replace(&mut self.talk.retried, true) {
            return self.retry_voice();
        }
        match v.install(lang) {
            Ok(()) => self.talk.downloading = Some(0),
            Err(why) => self.notify(&why),
        }
    }

    /// A new flight gives a voice that had failed another chance.
    pub(super) fn retry_voice(&mut self) {
        self.talk.told_broken = false;
        if let Some(v) = &mut self.deps.voice {
            v.retry();
        }
        self.check_voice();
        self.warm_up();
    }

    pub(super) fn voice_status(&self) -> VoiceStatus {
        let t = &self.talk;
        if let Some(percent) = t.downloading {
            return VoiceStatus::Downloading(percent);
        }
        let Some(voice) = self.deps.voice.as_ref().filter(|_| t.chosen_installed) else {
            return VoiceStatus::NotInstalled;
        };
        let audio = self.deps.audio.as_ref();
        match voice.status() {
            s @ VoiceStatus::Unavailable(_) => s,
            // Before the microphone really records, the first words would be lost.
            _ if audio.is_some_and(|a| a.capturing()) => VoiceStatus::Listening,
            _ if t.held.is_some() => VoiceStatus::Loading,
            VoiceStatus::Loading => VoiceStatus::Loading,
            _ if self.pilot_has_the_turn() => VoiceStatus::Transcribing,
            _ if audio.is_some_and(|a| a.busy()) => VoiceStatus::Speaking,
            s => s,
        }
    }

    pub(super) fn poll_ptt(&mut self) {
        if let Some((kind, rx)) = &self.capture {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => {}
                Ok(Some(binding)) => {
                    self.captured = Some((*kind, binding));
                    self.capture = None;
                }
                Ok(None) | Err(_) => self.capture = None,
            }
        }
        let events = self.deps.ptt.as_ref().map(|p| p.poll());
        for e in events.into_iter().flatten() {
            match e {
                PttEvent::Down(kind) => self.ptt_down(kind),
                PttEvent::Up => self.ptt_up(None),
            }
        }
    }

    pub(super) fn ptt_down(&mut self, kind: PttKind) {
        if self.talk.held.is_some() {
            return;
        }
        if self.guard.stopped() {
            return self.notify("Está tudo parado. Clique em Retomar para falar.");
        }
        if !self.voice_works() {
            return self.notify("A voz não está pronta. Escreva a mensagem na caixa de texto.");
        }
        self.finish_thinking(None);
        self.talk.held = Some(kind);
        self.talk.mic_failed = false;
        self.talk.playing = None;
        let lang = self.profile.lang();
        self.engine.pilot_talking();
        if let Some(audio) = &mut self.deps.audio {
            audio.stop();
            audio.begin_capture();
        }
        if let Some(voice) = &mut self.deps.voice {
            voice.warm_up(lang);
        }
    }

    /// `None` releases whichever is held.
    pub(super) fn ptt_up(&mut self, kind: Option<PttKind>) {
        let Some(held) = self.talk.held.filter(|h| kind.is_none_or(|k| k == *h)) else {
            return;
        };
        self.talk.held = None;
        if let Some(audio) = &mut self.deps.audio {
            audio.end_capture();
        }
        let until = self.real.unwrap_or(0.0) + CAPTURE_WAIT_S;
        self.talk.captures.push_back((held, until));
    }

    pub(super) fn poll_audio(&mut self) {
        let events = self.deps.audio.as_mut().map(|a| a.poll());
        for e in events.into_iter().flatten() {
            match e {
                AudioEvent::Captured(pcm) => {
                    if let Some((kind, _)) = self.talk.captures.pop_front() {
                        self.captured_speech(kind, &pcm);
                    }
                }
                AudioEvent::Problem(why) => {
                    self.talk.mic_failed |=
                        self.talk.held.is_some() || !self.talk.captures.is_empty();
                    self.notify(&why);
                }
                AudioEvent::Finished => {}
            }
        }
        let now = self.real.unwrap_or(0.0);
        if self.talk.captures.front().is_some_and(|c| c.1 < now) {
            self.talk.captures.pop_front();
            self.not_understood();
        }
    }

    fn captured_speech(&mut self, kind: PttKind, pcm: &[i16]) {
        if pcm.is_empty() && self.talk.mic_failed {
            return;
        }
        if pcm.len() < MIN_SAMPLES {
            return self.not_understood();
        }
        let id = self.next_id();
        let (lang, words) = (self.profile.lang(), self.hints());
        if let Some(voice) = &mut self.deps.voice {
            voice.transcribe(id, lang, words, pcm);
            self.talk.hearing.push((id, kind));
        }
    }

    /// Only the proper names. Measured: with the whole vocabulary the recogniser dropped part of
    /// "zulu zulu delta mike oscar" in 9 of 10 sentences, and in none with the names alone.
    fn hints(&self) -> Vec<String> {
        let ctx = self.scene.world().map(|w| self.engine.parse_ctx(&w));
        let ctx = ctx.unwrap_or_default();
        let mut all = hints(&ctx, self.profile.lang());
        all.retain(|h| ctx.stations.contains(h) || ctx.names.contains(h));
        all
    }

    pub(super) fn callsign(&self) -> Option<Callsign> {
        self.engine.parse_ctx(&self.scene.world()?).callsign
    }

    fn not_understood(&mut self) {
        self.say_intercom("Não entendi. Pode repetir?");
    }

    pub(super) fn poll_voice(&mut self) {
        let now = self.real.unwrap_or(0.0);
        let Some(voice) = &mut self.deps.voice else {
            return;
        };
        voice.tick(now);
        let replies = voice.poll();
        match voice.installing() {
            None => {}
            Some(Install::Percent(p)) => self.talk.downloading = Some(p),
            Some(end) => {
                self.talk.downloading = None;
                self.talk.told_broken = false;
                self.check_voice();
                self.notify(if end == Install::Done {
                    "Voz instalada."
                } else {
                    "Não consegui baixar a voz. Confira a internet e o espaço em disco e tente de novo."
                });
                self.warm_up();
            }
        }
        for (reply, pcm) in replies {
            match reply {
                VoiceReply::Ready { .. } => {}
                VoiceReply::Audio { id, rate, .. } => self.spoken(id, pcm, rate),
                VoiceReply::Transcript { id, text, .. } => self.recognised(id, text.trim()),
                VoiceReply::Error { id, .. } => self.voice_failed(id),
            }
        }
    }

    fn voice_failed(&mut self, id: Option<u64>) {
        let Some(id) = id else {
            return;
        };
        if self.talk.synth.take_if(|s| s.0 == id).is_some() {
            // The sentence is already in the conversation.
            self.tell_broken();
        } else if let Some(i) = self.talk.hearing.iter().position(|h| h.0 == id) {
            self.talk.hearing.remove(i);
            self.notify("A voz falhou e não consegui entender você. Escreva a mensagem.");
        } else if let Some(relay) = &mut self.talk.relay
            && let Some((_, said)) = relay.waiting.take_if(|w| w.0 == id)
        {
            relay.heard.push(Heard {
                said,
                heard: String::new(),
                understood: false,
            });
        }
    }

    fn tell_broken(&mut self) {
        if !std::mem::replace(&mut self.talk.told_broken, true) {
            self.notify(
                "A voz falhou. O voo continua por texto. Para ligar a voz de novo, abra Configurações.",
            );
        }
    }

    fn recognised(&mut self, id: u64, text: &str) {
        let text = &*mend(text);
        if let Some(relay) = &mut self.talk.relay
            && let Some((_, said)) = relay.waiting.take_if(|w| w.0 == id)
        {
            return self.relay_heard(said, text);
        }
        let Some(i) = self.talk.hearing.iter().position(|h| h.0 == id) else {
            return;
        };
        match self.talk.hearing.remove(i).1 {
            _ if text.is_empty() => self.not_understood(),
            PttKind::Intercom => self.intercom(text),
            PttKind::Radio if self.confidence(text) < MIN_CONFIDENCE => {
                self.say_intercom(&format!("Só ouvi: \"{text}\". Não entendi. Pode repetir?"));
            }
            PttKind::Radio => self.transmit(text, TxFrom::Pilot, false),
        }
    }

    fn parsed(&self, text: &str) -> Option<Parsed> {
        let ctx = self.engine.parse_ctx(&self.scene.world()?);
        Some(parse(text, self.profile.lang(), &ctx))
    }

    fn confidence(&self, text: &str) -> f32 {
        // Without a simulator, `transmit` says so.
        self.parsed(text).map_or(1.0, |p| p.confidence)
    }

    /// One transmission on the selected radio; `voiced` when the PM's voice still has to say it.
    pub(super) fn transmit(&mut self, text: &str, from: TxFrom, voiced: bool) {
        // An earlier turn still with the AI ends first, in the engine's own words.
        self.finish_thinking(None);
        let who = match from {
            TxFrom::Pilot => Speaker::Pilot,
            TxFrom::Pm => Speaker::Pm,
        };
        let com = self.scene.radios.transmitter.unwrap_or(1);
        let radio = self.scene.radios.com.iter().find(|r| r.index == com);
        self.write(who, radio.map(|r| r.active), text);
        if voiced {
            let words = self.crew_words(text);
            self.enqueue(Speech {
                text: words,
                lang: self.profile.lang(),
                who: PM.into(),
                station: None,
            });
        }
        let Some(w) = self.scene.world() else {
            return self.notify("Ainda não há conexão com o simulador: ninguém ouviu.");
        };
        let tx = PilotTx {
            text: text.into(),
            from,
            com,
            low_confidence: false,
        };
        let plan = self.engine.plan_turn(&w, &tx);
        if !self.think(text, &plan) {
            self.answer(&plan, plan.default, None);
        }
    }

    /// Needed even without an answer to give: the readback takes effect here.
    pub(super) fn answer(&mut self, plan: &TurnPlan, option: usize, text: Option<String>) {
        if let Some(w) = self.scene.world() {
            let outs = self.engine.apply(&w, plan, option, text);
            self.hear(outs);
        }
    }

    /// The button that asks the controller to say it again.
    pub(super) fn ask_repeat(&mut self) {
        let (Some(station), Some(callsign)) = (self.engine.view().active, self.callsign()) else {
            return self.notify("Nenhum controlador falou com você ainda.");
        };
        let ctx = RenderCtx {
            callsign: &callsign,
            station: &station,
            profile: self.profile,
            transition_alt_ft: self.settings.transition_alt_ft,
            seed: 0,
            first_contact: false,
        };
        let text = pilot_request(&PilotRequest::SayAgain, &ctx).written;
        self.transmit(&text, TxFrom::Pilot, false);
    }

    pub(super) fn say_intercom(&mut self, text: &str) {
        self.write(Speaker::Intercom, None, text);
        self.enqueue(Speech {
            text: speakable(text, Profile::DeceaPt, self.callsign().as_ref()),
            lang: Lang::Pt,
            who: PM.into(),
            station: None,
        });
    }

    pub(super) fn say_station(&mut self, station: &Station, spoken: String) {
        self.enqueue(Speech {
            text: spoken,
            lang: self.profile.lang(),
            who: station.id.clone(),
            station: Some(station.clone()),
        });
    }

    fn enqueue(&mut self, speech: Speech) {
        // With the voice gone the queue is emptied, and the pilot told, by `pump_speech`.
        if self.talk.installed
            && self.deps.audio.is_some()
            && !self.guard.stopped()
            && self.pace() <= MAX_VOICE_SCALE
            && self.talk.relay.is_none()
        {
            self.talk.waiting.push_back(speech);
        }
    }

    pub(super) fn check_speed(&mut self) {
        if self.scale <= MAX_VOICE_SCALE {
            return;
        }
        self.hush();
        if self.voice_works() && !self.talk.told_fast {
            self.talk.told_fast = true;
            self.notify("Acima de 2 vezes a velocidade não há voz: acompanhe pelo texto.");
        }
    }

    /// Nothing sounds, and nothing that was going to sound will.
    fn hush(&mut self) {
        self.talk.waiting.clear();
        self.talk.synth = None;
        self.talk.ready = None;
        self.talk.playing = None;
        if let Some(audio) = &mut self.deps.audio
            && audio.busy()
        {
            audio.stop();
        }
    }

    /// Also drops what the pilot was saying.
    pub(super) fn silence(&mut self) {
        self.hush();
        self.talk.held = None;
        self.talk.captures.clear();
        self.talk.hearing.clear();
        if let Some(audio) = &mut self.deps.audio {
            audio.stop();
        }
    }

    /// A station nobody is tuned to any more goes quiet at once.
    pub(super) fn left_frequency(&mut self) {
        let coms = &self.scene.radios.com;
        let gone = |s: &Station| !coms.iter().any(|r| r.active == s.freq);
        let t = &mut self.talk;
        t.waiting.retain(|s| !s.station.as_ref().is_some_and(gone));
        t.synth.take_if(|s| s.1.station.as_ref().is_some_and(gone));
        t.ready.take_if(|r| r.1.as_ref().is_some_and(gone));
        // With the button down the sound is off already, and stopping would lose the recording.
        if t.playing.take_if(|s| gone(s)).is_some()
            && t.held.is_none()
            && let Some(audio) = &mut self.deps.audio
        {
            audio.stop();
        }
    }

    /// Synthesises one sentence ahead and plays one at a time, only while the pilot is quiet.
    pub(super) fn pump_speech(&mut self) {
        let owed = self.engine.view().pending.is_some();
        if std::mem::replace(&mut self.talk.owed, owed) != owed && owed {
            self.warm_up();
        }
        if self.pilot_has_the_turn() {
            return;
        }
        if !self.voice_works() && !self.talk.waiting.is_empty() {
            self.talk.waiting.clear();
            self.tell_broken();
        }
        if let Some(audio) = &mut self.deps.audio
            && !audio.busy()
        {
            self.talk.playing = None;
            if let Some((clip, station)) = self.talk.ready.take() {
                audio.play(clip);
                self.talk.playing = station;
            }
        }
        if self.talk.synth.is_none()
            && self.talk.ready.is_none()
            && let Some(speech) = self.talk.waiting.pop_front()
        {
            let id = self.next_id();
            let (voice, speed, _) = voice_of(&speech.who);
            if let Some(v) = &mut self.deps.voice {
                v.speak(id, speech.lang, voice, speed, speech.text.clone());
                self.talk.synth = Some((id, speech));
            }
        }
    }

    fn spoken(&mut self, id: u64, pcm: Vec<i16>, rate: u32) {
        let relay = self.talk.relay.as_ref().and_then(|r| r.waiting.as_ref());
        if relay.is_some_and(|w| w.0 == id) {
            return self.relay_spoken(&pcm, rate);
        }
        let Some((_, speech)) = self.talk.synth.take_if(|s| s.0 == id) else {
            return;
        };
        let here = self.scene.ac.as_ref().map(|a| a.pos);
        let effect = speech.station.as_ref().map(|s| Radio {
            strength: self.settings.radio_effect,
            distance_ratio: (here.map_or(0.0, |p| distance_nm(p, s.pos)) / FAR_NM).min(1.0) as f32,
        });
        let clip = AudioClip {
            pcm,
            rate,
            pitch: voice_of(&speech.who).2,
            effect,
            volume: self.settings.volume,
        };
        self.talk.ready = Some((clip, speech.station));
        self.talk.retried = false;
    }

    /// From now on what the crew says is synthesised, recognised, and only then transmitted.
    /// Needs no sound device. Do not advance the clock while `relaying`.
    pub fn relay_crew(&mut self) {
        self.talk.relay = Some(Relay::default());
    }

    pub fn relaying(&self) -> bool {
        let relay = self.talk.relay.as_ref();
        relay.is_some_and(|r| r.waiting.is_some())
    }

    pub fn relayed(&self) -> &[Heard] {
        self.talk.relay.as_ref().map_or(&[], |r| &r.heard)
    }

    /// The same call again means that the controller did not understand it: slower this time.
    fn crew_words(&mut self, text: &str) -> String {
        let words = speakable(text, self.profile, self.callsign().as_ref());
        if self.talk.crew_said == text {
            return with_pauses(&words);
        }
        self.talk.crew_said = text.into();
        words
    }

    pub(super) fn relay(&mut self, text: String) {
        let id = self.next_id();
        let spoken = self.crew_words(&text);
        let (voice, speed, _) = voice_of(PM);
        let lang = self.profile.lang();
        if let (Some(v), Some(relay)) = (&mut self.deps.voice, &mut self.talk.relay) {
            v.speak(id, lang, voice, speed, spoken);
            relay.waiting = Some((id, text));
        }
    }

    fn relay_spoken(&mut self, pcm: &[i16], rate: u32) {
        let id = self.next_id();
        let (lang, words) = (self.profile.lang(), self.hints());
        if let (Some(v), Some(relay)) = (&mut self.deps.voice, &mut self.talk.relay)
            && let Some(waiting) = &mut relay.waiting
        {
            waiting.0 = id;
            // A microphone always records some quiet around the words; without it the last one is lost.
            let quiet = [0; 8_000];
            let pcm = [&quiet[..], &to_16k(pcm, rate), &quiet].concat();
            v.transcribe(id, lang, words, &pcm);
        }
    }

    fn relay_heard(&mut self, said: String, heard: &str) {
        let key = |p: Parsed| {
            let mut items: Vec<String> = p.items.iter().map(|i| format!("{i:?}")).collect();
            items.sort();
            items.dedup();
            (p.intent, items, p.callsign, p.info_letter)
        };
        let understood = self.parsed(&said).map(key) == self.parsed(heard).map(key);
        if let Some(relay) = &mut self.talk.relay {
            relay.heard.push(Heard {
                said,
                heard: heard.into(),
                understood,
            });
        }
        if heard.is_empty() || self.confidence(heard) < MIN_CONFIDENCE {
            return self.not_understood();
        }
        self.transmit(heard, TxFrom::Pm, false);
    }
}

/// What this recogniser systematically gets wrong inside numbers, only where nothing else fits:
/// "nine or thousand" is "niner thousand", and it swallows a repeated digit, so that "one niner
/// decimal six" is 119.6, since the air band starts at 118.
fn mend(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    let is = |i: usize, all: &[&str]| {
        let word = words.get(i).map(|w| w.to_lowercase());
        word.is_some_and(|w| all.contains(&w.trim_end_matches([',', '.'])))
    };
    let number = "zero one two three four five six seven eight nine niner hundred thousand twenty \
                  um dois tres três quatro cinco seis meia sete oito nove cento";
    let number: Vec<&str> = number.split(' ').collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let split = is(i, &["nine"]) && is(i + 1, &["or"]);
        if split && is(i + 2, &["thousand", "hundred", "decimal", "point"]) {
            out.push("niner");
            i += 2;
            continue;
        }
        let starts = is(i, &["one", "um"]) && (i == 0 || !is(i - 1, &number));
        let nine_or =
            is(i + 1, &["nine"]) && is(i + 2, &["or"]) && is(i + 3, &["decimal", "point"]);
        if starts
            && (nine_or
                || is(i + 1, &["eight", "nine", "niner", "oito", "nove"])
                    && is(i + 2, &["decimal", "point"]))
        {
            out.push(words[i]);
        }
        out.push(words[i]);
        i += 1;
    }
    out.join(" ")
}

/// Band-limited, by windowed sinc: the recogniser takes 16 kHz.
fn to_16k(pcm: &[i16], rate: u32) -> Vec<i16> {
    const LOBES: f64 = 8.0;
    let step = f64::from(rate) / 16_000.0;
    // Going up in rate, the band is the one of the input.
    let width = step.max(1.0);
    let n = (pcm.len() as f64 / step) as usize;
    let at = |i: usize| {
        let centre = i as f64 * step;
        let from = (centre - LOBES * width).ceil().max(0.0) as usize;
        let to = ((centre + LOBES * width) as usize).min(pcm.len().saturating_sub(1));
        let sum: f64 = (from..=to)
            .map(|k| {
                let t = (k as f64 - centre) / width;
                let a = std::f64::consts::PI * t;
                let sinc = if t.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                let window = 0.5 + 0.5 * (a / LOBES).cos();
                f64::from(pcm[k]) * sinc * window
            })
            .sum();
        (sum / width).round() as i16
    };
    (0..n).map(at).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_station_keeps_its_voice_and_stays_in_range() {
        let mut voices = std::collections::BTreeSet::new();
        for i in 0..200 {
            let id = format!("ZZAA:TOWER:{i}");
            let (voice, speed, pitch) = voice_of(&id);
            assert_eq!(voice_of(&id), (voice, speed, pitch));
            assert!(voice < 10 && (0.95..=1.101).contains(&speed), "{speed}");
            assert!((0.95..=1.051).contains(&pitch), "{pitch}");
            voices.insert(voice);
        }
        assert_eq!(voices.len(), 10);
    }

    #[test]
    fn numbers_are_mended_only_where_nothing_else_fits() {
        let fixed = mend("Climb to Nine or thousand feet, one nine or decimal one.");
        assert_eq!(
            fixed,
            "Climb to niner thousand feet, one one niner decimal one."
        );
        for same in [
            "runway nine or two seven",
            "one one eight decimal seven",
            "one two one decimal niner",
            "runway one eight, cleared to land",
        ] {
            assert_eq!(mend(same), same);
        }
        assert_eq!(mend("em um nove decimal, um"), "em um um nove decimal, um");
        assert_eq!(
            mend("Tower one eight point seven"),
            "Tower one one eight point seven"
        );
    }

    #[test]
    fn resampling_keeps_a_low_tone_and_removes_a_high_one() {
        let tone = |hz: f64| -> Vec<i16> {
            let w = std::f64::consts::TAU * hz / 44_100.0;
            (0..44_100)
                .map(|i| ((i as f64 * w).sin() * 10_000.0) as i16)
                .collect()
        };
        let peak = |x: &[i16]| x[1000..15_000].iter().map(|s| s.abs()).max().unwrap();
        let low = to_16k(&tone(1000.0), 44_100);
        assert_eq!(low.len(), 16_000);
        assert!((9_500..10_500).contains(&peak(&low)), "{}", peak(&low));
        assert!(peak(&to_16k(&tone(12_000.0), 44_100)) < 500);
        assert!(to_16k(&[], 44_100).is_empty());
    }
}
