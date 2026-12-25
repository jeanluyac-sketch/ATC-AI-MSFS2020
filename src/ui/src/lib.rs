//! Window of the application (ADR-0024). It only knows `UiModel` and `UiCommand`.

mod format;
mod map;
mod place;
mod step;

// The generated code needs lints the workspace denies.
#[allow(unsafe_code, clippy::all)]
mod generated {
    slint::include_modules!();
}

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use atc_contracts::atc::{Lang, Profile, Station};
use atc_contracts::geo::distance_nm;
use atc_contracts::sim::{FlightPlan, FlightRules};
use atc_contracts::ui::{
    AircraftSummary, ApiKey, Conn, ItemCheck, MapModel, MapOverlay, PttBinding, PttKind, Settings,
    Strip, StripState, UiCommand, UiModel, UiRadio, UiStation, WindowPlace,
};
use generated::*;
use place::Placer;
use slint::{
    ComponentHandle, LogicalSize, Model, ModelRc, SharedString, Timer, TimerMode, VecModel,
};
use step::Step;

/// Credits of the voices, one paragraph each, shown in "Sobre"; same content as `CREDITOS.txt` of `atc-voice`.
pub const VOICE_CREDITS: &[&str] = &[
    "Os arquivos de voz são baixados dos lançamentos oficiais do projeto sherpa-onnx, que também converteu os modelos (int8).",
    "Biblioteca: sherpa-onnx 2.0.4\nOrigem: https://github.com/k2-fsa/sherpa-onnx\nLicença: Apache-2.0. Inclui ONNX Runtime, da Microsoft (https://github.com/microsoft/onnxruntime), licença MIT.",
    "Fala dos controladores e do copiloto, em inglês e português: Supertonic 2, de Supertone Inc.\nOrigem: https://huggingface.co/Supertone/supertonic-2\nLicença: OpenRAIL (modelo) e MIT (código).",
    "Reconhecimento da sua fala em inglês: Parakeet TDT 110M, da NVIDIA\nOrigem: https://huggingface.co/nvidia/parakeet-tdt_ctc-110m\nLicença: CC BY 4.0, https://creativecommons.org/licenses/by/4.0/",
    "Reconhecimento da sua fala em português: STT PT FastConformer Hybrid Large PC, da NVIDIA\nOrigem: https://huggingface.co/nvidia/stt_pt_fastconformer_hybrid_large_pc\nLicença: CC BY-NC 4.0, https://creativecommons.org/licenses/by-nc/4.0/\nAtenção: não pode ser usado para fins comerciais.",
];

/// Download of the voice files of each language, in MB; about 119 MB of it serves both.
const VOICE_MB_EN: u32 = 227;
const VOICE_MB_PT: u32 = 226;

const FULL: LogicalSize = LogicalSize::new(1180.0, 740.0);
/// Least size of the layout of three columns and of the one of a single column, at normal text size.
const FULL_MIN: LogicalSize = LogicalSize::new(900.0, 600.0);
const NARROW_MIN: LogicalSize = LogicalSize::new(560.0, 480.0);
const COMPACT: LogicalSize = LogicalSize::new(420.0, 236.0);
/// `App.layout`: 0 three columns, 1 one column, 2 compact.
const COMPACT_LAYOUT: i32 = 2;

/// Clicks on the main button right after it changed were meant for the old one.
const SETTLE: Duration = Duration::from_millis(600);

/// Start of the message of the session about the missing piece of the simulator.
const NO_DLL: &str = "Falta a SimConnect.dll";

/// Shows the window until the user closes it.
///
/// `source` is polled every 100 ms on the window thread and returns `None` when nothing changed.
pub fn run(
    source: impl FnMut() -> Option<Arc<UiModel>> + 'static,
    commands: Sender<UiCommand>,
    settings: Settings,
) -> Result<(), String> {
    let (window, _timer, state) =
        open(source, commands, settings, true).map_err(|e| e.to_string())?;
    let done = window.run().map_err(|e| e.to_string());
    if let Some(placer) = &state.placer {
        state.save_place(placer.unsaved());
    }
    done
}

/// Renders the window once and returns width, height and RGBA pixels; for the preview example.
#[doc(hidden)]
pub fn snapshot(
    source: impl FnMut() -> Option<Arc<UiModel>> + 'static,
    settings: Settings,
    page: i32,
    size: Option<(f32, f32)>,
) -> Result<(u32, u32, Vec<u8>), String> {
    let (commands, _keep) = std::sync::mpsc::channel();
    let (window, _timer, _state) =
        open(source, commands, settings, false).map_err(|e| e.to_string())?;
    window.global::<App>().set_page(page);
    if let Some((w, h)) = size {
        window.window().set_size(LogicalSize::new(w, h));
    }
    let shot = Rc::new(RefCell::new(None));
    let (weak, out) = (window.as_weak(), shot.clone());
    Timer::single_shot(Duration::from_millis(1500), move || {
        if let Some(w) = weak.upgrade() {
            *out.borrow_mut() = Some(w.window().take_snapshot());
        }
        let _ = slint::quit_event_loop();
    });
    window.run().map_err(|e| e.to_string())?;
    let shot = shot.borrow_mut().take().ok_or("the window closed early")?;
    let shot = shot.map_err(|e| e.to_string())?;
    Ok((shot.width(), shot.height(), shot.as_bytes().to_vec()))
}

