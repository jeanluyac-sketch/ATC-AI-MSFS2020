# 19 — Planta de implementação em Rust (v0.1)

Documento de projeto para os agentes que programam. Decisões: ADR-0020 a ADR-0023. Comportamento detalhado: docs 03, 05, 06, 07, 08, 10, 14 e 15 (citados por seção). Onde este documento e os anteriores divergirem sobre **forma** (linguagem, módulos, nomes), vale este; sobre **comportamento operacional**, valem os anteriores.

## 1. Escopo da v0.1 — "fatia vertical"

Um voo inteiro, do portão ao portão, com voz, sem depender de IA nem de internet:

- ATIS → Clearance → Ground → Tower → Departure → Center → Approach → Tower → Ground → estacionamento;
- lendo o MSFS 2020 por SimConnect **ou** um simulador de demonstração embutido (o MSFS não é necessário para experimentar ou testar);
- STT e TTS locais, em processo separado que nasce quando precisa e morre quando fica ocioso;
- copiloto (PM) que fala no rádio, coteja, avisa e propõe sintonias que o piloto confirma;
- IA (Claude, chave do usuário) opcional, desligada por padrão.

**Fora da v0.1** (continua no roadmap, doc 17): injeção de tráfego e tráfego externo, cartas, extração mundial, leitura de pacotes, WASM/L:vars, painel dentro do simulador, sub-posições de Approach, sequenciamento por separação mínima, holds, DECEA/FAA conferidos contra as edições vigentes.

### 1.1 Orçamento de memória (metas, a medir)

| Processo | Meta de memória privada |
|---|---|
| `atc-ai.exe` com janela aberta | até 60 MB |
| `atc-voice.exe` durante a fala ou escuta | o que o modelo escolhido exigir (ADR-0021) |
| `atc-voice.exe` ocioso por 90 s | 0 MB (o processo termina) |

## 2. Workspace

`Cargo.toml` na raiz (workspace, resolver 3, edição 2024, perfil `release` com `opt-level="s"`, `lto="thin"`, `codegen-units=4`, `panic="abort"`, `strip=true`). Versões das dependências só em `[workspace.dependencies]`. Lints do workspace: `unsafe_code = "deny"`, liberado com `#![allow(unsafe_code)]` somente em `atc-sim`, `atc-voice` e nos módulos de Windows de `atc-app`.

```text
src/contracts  atc-contracts   tipos, geometria, permissão de comandos, protocolo de voz   (serde)
src/phrase     atc-phrase      fraseologia, números falados, entendimento, cotejamento, validador
src/airport    atc-airport     modelo do aeroporto, calibração, grafo, rota, monitor, estações, zonas, aeroportos fictícios
src/engine     atc-engine      fases, controladores, handoff, turnos, ATIS, copiloto
src/sim        atc-sim         SimConnect por carregamento dinâmico; simulador de demonstração
src/voice      atc-voice       executável da voz (STT + TTS)
src/ui         atc-ui          janela em Slint; só conhece UiModel e UiCommand (ADR-0024)
src/app        atc-app         biblioteca (sessão, áudio, PTT, IA, gravação) + executável atc-ai
```

Dependências permitidas (o Cargo recusa ciclos; nenhuma outra aresta):

```text
phrase → contracts      airport → contracts      engine → contracts, phrase, airport
sim → contracts, airport      voice → contracts      ui → contracts      app → todos menos voice (fala com ele por processo)
```

`contracts`, `phrase`, `airport` e `engine` são **puros**: sem relógio, arquivo, rede, thread ou aleatoriedade. O tempo entra como `now: f64` (segundos). Mesma entrada, mesma saída (doc 05 §17).

Comentários de código em inglês, curtos, só o "porquê". Textos da interface em português. Identificadores em inglês. Unidades no nome do campo (`_ft`, `_kt`, `_nm`, `_m`, `_mag`, `_true`).

## 3. `atc-contracts`

### 3.1 `geo`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)] pub struct LatLon { pub lat: f64, pub lon: f64 }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)] pub struct Xy { pub x: f64, pub y: f64 } // metres, x=east y=north
pub struct LocalFrame { .. }            // new(ref: LatLon); to_local(LatLon)->Xy; to_latlon(Xy)->LatLon (WGS84 radii, doc 07 §3.2.1)
pub fn distance_nm(a: LatLon, b: LatLon) -> f64;   pub fn bearing_true(a: LatLon, b: LatLon) -> f64;
pub fn offset(a: LatLon, bearing_true: f64, nm: f64) -> LatLon;
pub fn norm360(d: f64) -> f64;                     // [0, 360)
pub fn diff180(from: f64, to: f64) -> f64;         // signed shortest turn, (-180, 180]
```

### 3.2 `sim` — o que vem do simulador

```rust
pub type Hz = u32;
pub struct AircraftState { pub t: f64, pub paused: bool, pub on_ground: bool, pub pos: LatLon,
  pub alt_msl_ft: f64, pub alt_ind_ft: f64, pub alt_agl_ft: f64, pub gs_kt: f64, pub ias_kt: f64, pub vs_fpm: f64,
  pub hdg_true: f64, pub hdg_mag: f64, pub track_true: f64,
  pub parking_brake: Option<bool>, pub engines_running: Option<bool>, pub weight_lb: Option<f64>,
  pub ident: AircraftIdent, pub env: Environment }
pub struct AircraftIdent { pub title: String, pub atc_id: String, pub airline: String, pub flight_number: String, pub model: String }
pub struct Environment { pub wind_kt: Option<f64>, pub wind_dir_true: Option<f64>, pub qnh_hpa: Option<f64>,
  pub temp_c: Option<f64>, pub visibility_m: Option<f64>, pub precipitation: Option<bool> }
