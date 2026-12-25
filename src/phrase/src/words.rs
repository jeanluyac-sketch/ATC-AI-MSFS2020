//! Closed vocabulary. Every variant maps to one language-neutral concept, so the grammar is written once.

use std::collections::HashMap;
use std::sync::LazyLock;

use atc_contracts::atc::Lang;

pub const PHONETIC_EN: [&str; 26] = [
    "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel", "india", "juliett",
    "kilo", "lima", "mike", "november", "oscar", "papa", "quebec", "romeo", "sierra", "tango",
    "uniform", "victor", "whiskey", "x-ray", "yankee", "zulu",
];
pub const PHONETIC_PT: [&str; 26] = [
    "alfa", "bravo", "charlie", "delta", "eco", "foxtrot", "golf", "hotel", "índia", "juliett",
    "kilo", "lima", "mike", "november", "oscar", "papa", "quebec", "romeo", "sierra", "tango",
    "uniform", "victor", "whiskey", "x-ray", "yankee", "zulu",
];
/// Spellings recognisers produce besides the tables above.
const PHONETIC_VARIANTS: &[(&str, char)] = &[
    ("alfa", 'a'),
    ("charly", 'c'),
    ("eco", 'e'),
    ("fox", 'f'),
    ("foxtrott", 'f'),
    ("golfe", 'g'),
    ("juliet", 'j'),
    ("juliete", 'j'),
    ("julieta", 'j'),
    ("quilo", 'k'),
    ("maique", 'm'),
    ("novembro", 'n'),
    ("romeu", 'r'),
    ("uniforme", 'u'),
    ("vitor", 'v'),
    ("whisky", 'w'),
    ("uisque", 'w'),
    ("xray", 'x'),
    ("ianque", 'y'),
    ("yankey", 'y'),
    ("zulo", 'z'),
    ("brabo", 'b'),
];

pub fn phonetic(c: char, lang: Lang) -> &'static str {
    let table = match lang {
        Lang::En => &PHONETIC_EN,
        Lang::Pt => &PHONETIC_PT,
    };
    match c.to_ascii_lowercase() {
        c @ 'a'..='z' => table[(c as u8 - b'a') as usize],
        _ => "",
    }
}

pub fn letter_of(raw: &str) -> Option<char> {
    if let Some(i) = PHONETIC_EN.iter().position(|w| *w == raw) {
        return Some((b'a' + i as u8) as char);
    }
    PHONETIC_VARIANTS
        .iter()
        .find(|(w, _)| *w == raw)
        .map(|(_, c)| *c)
}

/// Heard from real synthesised and recognised calls; believed only where a letter is expected.
const HEARD_AS_LETTERS: &[(&str, char)] = &[
    ("dlta", 'd'),
    ("mak", 'm'),
    ("michael", 'm'),
    ("mickael", 'm'),
    ("acar", 'o'),
    ("ascar", 'o'),
    ("ocar", 'o'),
    ("scar", 'o'),
];

/// How a word sounds, roughly, so that "maick", "mayk" and "maique" are one.
fn sound(raw: &str) -> String {
    let mut s = raw.replace('-', "");
    for (a, b) in [
        ("ph", "f"),
        ("ch", "x"),
        ("sh", "x"),
        ("qu", "k"),
        ("q", "k"),
        ("ck", "k"),
        ("c", "k"),
        ("y", "i"),
        ("w", "v"),
        ("h", ""),
    ] {
        s = s.replace(a, b);
    }
    let mut out = String::new();
    for c in s.chars() {
        if !out.ends_with(c) {
            out.push(c);
        }
    }
    if out.len() > 2 && out.ends_with(['a', 'e', 'i', 'o', 'u']) {
        out.pop();
    }
    out
}

/// Every known spelling of a letter with its sound.
fn letter_sounds() -> &'static [(String, char)] {
    static SOUNDS: LazyLock<Vec<(String, char)>> = LazyLock::new(|| {
        let table = |t: [&'static str; 26]| ('a'..='z').zip(t).map(|(c, w)| (w, c));
        let words = table(PHONETIC_EN).chain(table(PHONETIC_PT));
        words
            .chain(PHONETIC_VARIANTS.iter().copied())
            .chain(HEARD_AS_LETTERS.iter().copied())
            .map(|(w, c)| (sound(&fold(w)), c))
            .collect()
    });
    &SOUNDS
}