fn open(
    mut source: impl FnMut() -> Option<Arc<UiModel>> + 'static,
    commands: Sender<UiCommand>,
    settings: Settings,
    placed: bool,
) -> Result<(MainWindow, Timer, Rc<State>), slint::PlatformError> {
    let window = MainWindow::new()?;
    let settings = Rc::new(RefCell::new(settings));
    let state = Rc::new(State {
        commands,
        placer: placed.then(|| Placer::new(&window, &settings)),
        settings,
        model: RefCell::new(None),
        step: RefCell::default(),
        ready_at: Cell::new(Instant::now()),
    });
    show_settings(&window, &state.settings.borrow());
    connect_app(&window, &state);
    connect_settings(&window, &state);
    if !placed && state.settings.borrow().compact {
        window.window().set_size(COMPACT);
    }
    fit_text(&window, &state.settings.borrow());
    let mut lists = Lists::new(&window);
    let weak = window.as_weak();
    let kept = state.clone();
    let mut tick = move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        if let Some(new) = source() {
            let old = state.model.replace(Some(new.clone()));
            lists.show(&window, old.as_deref(), &new);
            show_step(&window, &state, &new);
            if let Some((kind, binding)) = new.captured
                && old.is_none_or(|o| o.captured != new.captured)
            {
                bind(&window, &state, kind, binding);
            }
        }
        fit_text(&window, &state.settings.borrow());
        lists.draw_map(&window, state.model.borrow().as_deref());
        if let Some(placer) = &state.placer {
            placer.start(&window, &state.settings.borrow());
            let compact = state.settings.borrow().compact;
            state.save_place(placer.moved(&window, compact));
        }
    };
    tick();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(100), tick);
    Ok((window, timer, kept))
}

struct State {
    commands: Sender<UiCommand>,
    settings: Rc<RefCell<Settings>>,
    model: RefCell<Option<Arc<UiModel>>>,
    /// The next step on the screen: its button does what the person read.
    step: RefCell<Step>,
    /// The buttons of the next step ignore clicks before this.
    ready_at: Cell<Instant>,
    placer: Option<Rc<Placer>>,
}

impl State {
    /// Whether a click on the next step counts; the next one waits again.
    fn settled(&self) -> bool {
        let now = Instant::now();
        let ready = now >= self.ready_at.get();
        if ready {
            self.ready_at.set(now + SETTLE);
        }
        ready
    }

    fn send(&self, command: UiCommand) {
        // Fails only while the application is already closing.
        let _ = self.commands.send(command);
    }

    fn save_place(&self, place: Option<WindowPlace>) {
        if place.is_some() {
            let old = self.settings.borrow().clone();
            self.save(Settings {
                window: place,
                ..old
            });
        }
    }

    fn save(&self, new: Settings) {
        if *self.settings.borrow() != new {
            self.settings.replace(new.clone());
            self.send(UiCommand::SaveSettings(Box::new(new)));
        }
    }
}

/// Layout and text size for a window of `size` logical pixels.
///
/// The text shrinks so that a complete layout fits, but never below its size on a screen without
/// enlargement: a small screen enlarged by Windows would otherwise only have the compact layout.
fn layout(size: (f32, f32), wanted: f32, screen: f32) -> (i32, f32) {
    let least = (1.0 / screen).min(wanted);
    let fits = |min: LogicalSize| (size.0 / min.width).min(size.1 / min.height);
    for (kind, min) in [(0, FULL_MIN), (1, NARROW_MIN)] {
        // Half a pixel lost in rounding does not change the layout.
        if fits(min) >= least - 0.002 {
            return (kind, fits(min).clamp(least, wanted));
        }
    }
    (COMPACT_LAYOUT, fits(COMPACT).clamp(least, wanted))
}

fn fit_text(window: &MainWindow, settings: &Settings) {
    let screen = window.window().scale_factor();
    let size = window.window().size().to_logical(screen);
    if size.width < 1.0 || size.height < 1.0 {
        return;
    }
    let wanted = settings.ui_scale.clamp(0.8, 1.5);
    let (mut kind, mut scale) = layout((size.width, size.height), wanted, screen);
    if settings.compact {
        (kind, scale) = (COMPACT_LAYOUT, wanted);
    }
    window.global::<App>().set_layout(kind);
    window.global::<T>().set_scale(scale);
}

fn kind(radio: bool) -> PttKind {
    if radio {
        PttKind::Radio
    } else {
        PttKind::Intercom
    }
}