pub struct RadioState { pub index: u8, pub available: bool, pub status_ok: bool, pub active: Hz, pub standby: Hz,
  pub receiving: bool, pub spacing_833: bool, pub sim_ident: Option<String>, pub sim_type: Option<String>, pub volume: Option<f32> }
pub struct Radios { pub com: Vec<RadioState>, pub transmitter: Option<u8>, pub squawk: Option<u16> } // squawk as read: 4271 == "4271"
pub enum FlightRules { Ifr, Vfr }
pub struct FlightPlan { pub rules: Option<FlightRules>, pub origin: Option<String>, pub destination: Option<String>,
  pub cruise_ft: Option<i32>, pub waypoints: Vec<Waypoint>, pub source: Origin }
pub struct Waypoint { pub id: String, pub pos: Option<LatLon> }
pub struct TrafficTarget { pub id: u32, pub pos: LatLon, pub alt_ft: f64, pub hdg_true: f64, pub gs_kt: f64, pub on_ground: bool, pub kind: String }
pub struct AirportRef { pub icao: String, pub pos: LatLon, pub elev_ft: f64 }
pub enum SimEvent { Connected { sim: String }, Disconnected { reason: String }, Aircraft(Box<AircraftState>), Radios(Radios),
  Plan(FlightPlan), Traffic(Vec<TrafficTarget>), AirportList(Vec<AirportRef>), Airport(Box<RawAirport>), AirportMissing(String),
  FlightLoaded, AircraftSwitched, Crashed }
pub trait SimLink { // one implementation per simulator
  fn poll(&mut self, now: f64, out: &mut Vec<SimEvent>);
  fn request_airport(&mut self, icao: &str);
  fn execute(&mut self, cmd: &ApprovedCommand) -> Result<(), String>;
}
```

Campo ausente é `None`; nunca há valor padrão silencioso (doc 03 §3.8.1).

### 3.3 `raw` — aeroporto como o Facilities entrega (doc 03 §3.11.3)

`RawAirport { icao, region, name, pos, elev_m, magvar, tower: Option<LatLon>, runways, starts, freqs, points, parkings, paths, names: Vec<String>, procedures, expected: Counts, sim_build, read_at }`. Cada linha guarda os valores **brutos** da API (enums como inteiros): `RawRunway { pos, heading, length_m, width_m, pattern_alt_m: Option<f64>, surface, primary_number, secondary_number, primary_designator, secondary_designator, primary_ils: bool, secondary_ils: bool }`, `RawStart { pos, heading, number, designator, kind }`, `RawFreq { kind, hz, name }`, `RawPoint { kind, orientation, bias_x, bias_z }`, `RawParking { kind, name, suffix, number, heading, radius_m, bias_x, bias_z }`, `RawPath { kind, start, end, name_index, width_m, weight_lb, runway_number, runway_designator }`, `RawProcedure { kind: ProcKind (Sid|Star|Approach), name, runways: Vec<(i32,i32)>, first_fix, last_fix, approach_type: Option<i32>, faf_alt_ft: Option<f64> }`. É o que se grava em `airports/<ICAO>.json` (ADR-0022).

`Counts` traz os `N_*`; leitura com menos linhas que o esperado marca a seção como incompleta.

### 3.4 `atc`

```rust
pub enum Origin { Simulator, AppRule, Pilot, State, User, External }
pub enum Role { Atis, Awos, Clearance, Apron, Ground, Tower, Departure, Approach, Center, Fss, Unicom, Ctaf, Multicom }
pub struct Station { pub id: String /* "ZZAA:TOWER:118700000" */, pub airport: String, pub role: Role, pub freq: Hz,
  pub name: String, pub pos: LatLon, pub elev_ft: f64, pub role_by_name: bool }
pub enum Lang { En, Pt }      pub enum Profile { IcaoEn, FaaEn, DeceaPt }   // Profile::lang()
pub enum Side { Left, Right }
pub struct Wind { pub dir_mag: u16, pub kt: u16 }        pub struct Altimeter { pub hpa: u16, pub inhg_x100: u16 }
pub struct Callsign { pub written: String, pub airline: Option<(String /*telephony*/, String /*number*/)> }
pub enum Phase { Initializing, Parked, ClearanceDelivered, Pushback, TaxiOut, HoldingShort, LinedUp, TakeoffRoll, RejectedTakeoff,
  InitialClimb, Departure, Enroute, Descent, Approach, Pattern, Final, GoAround, Landing, RunwayExit, TaxiIn }
pub enum Zone { Surface, Aerodrome, Terminal, Enroute }