/// Edits between two sounds. Recognisers mostly miss the vowels, so a consonant weighs double.
fn sound_distance(a: &str, b: &str) -> usize {
    let weight = |c: char| if "aeiou".contains(c) { 1 } else { 2 };
    let b: Vec<char> = b.chars().collect();
    let mut row = vec![0];
    for c in &b {
        row.push(row[row.len() - 1] + weight(*c));
    }
    for ca in a.chars() {
        let mut diag = row[0];
        row[0] += weight(ca);
        for (j, cb) in b.iter().enumerate() {
            let swap = match (ca, *cb) {
                (x, y) if x == y => 0,
                ('d', 't') | ('t', 'd') | ('b', 'p') | ('p', 'b') => 1,
                (x, y) => weight(x).max(weight(y)),
            };
            let best = (diag + swap)
                .min(row[j + 1] + weight(ca))
                .min(row[j] + weight(*cb));
            diag = row[j + 1];
            row[j + 1] = best;
        }
    }
    row[b.len()]
}

/// The letter whose name sounds exactly like this.
pub fn sounds_like_letter(raw: &str) -> Option<char> {
    if raw.len() < 3 {
        return None;
    }
    let heard = sound(raw);
    let all = letter_sounds();
    all.iter().find(|(s, _)| *s == heard).map(|(_, c)| *c)
}

/// The letter a misspelt word stands for, and how far it is. Only one clear winner counts.
/// Ask only where a letter is expected: "mac" is an ordinary word elsewhere.
pub fn letter_like(raw: &str) -> Option<(char, usize)> {
    if !raw.is_ascii() || !(3..=MAX_WORD).contains(&raw.len()) {
        return None;
    }
    let heard = sound(raw);
    let mut best = [usize::MAX; 26];
    for (known, c) in letter_sounds() {
        let slot = &mut best[(*c as u8 - b'a') as usize];
        *slot = sound_distance(&heard, known).min(*slot);
    }
    let (at, d) = best.iter().copied().enumerate().min_by_key(|(_, d)| *d)?;
    let second = best
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != at)
        .map(|(_, d)| *d)
        .min()?;
    let max = match heard.len() {
        0..=2 => 0,
        3..=4 => 1,
        _ => 2,
    };
    (d <= max && second >= d + 2 || d == 0 && second > 0).then_some(((b'a' + at as u8) as char, d))
}

/// "" marks filler words, "greet" courtesy; both are free in a validated text.
const VOCAB_EN: &[(&str, &str)] = &[
    ("skip", "or its code number im well were weve"),
    (
        "",
        "the a an of to too for and on at in is it use your you i we our please are with as filed then this that be from flight back airport point sir o",
    ),
    (
        "greet",
        "hello hi good day morning evening afternoon night goodbye bye thanks thank",
    ),
    ("runway", "runway runways rwy"),
    ("cleared", "cleared"),
    ("clear", "clear"),
    ("clearance", "clearance"),
    ("takeoff", "takeoff"),
    ("departure", "departure departing"),
    ("land", "land landing"),
    ("touch", "touch"),
    ("lineup", "lineup"),
    ("wait", "wait"),
    ("push", "push pushback pushing"),
    ("approved", "approved"),
    ("taxi", "taxes taxy taxi taxiing"),
    ("via", "via taxiway"),
    ("hold", "hold holding"),
    ("short", "short"),
    ("cross", "cross crossing"),
    ("climb", "climb climbing"),
    ("descend", "descend descending descent"),
    ("maintain", "maintain maintaining"),
    ("altitude", "altitude"),
    ("feet", "feet ft foot"),
    ("level", "level fl"),
    ("heading", "heading hdg"),
    ("turn", "turn turning"),
    ("left", "left"),
    ("right", "right"),
    ("center", "center centre"),
    ("speed", "speed reduce reducing increase"),
    ("knots", "knots knot kts kt"),
    ("squawk", "squawk squawking squak transponder"),
    ("qnh", "qnh altimeter"),
    ("freq", "contact contacting monitor monitoring frequency"),
    ("change", "change switch"),
    ("wind", "wind"),
    ("calm", "calm"),
    ("passing", "passing leaving through"),
    ("request", "request requesting requests like want"),
    ("ready", "ready"),
    ("established", "established"),
    ("final", "final"),
    ("vacated", "vacated"),
    ("vacate", "vacate exit"),
    ("approach", "approach ils rnav vor visual localizer"),
    ("goaround", "goaround"),
    ("goingaround", "goingaround"),
    ("radio", "radio"),
    ("check", "check"),
    ("howread", "howread"),
    ("sayagain", "sayagain repeat"),
    ("confirm", "confirm"),
    ("mayday", "mayday"),
    ("panpan", "panpan"),
    ("emergency", "emergency"),
    ("cancel", "cancel cancelling canceling"),
    ("minimum", "minimum"),
    ("fuel", "fuel"),
    ("unable", "unable"),
    (
        "negative",
        "nope nah wont didnt doesnt isnt wasnt arent havent hasnt shouldnt couldnt wouldnt wrong incorrect disregard ignore refuse neither nor negative no not cannot cant dont never",
    ),
    ("affirm", "affirm affirmative yes"),
    ("ack", "roger wilco copy copied"),
    ("standby", "standby"),
    ("correction", "correction"),
    ("parking", "parking stand gate ramp apron"),
    ("progressive", "progressive"),
    ("info", "information info atis"),
    ("miles", "mile miles nm"),
    ("oclock", "oclock"),
    ("degrees", "degrees degree"),
    ("direct", "direct"),
    ("vectors", "vector vectors"),
    ("weather", "weather"),
    ("position", "position downwind base inbound abeam overhead"),
    ("withyou", "withyou checkin"),
    ("resume", "resume"),
    ("own", "own navigation"),
    ("arrival", "arrival star"),
    ("circuit", "circuit traffic pattern hand"),
    ("temperature", "temperature visibility"),
    ("station", "tower ground delivery control radar"),
    ("ifr", "ifr"),
    ("vfr", "vfr"),
    ("tune", "tune"),
    ("stop", "stop"),
    ("readback", "readback"),
];