fn connect_app(window: &MainWindow, state: &Rc<State>) {
    let app = window.global::<App>();
    app.set_version(env!("CARGO_PKG_VERSION").into());
    app.set_voice_credits(rows(VOICE_CREDITS.iter().map(|&c| c.into())));

    // `on!(callback(args) => body)`, with the shared state as `s`.
    macro_rules! on {
        ($s:ident, $method:ident($($arg:ident),*) => $body:expr) => {{
            let $s = state.clone();
            app.$method(move |$($arg),*| $body);
        }};
    }
    on!(s, on_refresh_devices() => s.send(UiCommand::RefreshDevices));
    on!(s, on_install_voice() => {
        let lang = s.settings.borrow().profile.lang();
        s.send(UiCommand::InstallVoice(lang));
    });
    on!(s, on_typing(yes) => s.send(UiCommand::Typing(yes)));
    on!(s, on_do_step() => {
        if s.settled() && let Some((_, command)) = &s.step.borrow().button {
            s.send(command.clone());
        }
    });
    let weak = window.as_weak();
    on!(s, on_do_other() => {
        if !s.settled() {
            return;
        }
        match &s.step.borrow().other {
            Some((_, Some(command))) => s.send(command.clone()),
            Some((_, None)) => if let Some(w) = weak.upgrade() {
                w.global::<App>().set_page(3);
            },
            None => {}
        }
    });
    on!(s, on_connect() => s.send(UiCommand::UseMsfs));
    on!(s, on_start_demo() => s.send(UiCommand::StartDemo));
    on!(s, on_stop() => s.send(UiCommand::Stop));
    on!(s, on_resume() => s.send(UiCommand::Resume));
    on!(s, on_set_time_scale(x) => s.send(UiCommand::SetTimeScale(x.into())));
    on!(s, on_ptt_down(radio) => s.send(UiCommand::PttDown(kind(radio))));
    on!(s, on_ptt_up(radio) => s.send(UiCommand::PttUp(kind(radio))));
    on!(s, on_repeat() => s.send(UiCommand::Repeat));
    on!(s, on_swap(com) => s.send(UiCommand::Swap { com: com as u8 }));
    on!(s, on_transmit_on(com) => s.send(UiCommand::SelectTransmitter { com: com as u8 }));
    on!(s, on_send(radio, text) => {
        let text = text.trim();
        if !text.is_empty() {
            s.send(UiCommand::SendText { kind: kind(radio), text: text.into() });
        }
    });
    on!(s, on_choose(com, station) => {
        s.send(UiCommand::ChooseStation { com: com as u8, station: station.into() })
    });
    on!(s, on_tune_standby(com, text) => {
        let hz = format::parse_freq(&text);
        if let Some(hz) = hz {
            s.send(UiCommand::Tune { com: com as u8, hz, active: false });
        }
        hz.is_some()
    });
    on!(s, on_tune_next() => {
        if let Some(m) = s.model.borrow().as_deref()
            && let Some(next) = &m.expected
        {
            s.send(UiCommand::Tune { com: step::com(m), hz: next.freq, active: true });
        }
    });
    on!(s, on_set_squawk() => {
        if let Some(code) = s.model.borrow().as_deref().and_then(|m| m.assigned_squawk) {
            s.send(UiCommand::SetSquawk(code));
        }
    });
    on!(s, on_answer(id, yes) => {
        if let Ok(id) = id.parse() {
            s.send(if yes { UiCommand::Approve(id) } else { UiCommand::Reject(id) });
        }
    });
    on!(s, on_set_plan(from, to, ifr, cruise) => match parse_plan(&from, &to, ifr, &cruise) {
        Ok(plan) => {
            s.send(plan);
            "Plano enviado.".into()
        }
        Err(why) => why.into(),
    });
    let weak = window.as_weak();
    on!(s, on_toggle_compact() => {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let mut new = s.settings.borrow().clone();
        // Too small for the other layouts looks compact, and the button must make it larger.
        new.compact = window.global::<App>().get_layout() != COMPACT_LAYOUT;
        window.global::<Cfg>().set_compact(new.compact);
        if let Some(placer) = &s.placer {
            placer.apply(&window, &new);
        }
        fit_text(&window, &new);
        s.save(new);
    });
}