pub enum Action {
  // Clearance
  IfrClearance { limit: String, sid: Option<String>, runway: Option<String>, initial_alt_ft: i32, squawk: u16, dep_freq: Option<Hz> },
  // Ground
  Pushback { facing_mag: Option<u16> },
  Taxi { runway: Option<String>, parking: Option<String>, vias: Vec<String>, crossings: Vec<String>, hold_short: Option<String>, altimeter: Option<Altimeter>, degraded: bool },
  CrossRunway { runway: String }, HoldPosition, TaxiCorrection { vias: Vec<String>, hold_short: Option<String>, parking: Option<String> },
  // Tower
  LineUp { runway: String }, Takeoff { runway: String, wind: Option<Wind> }, VfrTakeoff { runway: String, wind: Option<Wind> },
  Land { runway: String, wind: Option<Wind> }, TouchAndGo { runway: String, wind: Option<Wind> },
  ContinueApproach { runway: String, reason: Option<String> }, GoAround { runway: String, alt_ft: i32 },
  Circuit { runway: String, side: Side, alt_ft: Option<i32> }, ExitRunway { via: Option<String> },
  // Radar
  RadarContact { position: String }, Climb { alt_ft: i32 }, Descend { alt_ft: i32, altimeter: Option<Altimeter> },
  Heading { mag: u16, turn: Option<Side> }, Direct { fix: String }, Speed { kt: u16 }, ResumeNav,
  ClearApproach { name: String, runway: String, altimeter: Option<Altimeter> }, AssignStar { name: String },
  // Information
  Atis(AtisInfo), Traffic { clock: u8, nm: u8, alt_ft: Option<i32>, kind: String }, WindAndRunway { runway: Option<String>, wind: Option<Wind> },
  // Handoff
  Handoff { name: String, role: Role, freq: Hz },
  // Dialogue
  ReadbackCorrect, CorrectReadback { items: Vec<Item> }, RequestReadback { items: Vec<Item> }, SayAgain, RepeatLast, Standby, Roger,
  RadioCheck, Unable { reason: UnableReason }, RedirectTo { name: String, freq: Hz },
  // Deviations and emergency
  CheckAltitude { alt_ft: i32 }, OffRoute, AckEmergency { pan: bool, runway: Option<String> },
}
pub struct AtisInfo { pub airport: String, pub letter: char, pub runway: Option<String>, pub wind: Option<Wind>, pub calm: bool,
  pub altimeter: Option<Altimeter>, pub temp_c: Option<i16>, pub visibility_m: Option<u32>, pub precipitation: Option<bool> }
pub enum UnableReason { NotMyRole, NoData, RunwayOccupied, NoFlightPlan, NotNow }

pub enum Item { Runway(String), HoldShort(String), CrossRunway(String), Altitude(i32), Heading(u16), Speed(u16), Squawk(u16),
  Frequency(Hz), Limit(String), Via(Vec<String>), Clearance(ClearanceVerb), Altimeter(Altimeter) }
pub enum ClearanceVerb { Takeoff, Land, TouchAndGo, LineUp, Pushback, Approach, GoAround }

pub struct Grounding { pub numbers: BTreeSet<String>, pub words: BTreeSet<String>, pub names: BTreeSet<String> }
pub struct Rendered { pub spoken: String, pub written: String, pub grounding: Grounding }
pub enum Speaker { Pilot, Pm, Atc { station: String }, Intercom, System }
pub struct LogLine { pub t: f64, pub speaker: Speaker, pub freq: Option<Hz>, pub text: String }
```

`Action::name(&self) -> &'static str`, `Action::readback(&self) -> Vec<Item>` (itens obrigatórios do doc 05 §9.1: pista, ponto de espera, cruzamento, altitude, proa, velocidade, squawk, frequência, limite, verbo da autorização; `Via` e `Altimeter` **não** são obrigatórios) e `Action::is_clearance(&self) -> bool` ficam aqui, com teste.

### 3.5 `guard` — Camada de permissões (doc 15 §3.1)

```rust
pub enum SimCommand { SetActive { com: u8, hz: Hz }, SetStandby { com: u8, hz: Hz }, Swap { com: u8 }, SelectTransmitter { com: u8 }, SetSquawk { code: u16 }, Ident }
pub struct ApprovedCommand { /* private fields */ }   // cmd(), audit_id(); only Guard builds one
pub struct Guard { .. }                                // owns emergency stop, autonomy level, rate limit, pending confirmation
impl Guard {
  pub fn request(&mut self, req: CommandRequest, grounded: &GroundedValues, now: f64, audit: &mut dyn FnMut(&AuditRecord) -> bool) -> Decision;
  pub fn confirm(&mut self, id: u64, grounded: &GroundedValues, now: f64, audit: ..) -> Decision;   // revalidates with current values
  pub fn reject(&mut self, id: u64, now: f64, audit: ..);   pub fn expire(&mut self, now: f64, audit: ..) -> Vec<u64>;
  pub fn stop(&mut self, now: f64, audit: ..);   // always stops, even if the audit fails
  pub fn set_pm_level(&mut self, level: u8, now: f64, audit: ..); pub fn release(&mut self); pub fn stopped(&self) -> bool;
}
pub enum Decision { Approved(ApprovedCommand), NeedsConfirmation { id: u64, expires: f64 }, Denied(Deny) }
pub enum RequestedBy { User, Pm }   // a click in the window is User: already confirmed, still validated, rate limited and audited
```

Regras na ordem do doc 15 §3.1, incluindo a auditoria com falha fechada (`audit` devolve `false` → nega). `GroundedValues` = frequências e squawk que constam no estado do motor ou no diretório de estações. Como `ApprovedCommand` não tem construtor público, **o compilador** impede que qualquer outro código escreva no simulador.

### 3.6 `voice` — protocolo com `atc-voice.exe`

Quadro = `u32` LE tamanho do JSON + `u32` LE tamanho do binário + JSON + binário. Limites: JSON até 64 KB, binário até 32 MB; quadro maior é erro. `write_frame(&mut impl Write, &impl Serialize, &[u8])`, `read_frame<T>(&mut impl Read) -> io::Result<Option<(T, Vec<u8>)>>` (`None` no fim do fluxo).