const VOCAB_PT: &[(&str, &str)] = &[
    ("skip", "ou numero"),
    ("howread", "howread"),
    (
        "",
        "o a os as um de do da dos das em no na ao e para pra ate por favor com que se sua seu esta estamos uso pela pelo aeroporto senhor voo",
    ),
    (
        "greet",
        "ola oi bom boa dia tarde noite obrigado obrigada tchau logo",
    ),
    ("runway", "pista pistas runway"),
    ("cleared", "autorizado autorizada autorizados"),
    ("clearance", "autorizacao"),
    ("takeoff", "decolar decolagem decolando"),
    ("departure", "saida partida"),
    ("land", "pousar pouso pousando"),
    ("touch", "toque"),
    ("lineup", "alinhe alinhar alinhando alinhamos alinho alinha"),
    ("push", "pushback reboque push"),
    ("approved", "aprovado"),
    ("taxi", "taxi taxiar taxiando taxie taxear"),
    ("via", "via taxiway"),
    ("short", "antes"),
    ("hold", "espera ponto"),
    ("cross", "cruze cruzar cruzando cruzo cruzamos cruza"),
    ("climb", "suba subir subindo subo subimos subida sobe"),
    ("descend", "desca descer descendo descemos descida desce"),
    (
        "maintain",
        "mantenha manter mantendo mantem mantemos mantenho",
    ),
    ("altitude", "altitude"),
    ("feet", "pes ft"),
    ("level", "nivel fl"),
    ("heading", "proa"),
    ("turn", "curva vire virando"),
    ("left", "esquerda"),
    ("right", "direita"),
    ("center", "centro central"),
    ("speed", "velocidade reduza reduzindo reduzir"),
    ("knots", "nos kt kts"),
    (
        "squawk",
        "acione acionando acionar squawk transponder codigo",
    ),
    ("qnh", "ajuste altimetro qnh"),
    (
        "freq",
        "chame chamar chamando chamaremos contate contatar frequencia",
    ),
    ("change", "troca trocar mudanca mudar troque mude"),
    ("wind", "vento"),
    ("calm", "calmo"),
    ("passing", "passando livrando cruzamento"),
    (
        "request",
        "pede pedindo pedir pediria solicito solicita solicitamos solicitar peco pedimos requer requisita gostaria quero queremos",
    ),
    ("ready", "pronto pronta prontos"),
    (
        "established",
        "estabilizado estabilizada estabilizados estabelecido estabelecida",
    ),
    ("final", "final"),
    ("vacated", "livre livrei livramos livrou livrada livrado"),
    ("vacate", "livraremos livrar livrarei"),
    ("approach", "aproximacao ils rnav vor visual"),
    ("goaround", "arremeta arremeter arremeteremos arremetida"),
    ("goingaround", "arremetendo arremetemos"),
    ("radio", "radio"),
    ("check", "teste check cheque checagem"),
    ("sayagain", "repita repete repetir"),
    ("confirm", "confirme confirma confirmar"),
    ("mayday", "mayday"),
    ("panpan", "panpan"),
    ("emergency", "emergencia"),
    (
        "cancel",
        "cancele cancelar cancela cancelo cancelando cancelamos",
    ),
    ("minimum", "minimo"),
    ("fuel", "combustivel"),
    (
        "unable",
        "impossibilitado impossibilitada impossivel incapaz unable",
    ),
    (
        "negative",
        "errado errada incorreto incorreta desconsidere desconsiderar ignore jamais nem negado negativo nao nunca",
    ),
    ("affirm", "afirmativo afirmo positivo sim"),
    (
        "ack",
        "ciente entendido recebido copiado copiamos roger wilco",
    ),
    ("standby", "aguarde aguardando standby"),
    (
        "correction",
        "corrija retificando retifico digo retificacao correcao corrigindo",
    ),
    ("parking", "patio estacionamento box portao vaga"),
    ("progressive", "progressivo"),
    ("info", "informacao atis"),
    ("miles", "milha milhas"),
    ("oclock", "hora horas"),
    ("degrees", "graus"),
    ("direct", "direto"),
    ("vectors", "vetor vetores vetoracao"),
    ("weather", "meteorologia tempo"),
    ("position", "posicao perna bloqueio travessao"),
    ("withyou", "escuta contigo"),
    ("resume", "reassuma reassumindo"),
    ("own", "navegacao propria"),
    ("arrival", "chegada"),
    ("circuit", "circuito trafego"),
    ("temperature", "temperatura visibilidade"),
    ("station", "torre solo controle radar"),
    ("ifr", "ifr"),
    ("vfr", "vfr visuais"),
    ("tune", "sintonize sintoniza sintonizar"),
    ("stop", "pare parar"),
    ("readback", "coteje coteja cotejar cotejamento"),
];