fn parse_plan(from: &str, to: &str, ifr: bool, cruise: &str) -> Result<UiCommand, &'static str> {
    let code = |s: &str| {
        let s = s.trim().to_uppercase();
        ((3..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(s)
    };
    let origin = code(from).ok_or("A origem é um código de 3 ou 4 letras, como SBGR.")?;
    let destination = code(to).ok_or("O destino é um código de 3 ou 4 letras, como SBRJ.")?;
    let cruise_ft = feet(cruise)
        .filter(|ft| (500..=60_000).contains(ft))
        .ok_or("A altitude vai de 500 a 60.000 pés.")?;
    let rules = if ifr {
        FlightRules::Ifr
    } else {
        FlightRules::Vfr
    };
    Ok(UiCommand::SetPlan {
        origin,
        destination,
        rules,
        cruise_ft,
    })
}

/// Whole feet, with or without the dot of the thousands.
fn feet(text: &str) -> Option<i32> {
    text.trim().replace('.', "").parse().ok()
}

fn show_settings(window: &MainWindow, s: &Settings) {
    let cfg = window.global::<Cfg>();
    cfg.set_profile(match s.profile {
        Profile::IcaoEn => 0,
        Profile::FaaEn => 1,
        Profile::DeceaPt => 2,
    });
    cfg.set_pm_reads_back(s.pm_reads_back);
    cfg.set_ptt_radio(format::binding(s.ptt_radio).into());
    cfg.set_ptt_intercom(format::binding(s.ptt_intercom).into());
    let text = |t: &Option<String>| SharedString::from(t.as_deref().unwrap_or(""));
    cfg.set_input_device(text(&s.input_device));
    cfg.set_output_device(text(&s.output_device));
    cfg.set_volume(s.volume);
    cfg.set_radio_effect(s.radio_effect);
    cfg.set_ai_enabled(s.ai_enabled);
    cfg.set_transition_alt(
        s.transition_alt_ft
            .map(|ft| ft.to_string())
            .unwrap_or_default()
            .into(),
    );
    cfg.set_simconnect_path(text(&s.simconnect_path));
    cfg.set_always_on_top(s.always_on_top);
    cfg.set_save_history(s.save_history);
    cfg.set_compact(s.compact);
    let scale = s.ui_scale.clamp(0.8, 1.5);
    cfg.set_scale(scale);
    let (lang, mb) = match s.profile.lang() {
        Lang::En => ("inglês", VOICE_MB_EN),
        Lang::Pt => ("português", VOICE_MB_PT),
    };
    let offer = format!("Baixar vozes em {lang} (cerca de {mb} MB)");
    window.global::<App>().set_voice_offer(offer.into());
}

fn connect_settings(window: &MainWindow, state: &Rc<State>) {
    let cfg = window.global::<Cfg>();
    let (weak, s) = (window.as_weak(), state.clone());
    cfg.on_save(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let cfg = window.global::<Cfg>();
        let text = |t: SharedString| {
            let t = t.trim();
            (!t.is_empty()).then(|| t.to_string())
        };
        let old = s.settings.borrow().clone();
        let transition = cfg.get_transition_alt();
        let new = Settings {
            profile: match cfg.get_profile() {
                0 => Profile::IcaoEn,
                1 => Profile::FaaEn,
                _ => Profile::DeceaPt,
            },
            pm_reads_back: cfg.get_pm_reads_back(),
            input_device: text(cfg.get_input_device()),
            output_device: text(cfg.get_output_device()),
            volume: cfg.get_volume(),
            radio_effect: cfg.get_radio_effect(),
            ai_enabled: cfg.get_ai_enabled(),
            // A number that makes no sense keeps the previous one.
            transition_alt_ft: if transition.trim().is_empty() {
                None
            } else {
                feet(&transition)
                    .filter(|ft| (1_000..=30_000).contains(ft))
                    .or(old.transition_alt_ft)
            },
            simconnect_path: text(cfg.get_simconnect_path()),
            always_on_top: cfg.get_always_on_top(),
            save_history: cfg.get_save_history(),
            ui_scale: cfg.get_scale(),
            ..old
        };
        show_settings(&window, &new);
        s.save(new);
    });
    let s = state.clone();
    cfg.on_set_pm_level(move |level| {
        s.send(UiCommand::SetPmLevel(level as u8));
        let pm_level = level as u8;
        // The demonstration has its own level, which is not kept.
        if !s.model.borrow().as_ref().is_some_and(|m| m.demo) {
            let old = s.settings.borrow().clone();
            s.save(Settings { pm_level, ..old });
        }
    });
    let (weak, s) = (window.as_weak(), state.clone());
    cfg.on_capture(move |which| {
        if let Some(window) = weak.upgrade() {
            let cfg = window.global::<Cfg>();
            cfg.set_capture_error("".into());
            cfg.set_capturing(which);
        }
        s.send(UiCommand::CapturePtt(kind(which == 1)));
    });
    let (weak, s) = (window.as_weak(), state.clone());
    cfg.on_cancel_capture(move || {
        if let Some(window) = weak.upgrade() {
            window.global::<Cfg>().set_capturing(0);
        }
        s.send(UiCommand::CancelCapture);
    });
    let s = state.clone();
    cfg.on_set_api_key(move |key| s.send(UiCommand::SetApiKey(ApiKey(key.trim().into()))));
    let s = state.clone();
    cfg.on_clear_history(move || s.send(UiCommand::ClearHistory));
    let s = state.clone();
    cfg.on_clear_api_key(move || s.send(UiCommand::ClearApiKey));
}

/// Takes the button the application captured, if the window is still waiting for it.
fn bind(window: &MainWindow, state: &State, kind: PttKind, binding: PttBinding) {
    let cfg = window.global::<Cfg>();
    let waiting = match kind {
        PttKind::Radio => 1,
        PttKind::Intercom => 2,
    };
    if cfg.get_capturing() != waiting {
        return;
    }
    cfg.set_capturing(0);
    let mut new = state.settings.borrow().clone();
    let (this, other) = match kind {
        PttKind::Radio => (&mut new.ptt_radio, new.ptt_intercom),
        PttKind::Intercom => (&mut new.ptt_intercom, new.ptt_radio),
    };
    if binding == other {
        cfg.set_capture_error("Esse botão já é usado para a outra fala. Escolha outro.".into());
        return;
    }
    *this = binding;
    show_settings(window, &new);
    state.save(new);
}

fn show_step(window: &MainWindow, state: &State, m: &UiModel) {
    let new = step::next(m);
    if *state.step.borrow() == new {
        return;
    }
    let app = window.global::<App>();
    app.set_step_title(new.title.as_str().into());
    app.set_step_detail(new.detail.as_str().into());
    app.set_step_note(new.note.into());
    app.set_step_button(new.button.as_ref().map_or("", |b| b.0).into());
    app.set_step_other(new.other.as_ref().map_or("", |b| b.0).into());
    let old = state.step.borrow();
    // The distance in the sentence changes all the time; that is not another step.
    if (&old.title, &old.button) != (&new.title, &new.button) {
        state.ready_at.set(Instant::now() + SETTLE);
    }
    drop(old);
    state.step.replace(new);
}

fn rows<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(items))
}

/// Changes only the rows that differ.
fn sync<T: Clone + PartialEq + 'static>(model: &VecModel<T>, new: Vec<T>) {
    while model.row_count() > new.len() {
        model.remove(model.row_count() - 1);
    }
    for (i, row) in new.into_iter().enumerate() {
        match model.row_data(i) {
            None => model.push(row),
            Some(old) if old != row => model.set_row_data(i, row),
            Some(_) => {}
        }
    }
}