```rust
pub enum VoiceRequest { Load { stt: Option<Lang>, tts: Option<Lang> },
  Transcribe { id: u64, lang: Lang, hints: Vec<String> },            // binary: PCM i16 mono 16 kHz
  Speak { id: u64, lang: Lang, voice: u32, speed: f32, text: String }, Quit }
pub enum VoiceReply { Ready { stt: Option<Lang>, tts: Option<Lang> }, Transcript { id: u64, text: String, ms: u32 },
  Audio { id: u64, rate: u32, ms: u32 }, /* binary: PCM i16 mono */ Error { id: Option<u64>, message: String } }
```

### 3.7 `ui` — modelo da janela, sem depender da biblioteca gráfica

`UiModel` (instantâneo clonável que a sessão publica a até 10 Hz) e `UiCommand` (o que a janela pede):

```rust
pub struct UiModel { pub conn: Conn, pub demo: bool, pub time_scale: f64, pub callsign: String, pub aircraft: Option<AircraftSummary>, pub airport: Option<String>,
  pub phase: Phase, pub radios: Vec<UiRadio>, pub transmitter: Option<u8>, pub active: Option<Station>, pub expected: Option<Station>,
  pub strips: Vec<Strip>, pub cues: Vec<Cue>, pub log: Vec<LogLine> /* last 200 */, pub map: Option<Arc<MapModel>>, pub overlay: MapOverlay,
  pub proposals: Vec<Proposal>, pub alerts: Vec<String>, pub voice: VoiceStatus, pub ai: AiStatus, pub pm_level: u8, pub stopped: bool, pub plan: FlightPlan }
pub struct UiRadio { pub index: u8, pub active: Hz, pub standby: Hz, pub station: Option<String>, pub status: UiStation /* Resolved|Ambiguous(Vec<Station>)|Unknown|Off */ }
pub struct Strip { pub station: String, pub title: String, pub items: Vec<StripItem>, pub state: StripState /* Pending|Done|Superseded */ }
pub struct StripItem { pub label: String, pub value: String, pub check: ItemCheck /* Pending|Ok|Wrong|Info */ }
pub struct Cue { pub title: String /* pt-BR */, pub say: String /* exact phraseology */, pub primary: bool }
pub struct MapModel { pub icao: String, pub runways: Vec<MapRunway>, pub taxiways: Vec<MapEdge>, pub stands: Vec<MapStand>, pub holds: Vec<Xy>, pub frame_ref: LatLon }
pub struct MapOverlay { pub aircraft: Option<(Xy, f64)>, pub route: Vec<Xy>, pub traffic: Vec<(Xy, f64)>, pub hold: Option<Xy> }
pub enum UiCommand { PttDown(PttKind), PttUp, SendText { kind: PttKind, text: String }, Tune { com: u8, hz: Hz, active: bool }, Swap { com: u8 }, SelectTransmitter { com: u8 }, SetSquawk(u16),
  ChooseStation { com: u8, station: String }, Approve(u64), Reject(u64), Stop, Resume, SetPmLevel(u8), SetPlan { origin: String, destination: String, rules: FlightRules, cruise_ft: i32 },
  SetTimeScale(f64), StartDemo, UseMsfs, SaveSettings(Box<Settings>), SetApiKey(String), ClearApiKey, Repeat }
pub enum PttKind { Radio, Intercom }
```

`Settings` também fica aqui (serde, `#[serde(default)]`): `profile`, `pm_level`, `pm_reads_back`, `always_on_top`, `compact`, `ui_scale`, `ptt_radio: PttBinding`, `ptt_intercom: PttBinding` (`Key(u16)` virtual key ou `Joy { device: u8, button: u8 }`), `input_device`, `output_device`, `volume`, `radio_effect: f32`, `ai_enabled`, `ai_model`, `transition_alt_ft: Option<i32>` (origem `USER`, ADR-0011), `simconnect_path`, `voice_idle_s`.

## 4. `atc-phrase`

```rust
pub struct RenderCtx<'a> { pub callsign: &'a Callsign, pub station: &'a Station, pub profile: Profile, pub transition_alt_ft: Option<i32>, pub seed: u64, pub first_contact: bool }
pub fn render(action: &Action, ctx: &RenderCtx) -> Rendered;
pub fn pilot_request(req: &PilotRequest, ctx: &RenderCtx) -> Rendered;   // exact sentence for cue cards and the PM
pub fn pilot_readback(action: &Action, ctx: &RenderCtx) -> Rendered;
pub fn parse(text: &str, lang: Lang, ctx: &ParseCtx) -> Parsed;
pub fn check_readback(expected: &[Item], heard: &Parsed) -> Readback;     // Complete | Missing(Vec<Item>) | Wrong(Vec<Item>)
pub fn validate(text: &str, reference: &Rendered, action: &Action, ctx: &RenderCtx) -> Result<(), Reject>;  // doc 08 §3.5 steps 3–4
pub fn parse_intercom(text: &str, lang: Lang) -> PmOrder;                 // "PM, peça táxi", "PM, pare", "PM, sintonize", "repete"
pub fn hints(ctx: &ParseCtx, lang: Lang) -> Vec<String>;                  // closed vocabulary of this turn for the recogniser
```