/// Two words the recogniser may split; joined before anything else.
pub const PAIRS: &[(&str, &str, &str)] = &[
    ("i", "mean", "correction"),
    ("my", "mistake", "correction"),
    ("make", "that", "correction"),
    ("or", "rather", "correction"),
    ("ou", "melhor", "correcao"),
    ("quer", "dizer", "correcao"),
    ("com", "voce", "contigo"),
    ("me", "escuta", "howread"),
    ("me", "recebe", "howread"),
    ("me", "copia", "howread"),
    ("take", "off", "takeoff"),
    ("line", "up", "lineup"),
    ("lining", "up", "lineup"),
    ("say", "again", "sayagain"),
    ("go", "around", "goaround"),
    ("going", "around", "goingaround"),
    ("stand", "by", "standby"),
    ("push", "back", "pushback"),
    ("run", "way", "runway"),
    ("read", "back", "readback"),
    ("with", "you", "withyou"),
    ("checking", "in", "checkin"),
    ("pan", "pan", "panpan"),
    ("may", "day", "mayday"),
    ("x", "ray", "xray"),
    ("o", "clock", "oclock"),
    ("you", "read", "howread"),
    ("diga", "novamente", "repita"),
];

pub fn vocab(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::En => VOCAB_EN,
        Lang::Pt => VOCAB_PT,
    }
}

pub fn concept(raw: &str, lang: Lang) -> Option<&'static str> {
    type Index = HashMap<&'static str, &'static str>;
    static EN: LazyLock<Index> = LazyLock::new(|| index(VOCAB_EN));
    static PT: LazyLock<Index> = LazyLock::new(|| index(VOCAB_PT));
    fn index(table: &'static [(&'static str, &'static str)]) -> Index {
        let mut out = Index::new();
        for (concept, words) in table {
            for word in words.split(' ') {
                out.entry(word).or_insert(concept);
            }
        }
        out
    }
    let index = match lang {
        Lang::En => &EN,
        Lang::Pt => &PT,
    };
    index.get(raw).copied()
}

/// Longer than any vocabulary word: not worth comparing.
const MAX_WORD: usize = 24;

/// Spelling tolerance, only towards vocabulary words; a tie between concepts is no match.
pub fn fuzzy_concept(raw: &str, lang: Lang) -> Option<&'static str> {
    if raw.len() > MAX_WORD {
        return None;
    }
    let max = tolerance(raw)?;
    let mut best: Option<(usize, &'static str)> = None;
    let mut tie = false;
    for (c, words) in vocab(lang) {
        for w in words.split(' ').filter(|w| w.len() >= 4) {
            let d = distance(raw, w);
            if d > max {
                continue;
            }
            match best {
                Some((b, _)) if d > b => {}
                Some((b, bc)) if d == b => tie |= bc != *c,
                _ => {
                    best = Some((d, c));
                    tie = false;
                }
            }
        }
    }
    best.filter(|_| !tie).map(|(_, c)| c)
}

fn tolerance(raw: &str) -> Option<usize> {
    match raw.len() {
        0..=3 => None,
        4..=6 => Some(1),
        _ => Some(2),
    }
}

/// Same word, allowing the spelling tolerance. Never call it with number words.
pub fn similar(heard: &str, known: &str) -> bool {
    heard == known || tolerance(known).is_some_and(|max| distance(heard, known) <= max)
}

pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let sub = diag + usize::from(ca != *cb);
            diag = row[j + 1];
            row[j + 1] = sub.min(diag + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

/// Lower case without Portuguese accents.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(fold_char)
        .collect()
}

fn fold_char(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'ê' | 'è' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ô' | 'õ' | 'ò' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }
}