/// `sync` for a list that grows at the end and loses its first rows.
fn sync_log(model: &VecModel<LogData>, new: Vec<LogData>) {
    let old: Vec<LogData> = model.iter().collect();
    let gone = (0..old.len())
        .find(|&k| new.starts_with(&old[k..]))
        .unwrap_or(0);
    for _ in 0..gone {
        model.remove(0);
    }
    sync(model, new);
}

/// Everything the map drawing depends on.
struct MapKey {
    map: Arc<MapModel>,
    overlay: MapOverlay,
    view: map::View,
}

struct Lists {
    alerts: Rc<VecModel<SharedString>>,
    inputs: Rc<VecModel<SharedString>>,
    outputs: Rc<VecModel<SharedString>>,
    open_strips: Rc<VecModel<StripData>>,
    old_strips: Rc<VecModel<StripData>>,
    radios: Rc<VecModel<RadioData>>,
    proposals: Rc<VecModel<ProposalData>>,
    cues: Rc<VecModel<CueData>>,
    log: Rc<VecModel<LogData>>,
    aircraft: Rc<VecModel<ShapeData>>,
    traffic: Rc<VecModel<ShapeData>>,
    drawn: Option<MapKey>,
}

impl Lists {
    fn new(window: &MainWindow) -> Self {
        let app = window.global::<App>();
        macro_rules! list {
            ($set:ident) => {{
                let model = Rc::new(VecModel::default());
                app.$set(model.clone().into());
                model
            }};
        }
        Self {
            alerts: list!(set_alerts),
            inputs: list!(set_inputs),
            outputs: list!(set_outputs),
            open_strips: list!(set_open_strips),
            old_strips: list!(set_old_strips),
            radios: list!(set_radios),
            proposals: list!(set_proposals),
            cues: list!(set_cues),
            log: list!(set_log),
            aircraft: list!(set_aircraft),
            traffic: list!(set_traffic),
            drawn: None,
        }
    }