- **Falado × escrito.** `spoken` é o texto do TTS, por extenso ("November one two three alpha bravo, runway two seven left"); `written` é o da tela ("N123AB, runway 27L").
- **Números:** doc 05 §11.3. ICAO-EN: `niner`, `tree`→ usar "three" na fala sintetizada (o sotaque padronizado é para humanos), decimal = "decimal"; FAA-EN: decimal = "point"; DECEA-PT: "decimal", 6 = "meia". Altitude acima de `transition_alt_ft` informada pelo usuário vira nível de voo; sem ela, sempre pés.
- **Textos DECEA-PT:** autorizado, táxi via, mantenha antes da pista, cruze, alinhe e mantenha, autorizado decolar, autorizado pouso, arremeta, suba/desça para, voe proa, chame/contate, acione (squawk), ajuste (altímetro), cotejamento correto, repita. Marcar no código que FAA e DECEA não foram conferidos contra a edição vigente (V05-04).
- **`Parsed`** `{ intent: Intent, callsign: CallsignMatch (Full|Suffix|None|Other(String)), items: Vec<Item>, info_letter: Option<char>, negated: bool, confidence: f32, normalized: String }`. Intenções: as do doc 05 §8.
- **Normalização do STT antes da gramática:** minúsculas; pontuação; números por extenso → dígitos nos dois idiomas ("one two one decimal niner" e "121.9" → `121.9`; "two thousand five hundred", "2,500" → `2500`; "dois mil e quinhentos"; "meia" → 6); letras fonéticas → letras, com variantes que o STT costuma ouvir ("alfa/alpha", "juliett/juliet", "x-ray/xray", "whisky", "nine/niner", "tree", "fife", "ait"); "runway two seven left", "27L", "pista dois sete esquerda" → `Runway("27L")`.
- **Tolerância só em palavra, nunca em número.** Palavras do vocabulário fechado aceitam distância de edição 1 (até 6 letras) ou 2; número diferente é `Wrong`, sempre.
- **Cotejamento:** frequência igual após remover zeros à direita; pista com o designador; altitude em pés ou nível equivalente; item ouvido de outro tipo não conta. Não basta "roger": sem os itens → `Missing`.

## 5. `atc-airport`

```rust
pub struct Airport { pub icao: String, pub name: String, pub pos: LatLon, pub elev_ft: f64, pub magvar: f64, pub frame: LocalFrame,
  pub calibration: Calibration, pub runways: Vec<Runway>, pub stands: Vec<Stand>, pub graph: Graph, pub stations: Vec<Station>, pub procedures: Vec<RawProcedure>, pub report: QualityReport }
impl Airport {
  pub fn build(raw: &RawAirport, prior: Option<u8>) -> Airport;   // prior = BIAS hypothesis already approved at another airport
  pub fn locate(&self, ac: &AircraftState) -> SurfaceLocation;                                   // doc 07 §3.10
  pub fn runway_in_use(&self, env: Option<&Environment>, memory: &mut RunwayMemory, now: f64) -> Option<RunwayDecision>;  // §3.9.1
  pub fn plan_taxi(&self, req: &TaxiRequest) -> Result<TaxiRoute, TaxiError>;                    // §3.5, §3.6
  pub fn suggest_stand(&self, from: Xy, current_occupied: &[Xy]) -> Option<&Stand>;              // §3.9.2
  pub fn pushback(&self, stand: &str) -> Option<PushbackPlan>;                                   // §3.9.3
  pub fn end(&self, runway: &str) -> Option<RunwayEnd<'_>>;                                      // threshold, heading, opposite
  pub fn on_runway(&self, p: Xy, margin_m: f64) -> Option<&Runway>;
  pub fn map(&self) -> MapModel;
}
pub struct TaxiRoute { pub points: Vec<Xy>, pub nodes: Vec<usize>, pub legs: Vec<Leg>, pub vias: Vec<String>, pub crossings: Vec<Crossing>, pub hold_short: Option<HoldPoint>, pub stand: Option<String>, pub length_m: f64, pub degraded: bool }
pub struct TaxiMonitor { .. }  // activate(route), clear_runway(id), update(&Airport, &AircraftState) -> Vec<TaxiEvent>, progress_m()
pub enum TaxiEvent { HoldShortApproached, HoldShortReached { runway: String }, HoldShortCrossed { runway: String, cleared: bool }, RunwayEntered { runway: String }, RunwayExited { runway: String },
  Incursion { runway: String }, OffRoute, Stopped, DestinationReached, Relocalized }
pub struct Airports { .. }     // refs + até 4 aeroportos carregados: insert, get, nearest_ref(pos), containing(pos), stations_in_range(..), zone(..), resolve(..)
pub enum Resolution { Resolved { station: Station, confidence: Confidence, score: i32 }, Ambiguous(Vec<Station>), Unknown(UnknownReason) }   // doc 06 §3.4
pub mod synthetic { pub fn alpha() -> RawAirport; pub fn bravo() -> RawAirport; pub fn uncontrolled() -> RawAirport; pub fn plan() -> FlightPlan; pub fn center_station_airport() -> RawAirport; }
```

- `RunwayMemory` guarda a última pista e desde quando a candidata nova é melhor (histerese de 10 min).
- Rota: Dijkstra por (nó, aresta de chegada) com os custos do doc 07 §3.5.2. Cruzamento de pista exige `allow_crossings`; sem permissão devolve `TaxiError::CrossingRequired(Vec<String>)`.
- **Aeroportos fictícios** (`synthetic`), no Atlântico Sul, longe de qualquer aeroporto real, nomes que dizem "Fictício":
  - `ZZAA` "Aurora", 300 ft: pistas 09/27 (3.000 m, ILS) e 04/22 (1.800 m) que não se cruzam; vias A, B, C, D e E, com um trajeto que **precisa** cruzar a 04/22, um trecho curto sem nome, uma via `CLOSED`; 8 posições com um rótulo duplicado; ATIS, Clearance, Ground, Tower, Departure e Approach; SID e STAR. Calibração H1.
  - `ZZBB` "Boreal", 1.200 ft, a cerca de 110 NM: pista única 15/33, sem Clearance (delegação para Ground) e sem Departure; `BIAS` na hipótese H6, para provar a calibração.
  - `ZZCC` "Campo Ficticio": pista única, só CTAF, sem grafo de táxi (nível `NO_GRAPH`).
  - Uma estação Center no aeroporto `ZZAA` e outra em `ZZBB`.