    /// Slint ignores a property set to the value it already has, so only lists need care.
    fn show(&mut self, window: &MainWindow, old: Option<&UiModel>, m: &UiModel) {
        let app = window.global::<App>();
        let (conn, conn_text) = format::conn(&m.conn);
        app.set_conn(conn);
        app.set_conn_text(conn_text.into());
        app.set_demo(m.demo);
        app.set_time_scale(m.time_scale as f32);
        app.set_clock_held(m.clock_held);
        // The choice of the person holds until the flight leaves the ground or comes back to it.
        let view = |m: &UiModel| format::airborne(m.phase) || m.map.is_none();
        if old.is_none_or(|o| view(o) != view(m)) {
            app.set_view(view(m).into());
        }
        let shared = |r: &&UiRadio| matches!(r.status, UiStation::Ambiguous(_));
        app.set_asking(m.radios.iter().filter(shared).count() as i32);
        app.set_callsign(m.callsign.as_str().into());
        app.set_airport(m.airport.as_deref().unwrap_or("").into());
        app.set_phase(format::phase(m.phase).into());
        app.set_step(format::step(m.phase));
        app.set_stopped(m.stopped);
        app.set_voice(format::voice(&m.voice).into());
        app.set_ai(format::ai(&m.ai).into());
        let tuned = m.radios.iter().find(|r| Some(r.index) == m.transmitter);
        let tuned = tuned.map(|r| match &r.status {
            UiStation::Resolved => r.station.clone().unwrap_or_default(),
            UiStation::Ambiguous(_) => "Escolha com quem falar".into(),
            UiStation::Unknown => "Frequência sem estação".into(),
            UiStation::Off => "Rádio desligado".into(),
        });
        app.set_talking_to(tuned.unwrap_or_default().into());

        app.set_next_name(m.expected.as_ref().map_or("", |s| &s.name).into());
        let next = m.expected.as_ref().map(|s| s.freq);
        app.set_next_freq(next.map(format::freq).unwrap_or_default().into());
        app.set_next_tuned(m.radios.iter().any(|r| Some(r.active) == next));

        let squawk = |code: Option<u16>| code.map(|c| format!("{c:04}")).unwrap_or_default();
        app.set_squawk_assigned(squawk(m.assigned_squawk).into());
        // Given and not read back yet: only the strip has it.
        let waiting = m
            .strips
            .iter()
            .rev()
            .filter(|s| s.state == StripState::Pending);
        let waiting = waiting
            .flat_map(|s| &s.items)
            .find(|i| i.label == "Transponder");
        let waiting = waiting.filter(|_| m.assigned_squawk.is_none());
        app.set_squawk_waiting(waiting.map_or("", |i| i.value.as_str()).into());
        app.set_squawk_now(squawk(m.aircraft.as_ref().and_then(|a| a.squawk)).into());

        let (files, progress) = format::voice_files(&m.voice);
        app.set_voice_state(files);
        app.set_voice_progress(progress);
        app.set_has_api_key(m.has_api_key);
        app.set_memory(format::memory(m.memory).into());

        let profile = m.aircraft.as_ref().and_then(|a| profile(&m.plan, a));
        app.set_has_profile(profile.is_some());
        if let Some([x, y, cruise, climb]) = profile {
            app.set_profile_x(x);
            app.set_profile_y(y);
            app.set_profile_cruise(cruise);
            app.set_profile_climb(climb);
        }

        app.set_has_aircraft(m.aircraft.is_some());
        if let Some(a) = &m.aircraft {
            let nm = a.dest_nm.map(|nm| {
                let tenths = (nm * 10.0).round() as i64;
                format!("{},{}", tenths / 10, tenths % 10)
            });
            app.set_dest_nm(nm.unwrap_or_default().into());
            let bearing = a.dest_bearing_mag.map_or("?".into(), format::heading);
            app.set_dest_bearing(bearing.into());
            // Rounded, so that the numbers do not flicker.
            let alt = format::thousands((a.alt_ft / 10.0).round() * 10.0);
            app.set_altitude(format!("{alt} pés").into());
            app.set_speed(format!("{} nós", format::thousands(a.gs_kt)).into());
            app.set_heading(format::heading(a.hdg_mag).into());
        } else {
            app.set_dest_nm("".into());
        }

        let no_dll = |m: &UiModel| m.alerts.iter().any(|a| a.starts_with(NO_DLL));
        if no_dll(m) && !old.is_some_and(no_dll) {
            // Stays until the person closes it, longer than the message of the session.
            app.set_no_dll(true);
        } else if matches!(m.conn, Conn::Connected { .. }) {
            app.set_no_dll(false);
        }
        let shown: Vec<&String> = m.alerts.iter().filter(|a| !a.starts_with(NO_DLL)).collect();
        // More than two would push the text field out of a small window.
        let mut alerts: Vec<String> = shown.iter().take(2).map(|a| a.to_string()).collect();
        if let (Some(last), more @ 1..) = (alerts.last_mut(), shown.len().saturating_sub(2)) {
            *last += &format!(" (e mais {more})");
        }
        sync(&self.alerts, alerts.into_iter().map(Into::into).collect());
        for (list, names) in [(&self.inputs, &m.inputs), (&self.outputs, &m.outputs)] {
            sync(list, names.iter().map(|n| n.as_str().into()).collect());
        }
        sync(
            &self.proposals,
            m.proposals
                .iter()
                .map(|p| {
                    let (left, share) = format::time_left(p.expires, m.now);
                    ProposalData {
                        id: p.id.to_string().into(),
                        text: p.text.as_str().into(),
                        left,
                        share,
                    }
                })
                .collect(),
        );
        let next = step::next(m);
        let step = next.button.as_ref().and_then(|b| match &b.1 {
            UiCommand::SendText { text, .. } => Some(text),
            _ => None,
        });
        sync(
            &self.cues,
            m.cues
                .iter()
                // Not the one the next step already shows.
                .filter(|c| step.is_none_or(|s| *s != c.say))
                .take(3)
                .map(|c| CueData {
                    title: c.title.as_str().into(),
                    say: c.say.as_str().into(),
                    primary: c.primary,
                })
                .collect(),
        );
        if old.is_none_or(|o| o.radios != m.radios || o.transmitter != m.transmitter) {
            let radios = m.radios.iter().enumerate();
            let new = radios
                .map(|(i, r)| radio_data(r, m.transmitter, self.radios.row_data(i)))
                .collect();
            sync(&self.radios, new);
        }
        if old.is_none_or(|o| o.strips != m.strips) {
            // The model lists the oldest first; the window shows the newest first.
            let (open, done): (Vec<_>, Vec<_>) = m
                .strips
                .iter()
                .rev()
                .partition(|s| s.state == StripState::Pending);
            let data = |list: Vec<&Strip>| -> Vec<StripData> {
                list.into_iter().map(|s| strip_data(s, m)).collect()
            };
            self.open_strips.set_vec(data(open));
            self.old_strips.set_vec(data(done));
        }
        if old.is_none_or(|o| o.log != m.log) {
            let line = |l: &atc_contracts::atc::LogLine| {
                let (kind, who) = format::speaker(&l.speaker);
                LogData {
                    time: format::time(l.t).into(),
                    who: who.into(),
                    kind,
                    text: l.text.as_str().into(),
                }
            };
            sync_log(&self.log, m.log.iter().map(line).collect());
        }
        if old.is_none_or(|o| o.plan != m.plan) {
            show_plan(window, m);
        }
        window.global::<Cfg>().set_pm_level(m.pm_level.into());
    }

    fn draw_map(&mut self, window: &MainWindow, m: Option<&UiModel>) {
        let app = window.global::<App>();
        let Some((m, map)) = m.and_then(|m| Some((m, m.map.as_ref()?))) else {
            app.set_map_note("".into());
            app.set_has_map(false);
            self.drawn = None;
            return;
        };
        app.set_has_map(true);
        let size = (app.get_map_w().into(), app.get_map_h().into());
        if size.0 < 1.0 || size.1 < 1.0 {
            return;
        }
        let view = map::View::new(map, &m.overlay, size, app.get_zoom().into());
        let away = m.overlay.aircraft.is_none_or(|(p, _)| !view.shows(p));
        app.set_map_note(if away {
            format!("{}: seu avião está fora do mapa", map.icao).into()
        } else {
            SharedString::default()
        });
        let still = self
            .drawn
            .as_ref()
            .filter(|d| d.view == view && (Arc::ptr_eq(&d.map, map) || d.map == *map));
        if still.is_some_and(|d| d.overlay == m.overlay) {
            return;
        }
        if still
            .is_none_or(|d| d.overlay.route != m.overlay.route || d.overlay.hold != m.overlay.hold)
        {
            let d = map::draw(map, &m.overlay, &view);
            app.set_map_runways(d.runways.into());
            app.set_map_taxiways(d.taxiways.into());
            app.set_map_holds(d.holds.into());
            app.set_map_route(d.route.into());
            app.set_map_stop(d.stop.into());
            let labels = |list: Vec<map::Label>| {
                rows(list.into_iter().map(|l| LabelData {
                    x: l.at.0 as f32,
                    y: l.at.1 as f32,
                    text: l.text.into(),
                }))
            };
            app.set_runway_names(labels(d.runway_names));
            app.set_taxiway_names(labels(d.taxiway_names));
            app.set_stand_names(labels(d.stand_names));
        }
        let shape = |side: f64| {
            move |&(p, hdg): &(atc_contracts::geo::Xy, f64)| {
                let (x, y) = view.px(p);
                ShapeData {
                    x: x.round() as f32,
                    y: y.round() as f32,
                    commands: map::arrow(side, hdg.round()).into(),
                }
            }
        };
        sync(
            &self.aircraft,
            m.overlay.aircraft.iter().map(shape(28.0)).collect(),
        );
        sync(
            &self.traffic,
            m.overlay.traffic.iter().map(shape(20.0)).collect(),
        );
        self.drawn = Some(MapKey {
            map: map.clone(),
            overlay: m.overlay.clone(),
            view,
        });
    }
}