## 6. `atc-engine`

```rust
pub struct World<'a> { pub now: f64, pub ac: &'a AircraftState, pub radios: &'a Radios, pub plan: &'a FlightPlan, pub traffic: &'a [TrafficTarget], pub airports: &'a Airports, pub connected: bool }
pub struct PilotTx { pub text: String, pub from: TxFrom /* Pilot|Pm */, pub com: u8, pub low_confidence: bool }
pub struct TurnPlan { pub version: u64, pub resolution: Resolution, pub station: Option<Station>, pub parsed: Parsed, pub options: Vec<PlannedAction>, pub default: usize }
pub struct PlannedAction { pub action: Action, pub rendered: Rendered }
pub enum Output { Say { station: Station, action: Action, rendered: Rendered }, PhaseChanged { from: Phase, to: Phase }, Issued(Action), Acknowledged(Action), ReadbackBad(Readback),
  HandoffDone { from: Option<Station>, to: Station }, Route(Option<TaxiRoute>), Silent(SilentReason), Alert(Alert) }

impl Engine {
  pub fn new(cfg: EngineConfig) -> Self;                      // profile, callsign override, transition_alt, params (doc 05 §1.2 P1)
  pub fn tick(&mut self, w: &World) -> Vec<Output>;           // phases, timers, handoffs, deviations, ATIS, landing clearance, incursions
  pub fn plan_turn(&self, w: &World, tx: &PilotTx) -> TurnPlan;            // pure
  pub fn apply(&mut self, w: &World, plan: &TurnPlan, option: usize, text: Option<String>) -> Vec<Output>;  // stale version → replans once
  pub fn cues(&self, w: &World) -> Vec<Cue>;                  // what the pilot can say now, best first
  pub fn view(&self) -> EngineView;                           // phase, active, expected, strips, route, pending, assigned
  pub fn grounded(&self, w: &World) -> GroundedValues;        // for Guard
  pub fn retune(&mut self, com: u8, choice: Option<String>);  // user picks a station on an ambiguous frequency
}
pub struct Pm { .. }   // level 0..=3; on(&mut self, outs: &[Output], e: &Engine, w: &World, cfg) -> Vec<PmAct>;  order(PmOrder, ..) -> Vec<PmAct>
pub enum PmAct { Intercom(String), Transmit(String), Propose(SimCommand) }
```

Regras para não errar:

1. **Um só controlador ativo** (doc 05 §4.4). `debug_assert!` depois de cada passo.
2. **O motor nunca troca a frequência.** Só um controlador resolvido na frequência sintonizada responde; frequência sem estação = `Silent`, nunca uma resposta inventada.
3. Uma autorização nasce `Pending`; só vira vigente (`Acknowledged`) quando o cotejamento está completo. `Taxi` só ativa o monitor depois do cotejamento.
4. Depois do cotejamento correto, se a condição do doc 05 §5.2 já vale, o controlador junta `ReadbackCorrect` e `Handoff` em duas falas seguidas.
5. Primeira chamada em Departure, Center ou Approach → `RadarContact` seguido da instrução devida (subida, descida, direto ao fixo ou aproximação).
6. Controle radar simplificado da v0.1: Departure sobe para o cruzeiro (ou FL limite do setor) e manda direto ao primeiro fixo do plano; Center mantém e manda descer quando faltar `altitude/300` NM (regra 3:1) até o topo da zona terminal; Approach desce à altitude do FAF (ou elevação + 3.000 ft, `AppRule`), e autoriza a aproximação dos dados a menos de 25 NM; sem aproximação nos dados, vetor para a final e "report established".
7. Torre: `Land` quando `Final` e pista livre; pista ocupada → `ContinueApproach`; ocupada a menos de 1 NM → `GoAround`.
8. Tempo sempre de `World.now`; nenhum `Instant::now()`.
9. `Emergency` por fala ou squawk 7700 suspende os handoffs não essenciais; 7600 → `LostComm`.
10. Perda de conexão congela o motor (`connected=false` → `tick` devolve vazio).

**PM** nível 0: avisa no interfone. Nível 1: transmite quando pedido; coteja se `pm_reads_back`. Nível 2: propõe sintonia e squawk (o piloto confirma). Nível 3 na v0.1 = nível 2 (doc 08 §3.7 deixa a automação ampliada para a Fase 7). **No simulador de demonstração** existe `autopilot_crew`, em que o PM faz todas as chamadas e as sintonias são aceitas sozinhas; não vale para o MSFS.

## 7. `atc-sim`

- `demo::DemoSim::new(seed) -> DemoSim` implementa `SimLink`. Aeronave simples `ZZ-DMO` (pistão rápido: táxi 15 kt, rotação 90 kt, subida 1.800 ft/min, cruzeiro 220 kt, final 110 kt), curvas a 3°/s, física em passos de 0,1 s de tempo simulado; a aceleração (1 a 60 vezes) é do relógio da sessão.
  - Recebe ordens por `obey(DemoOrder)`: `Pushback { heading_true, meters }`, `Taxi(Vec<LatLon>)`, `LineUp(EndGeo)`, `Takeoff(EndGeo)`, `Climb(f64)`, `Descend(f64)`, `Heading(f64)`, `Direct(LatLon)`, `Approach(EndGeo)`, `GoAround { alt_ft }`, `Hold`, `Shutdown`. Depois do toque, freia, livra na saída seguinte e para.
  - Vento, QNH e temperatura fixos por aeroporto; `inject(Fault)` para testes: `Disconnect`, `Teleport(LatLon)`, `RunwayBlocked(String)`, `RadioFailure`.
- `simconnect::MsfsLink::open(path: Option<&Path>) -> Result<MsfsLink, String>`: carrega `SimConnect.dll` em tempo de execução (ordem: caminho configurado, pasta do executável, `MSFS_SDK\SimConnect SDK\lib`), sem `.lib`. Laço por `SimConnect_GetNextDispatch` dentro de `poll`. Grupos e taxas do doc 03 §3.7, SimVars dos §3.5–3.6, Facilities do §3.11, comandos do §3.12, reconexão do §3.2.2 (a cada 5 s, sem travar).
  - Estruturas `#[repr(C, packed)]`; teste de `size_of`/`offset_of` de cada uma. Todo tamanho vindo da DLL é conferido antes de ler. Nenhum ponteiro sai do módulo.
  - Um `SimConnect.dll` falso (crate de teste `tests/fake-simconnect`, `cdylib`) exporta as mesmas funções com respostas roteirizadas: exercita o carregamento e o desempacotamento sem o simulador. Não prova compatibilidade com o MSFS real; isso fica registrado como não verificado.
- Plano de voo: `SimConnect_RequestSystemState("FlightPlan")` → caminho do `.PLN` → leitura dos campos `DepartureID`, `DestinationID`, `CruisingAlt`, `FPType`, `ATCWaypoint` (doc 03 §3.10). Falhou → `source: User` pela janela.

## 8. `atc-voice` (executável)

Laço: lê quadro → executa → responde; `stderr` só para diagnóstico. Carrega modelo sob demanda e guarda no máximo **um** STT e **um** TTS. Carrega a biblioteca nativa por `libloading` a partir de `voice/` ao lado do executável; ausente → `Error` com texto claro, e o aplicativo segue por texto. Threads = metade dos núcleos físicos, máximo 4. Fim do `stdin` ou `Quit` → termina. Modelos, funções nativas e licenças: ADR-0021.

`atc-voice --selftest` sintetiza e transcreve uma frase por idioma e imprime memória e tempos. `atc-voice --fetch` baixa os modelos do endereço oficial, confere o SHA-256 gravado no código e extrai; nada de modelo no repositório.

## 9. `atc-app`

Biblioteca (testável sem janela) + `main.rs`.

| Módulo | Conteúdo |
|---|---|
| `session` | `Session::new(link: Box<dyn SimLink>, deps, settings)`, `step(now) -> ()`, `command(UiCommand)`, `model() -> UiModel`. Dona de `Engine`, `Pm`, `Guard`, `Airports`. Sem thread própria: quem chama dá o passo (janela: 20 Hz em thread; teste: o mais rápido possível) |
| `demo_bridge` | converte `Output::Acknowledged(Action)` em `DemoOrder` |
| `voice_client` | sobe/derruba `atc-voice.exe`, aquece o STT quando o PTT desce, encerra após `voice_idle_s` (90 s), reinicia uma vez se cair |
| `audio` | `cpal`: captura (converte para 16 kHz mono) e reprodução; efeito de rádio (passa-faixa 300–3.000 Hz, compressão leve, ruído proporcional à distância, clique do squelch) aplicado à fala dos controladores, **não** ao interfone; `stop()` cala em um bloco de áudio |
| `ptt` | leitura do teclado (`GetAsyncKeyState`) e de joystick (`joyGetPosEx`) a 50 Hz; dois botões; o primeiro pressionado vence |
| `ai` | `claude-haiku-5-5` por HTTPS com esquema JSON; prazo de 4 s; só escolhe entre as `options` do plano e reescreve a frase; passa por `validate`; rejeição ou erro → gabarito. Também conversa no interfone. Disjuntor: 3 falhas → desliga por 60 s |
| `store` | `settings.json`, `airports/*.json`, `flights/*.jsonl`, `audit.jsonl` (ADR-0022); gravação atômica (arquivo temporário + renomear) |
| `secrets` | Gerenciador de Credenciais do Windows (`CredWriteW`/`CredReadW`), nunca em arquivo nem em log |
| (crate `atc-ui`) | janela: `run(model: ModelSource, commands: Sender<UiCommand>)` |

Linha de comando: `atc-ai` (janela), `--demo` (abre já no simulador de demonstração), `--headless-demo [--seed N] [--profile icao|faa|br] [--voice-loop]` (voo completo sem janela, o mais rápido possível; imprime a transcrição; código 0 se chegou ao estacionamento; com `--voice-loop`, cada fala da tripulação é sintetizada e reconhecida antes de entrar no motor), `--memory` (memória própria e do processo de voz), `--msfs-report [segundos]` (diagnóstico da ligação com o MSFS, só leitura), `--soak N` (prova longa: N voos seguidos na janela, com a memória registrada em `prova-longa.txt`), `--help`.

Voz por estação: um resumo (`fnv1a`) do id da estação escolhe voz (10), velocidade (0,95 a 1,10) e tom (−5 % a +5 %, por reamostragem na reprodução); mesma estação, mesma voz, sempre.

### 9.1 Desenho da janela