fn show_plan(window: &MainWindow, m: &UiModel) {
    let p = &m.plan;
    let cfg = window.global::<Cfg>();
    let rules = p.rules.map(|r| match r {
        FlightRules::Ifr => "IFR",
        FlightRules::Vfr => "VFR",
    });
    let place = |s: &Option<String>| s.clone().unwrap_or_else(|| "?".into());
    let text = if p.origin.is_none() && p.destination.is_none() {
        "Sem plano de voo".into()
    } else {
        let mut text = format!("{} → {}", place(&p.origin), place(&p.destination));
        if let Some(rules) = rules {
            text += &format!("  {rules}");
        }
        if let Some(ft) = p.cruise_ft {
            text += &format!("  {} pés", format::thousands(ft.into()));
        }
        text
    };
    let app = window.global::<App>();
    app.set_plan(text.into());
    app.set_origin(p.origin.as_deref().unwrap_or("").into());
    app.set_destination(p.destination.as_deref().unwrap_or("").into());
    let cruise = p
        .cruise_ft
        .map(|ft| format!("{} pés", format::thousands(ft.into())));
    app.set_cruise(cruise.unwrap_or_default().into());
    cfg.set_plan_from(p.origin.as_deref().unwrap_or("").into());
    cfg.set_plan_to(p.destination.as_deref().unwrap_or("").into());
    cfg.set_plan_ifr(p.rules != Some(FlightRules::Vfr));
    cfg.set_plan_cruise(
        p.cruise_ft
            .map(|ft| ft.to_string())
            .unwrap_or_default()
            .into(),
    );
}

fn radio_data(r: &UiRadio, transmitter: Option<u8>, old: Option<RadioData>) -> RadioData {
    let name = |s: &Station| SharedString::from(s.name.as_str());
    let (status, station, choices) = match &r.status {
        UiStation::Resolved => (
            0,
            r.station.clone().unwrap_or("estação sem nome".into()),
            vec![],
        ),
        UiStation::Ambiguous(list) => (
            1,
            format!("compartilhada por {}", join(list.iter().map(|s| &*s.name))),
            list.iter()
                .map(|s| ChoiceData {
                    id: s.id.as_str().into(),
                    name: name(s),
                })
                .collect(),
        ),
        UiStation::Unknown => (2, "frequência sem estação".into(), vec![]),
        UiStation::Off => (3, "rádio desligado".into(), vec![]),
    };
    // Two list models only compare equal when they are the same one.
    let choices = match old {
        Some(old) if old.choices.iter().eq(choices.iter().cloned()) => old.choices,
        _ => rows(choices),
    };
    RadioData {
        index: r.index.into(),
        active: format::freq(r.active).into(),
        standby: format::freq(r.standby).into(),
        station: station.into(),
        status,
        choices,
        transmits: transmitter == Some(r.index),
    }
}

/// "A", "A e B", "A, B e C".
fn join<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<_> = names.collect();
    match names.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} e {last}", rest.join(", ")),
        _ => names.concat(),
    }
}

fn strip_data(s: &Strip, m: &UiModel) -> StripData {
    let known = [&m.active, &m.expected]
        .into_iter()
        .flatten()
        .find(|st| st.name == s.station);
    let item = |i: &atc_contracts::ui::StripItem| ItemData {
        label: i.label.as_str().into(),
        value: i.value.as_str().into(),
        check: match i.check {
            ItemCheck::Pending => 0,
            ItemCheck::Ok => 1,
            ItemCheck::Wrong => 2,
            ItemCheck::Info => 3,
        },
    };
    // Two short boxes per line; a long value takes the whole line.
    let mut lines: Vec<Vec<ItemData>> = vec![];
    let mut room = false;
    for i in &s.items {
        let short = i.value.chars().count() <= 8;
        match lines.last_mut() {
            Some(line) if room && short => {
                line.push(item(i));
                room = false;
            }
            _ => {
                lines.push(vec![item(i)]);
                room = short;
            }
        }
    }
    // A number alone says nothing.
    let value = |i: &atc_contracts::ui::StripItem| match i.label.as_str() {
        label @ ("Box" | "Vento" | "Transponder") => {
            format!("{} {}", label.to_lowercase(), i.value)
        }
        "QNH" => format!("QNH {}", i.value),
        _ => i.value.clone(),
    };
    let summary: Vec<_> = std::iter::once(s.title.clone())
        .chain(s.items.iter().map(value))
        .collect();
    let ending = match s.state {
        StripState::Superseded => " (substituída)",
        StripState::Unconfirmed => " (sem confirmação)",
        StripState::Pending | StripState::Done => "",
    };
    let role = known.map_or_else(
        || format::role_from_name(&s.station),
        |st| format::role(st.role),
    );
    let words = s.items.iter().map(|i| format!("{} {}", i.label, i.value));
    let words: Vec<_> = std::iter::once(s.title.clone()).chain(words).collect();
    StripData {
        role: role.into(),
        role_name: format::role_name(role).into(),
        note: step::explain(&words.join(" ")).into(),
        station: s.station.as_str().into(),
        title: s.title.as_str().into(),
        lines: rows(lines.into_iter().map(|l| ItemLine { items: rows(l) })),
        pending: s.state == StripState::Pending,
        superseded: !ending.is_empty(),
        summary: format!("{}{ending}", summary.join(" · ")).into(),
    }
}