Conceito: **a ficha de progressão de voo**, a tira de papel que os controladores usam. O usuário não lê um painel de dados: vê a autorização ganhar "visto" enquanto coteja.

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ ● MSFS conectado   N123AB   TÁXI PARA DECOLAGEM   ZZAA        [compacto] [⚙] [■ PARAR] │
├───────────────────────┬──────────────────────────────────┬───────────────────┤
│ FICHAS                │ MAPA                             │ RÁDIO             │
│ ┌───────────────────┐ │  pistas, vias com nome, rota em  │ COM1 ▸ 121.900    │
│ │ Aurora Ground      │ │  destaque, ponto de espera em    │   Aurora Ground   │
│ │ TÁXI  PISTA 27  ✔ │ │  âmbar, aeronave, tráfego        │   espera 118.700 ⇄│
│ │ VIA A B           │ │  (em voo: distância e proa do    │ COM2   ...        │
│ │ ANTES DA 27   ○   │ │  destino e zonas)                │ PRÓXIMO           │
│ └───────────────────┘ │                                  │ Aurora Tower      │
│  fichas antigas,       │                                  │ 118.700 [sintonizar]│
│  menores e apagadas    │                                  │ SQUAWK 4271       │
├───────────────────────┴──────────────────────────────────┴───────────────────┤
│ COLA: [Pedir táxi] "Aurora Ground, N123AB, request taxi"   [Pedir repetição]  │
│ conversa (rádio e interfone em cores e rótulos diferentes)                     │
│ [● segurar para falar no RÁDIO] [● INTERFONE]   escrever…              [enviar]│
└──────────────────────────────────────────────────────────────────────────────┘
```

- **Cola:** a frase exata para o que se pode pedir agora. Clicar transmite como texto; segurar o PTT e ler em voz alta também serve. É o que torna o app utilizável por quem não sabe fraseologia.
- Paleta "cabine à noite": fundo `#0E1116`, painel `#161B22`, papel da ficha `#E9E2CF` com tinta `#1B1B1B`, verde de visto `#2E9E5B`, âmbar `#E0A526`, vermelho `#D5473F`, texto `#D7DCE2`, texto fraco `#8791A0`. Estado sempre com símbolo **e** cor.
- Tela inicial sem simulador: três botões grandes — "Conectar ao MSFS 2020", "Voo de demonstração", "Configurar voz".
- Modo compacto: faixa de 420×150, sempre no topo, com controlador ativo, frequências, item pendente, última fala, PTT e PARAR.
- **PARAR** visível em todos os modos; parado, a barra inteira fica vermelha com "Retomar".
- Redesenha só quando algo muda ou a até 10 Hz; em repouso o uso de CPU deve ficar perto de zero.
- Primeira execução: aviso "somente para simulação" e lista de conferência do ATC nativo (doc 06 §3.8).

## 10. Critérios de aceite da v0.1

| # | Critério | Como se prova |
|---|---|---|
| A1 | `atc-ai --headless-demo` sai do portão em ZZAA e chega ao portão em ZZBB, sem IA, só com texto passando pelo entendimento | teste de integração |
| A2 | Nunca há dois controladores ativos; nenhuma fala sem estação resolvida; todo número falado consta na fundamentação | conferido a cada passo do A1 |
| A3 | Mesmo cenário duas vezes = mesma transcrição, byte a byte | teste |
| A4 | Cotejamento errado é corrigido; ausente é cobrado; frequência errada recebe redirecionamento; sem estação, silêncio | cenários |
| A5 | Cada linha do doc 05 §14 que existe na v0.1 (1, 3 a 12) tem cenário | testes |
| A6 | Só `Guard` cria `ApprovedCommand` | teste de compilação que falha (`compile_fail`) |
| A7 | Parada de emergência cala áudio e bloqueia comandos em até 500 ms | teste |
| A8 | Voz de ida e volta: TTS → filtro de rádio → STT → entendimento devolve os itens críticos | `--selftest` e corpus |
| A9 | Memória e CPU dentro das metas de 1.1, ou o desvio registrado | medição na máquina de desenvolvimento |
| A10 | SimConnect: estruturas e fluxo provados com a DLL falsa | teste; **MSFS real fica não verificado** |

## 11. Divisão do trabalho

O arquiteto (Opus 5.6 Extra) só planeja e revisa relatórios. Código: agentes Opus 5.6 em esforço baixo. Testes: agentes Sonnet 5.6 em esforço médio, que escrevem testes e relatam falhas, sem corrigir o código do produto. Correções voltam para Opus baixo.

| Pacote | Dono do caminho | Depende de |
|---|---|---|
| P1 contratos e workspace | `Cargo.toml`, `src/contracts` | — |
| P2 fraseologia | `src/phrase` | P1 |
| P3 aeroporto | `src/airport` | P1 |
| P4 simulador de demonstração | `src/sim` (`demo`) | P1, P3 |
| P5 SimConnect | `src/sim` (`simconnect`), `tests/fake-simconnect` | P1 |
| P6 voz | `src/voice` | P1 |
| P7 motor e copiloto | `src/engine` | P2, P3 |
| P8 sessão, gravação, linha de comando | `src/app` sem `audio`, `ptt`, `ai`, `secrets` | P4, P7 |
| P9 áudio, PTT, cliente de voz, IA, segredos | módulos restantes de `src/app` | P1, P6 |
| P10 janela | `src/ui` | P1 |
| T1… testes | `tests/`, `src/*/tests` | o pacote testado |

Regras comuns: ninguém edita arquivo de outro pacote; mudança em `contracts` é pedida ao arquiteto; `cargo` com `-j 3` no máximo; `cargo fmt` e `cargo clippy -D warnings` limpos antes de entregar; dependência nova só se estiver em `[workspace.dependencies]`.