/// Distance flown, height, cruise height and share of the climb, from 0 to 1, with the ground at 0.
///
/// `None` unless the plan locates both ends. Climb and descent are a sketch of 3 NM per 1,000 ft.
fn profile(plan: &FlightPlan, a: &AircraftSummary) -> Option<[f32; 4]> {
    let (from, to) = (plan.waypoints.first()?, plan.waypoints.last()?);
    if plan.origin.as_ref() != Some(&from.id) || plan.destination.as_ref() != Some(&to.id) {
        return None;
    }
    let total = distance_nm(from.pos?, to.pos?);
    let cruise = f64::from(plan.cruise_ft.filter(|&ft| ft > 0)?);
    let left = a.dest_nm?;
    if total < 1.0 {
        return None;
    }
    let top = cruise.max(a.alt_ft);
    // Steps smaller than a pixel would redraw for nothing.
    let step = |v: f64| ((v.clamp(0.0, 1.0) * 500.0).round() / 500.0) as f32;
    Some([
        step(1.0 - left / total),
        step(a.alt_ft / top),
        step(cruise / top),
        step((cruise / 1000.0 * 3.0 / total).min(0.5)),
    ])
}

#[cfg(test)]
mod tests {
    use atc_contracts::geo::LatLon;
    use atc_contracts::sim::Waypoint;

    use super::*;

    #[test]
    fn enlarged_small_screens_have_a_complete_layout() {
        // 1366x697 pixels, the window maximised on a 1366x768 screen.
        for screen in [1.0, 1.25, 1.5, 1.75_f32] {
            let (kind, scale) = layout((1366.0 / screen, 697.0 / screen), 1.0, screen);
            assert_eq!(kind, 0, "{screen}");
            assert!(scale * screen >= 1.0, "{screen}: {scale}");
        }
        assert_eq!(layout((1366.0, 697.0), 1.0, 1.0), (0, 1.0));
        assert_eq!(layout((700.0, 688.0), 1.0, 1.0), (1, 1.0));
        assert_eq!(layout((500.0, 688.0), 1.0, 1.0).0, COMPACT_LAYOUT);
        // Large text gives way instead of taking the layout away.
        assert_eq!(layout((1366.0, 697.0), 1.5, 1.0).0, 0);
    }

    #[test]
    fn plan_is_checked_before_it_is_sent() {
        let plan = parse_plan(" zzaa", "ZZBB", true, "9.000").unwrap();
        assert_eq!(
            plan,
            UiCommand::SetPlan {
                origin: "ZZAA".into(),
                destination: "ZZBB".into(),
                rules: FlightRules::Ifr,
                cruise_ft: 9000,
            }
        );
        assert!(parse_plan("", "ZZBB", true, "9000").is_err());
        assert!(parse_plan("ZZAA", "ZZBB", true, "FL90").is_err());
    }

    #[test]
    fn profile_needs_both_ends_of_the_plan() {
        let point = |id: &str, lat| Waypoint {
            id: id.into(),
            pos: Some(LatLon { lat, lon: 0.0 }),
        };
        let mut plan = FlightPlan {
            origin: Some("ZZAA".into()),
            destination: Some("ZZBB".into()),
            cruise_ft: Some(9000),
            waypoints: vec![point("ZZAA", 0.0), point("ZZBB", 2.0)],
            ..UiModel::default().plan
        };
        let mut a = AircraftSummary {
            title: String::new(),
            on_ground: false,
            alt_ft: 4500.0,
            gs_kt: 0.0,
            vs_fpm: 0.0,
            hdg_mag: 0.0,
            squawk: None,
            dest_nm: Some(90.0),
            dest_bearing_mag: None,
        };
        // Two degrees of latitude are 120 NM.
        assert_eq!(profile(&plan, &a), Some([0.25, 0.5, 1.0, 0.224]));
        a.dest_nm = None;
        assert_eq!(profile(&plan, &a), None);
        a.dest_nm = Some(90.0);
        plan.waypoints.pop();
        assert_eq!(profile(&plan, &a), None);
    }

    #[test]
    fn log_keeps_the_rows_that_stay() {
        let line = |n: i32| LogData {
            time: n.to_string().into(),
            ..LogData::default()
        };
        let model = VecModel::from_iter((0..5).map(line));
        let new: Vec<_> = (2..8).map(line).collect();
        sync_log(&model, new.clone());
        assert_eq!(model.iter().collect::<Vec<_>>(), new);
    }

    #[test]
    fn names_are_joined_in_portuguese() {
        assert_eq!(join(["A", "B", "C"].into_iter()), "A, B e C");
        assert_eq!(join(["A"].into_iter()), "A");
    }
}
