//! Acceptance tests: pilot speech corpus, real recogniser output, readback safety, controller
//! wording, validator, hostile input and intercom. A test ignored with "BUG:" exposes a defect
//! still open.

use std::time::Instant;

use atc_contracts::atc::*;
use atc_contracts::geo::LatLon;
use atc_phrase::Readback;
use atc_phrase::*;

fn registration(lang: Lang) -> Callsign {
    Callsign {
        written: if lang == Lang::En { "N123AB" } else { "PT-ABC" }.into(),
        airline: None,
    }
}

fn parse_ctx(lang: Lang) -> ParseCtx {
    ParseCtx {
        callsign: Some(registration(lang)),
        stations: [
            "Boreal Ground",
            "Boreal Tower",
            "Boreal Approach",
            "Boreal Solo",
            "Boreal Torre",
            "Boreal Controle",
        ]
        .map(String::from)
        .to_vec(),
        runways: ["09", "27L", "27R", "18C"].map(String::from).to_vec(),
        vias: ["A", "B", "C"].map(String::from).to_vec(),
        names: ["SBSP", "Boreal", "Congonhas"].map(String::from).to_vec(),
    }
}

fn heard(text: &str, lang: Lang) -> Parsed {
    parse(text, lang, &parse_ctx(lang))
}

fn alt_setting(hpa: u16, inhg_x100: u16) -> Item {
    Item::Altimeter(Altimeter { hpa, inhg_x100 })
}

/// "R27L H27L X09 A5000 D270 S180 Q4271 F118700 L=Boreal V=A,B K=TO P1013 G2992".
fn items(spec: &str) -> Vec<Item> {
    spec.split_whitespace()
        .map(|t| {
            if let Some(v) = t.strip_prefix("L=") {
                return Item::Limit(v.into());
            }
            if let Some(v) = t.strip_prefix("V=") {
                return Item::Via(v.split(',').map(String::from).collect());
            }
            if let Some(v) = t.strip_prefix("K=") {
                return Item::Clearance(match v {
                    "TO" => ClearanceVerb::Takeoff,
                    "LD" => ClearanceVerb::Land,
                    "TG" => ClearanceVerb::TouchAndGo,
                    "LU" => ClearanceVerb::LineUp,
                    "PB" => ClearanceVerb::Pushback,
                    "AP" => ClearanceVerb::Approach,
                    "GA" => ClearanceVerb::GoAround,
                    _ => panic!("verb {v}"),
                });
            }
            let (kind, v) = t.split_at(1);
            match kind {
                "R" => Item::Runway(v.into()),
                "H" => Item::HoldShort(v.into()),
                "X" => Item::CrossRunway(v.into()),
                "A" => Item::Altitude(v.parse().unwrap()),
                "D" => Item::Heading(v.parse().unwrap()),
                "S" => Item::Speed(v.parse().unwrap()),
                "Q" => Item::Squawk(v.parse().unwrap()),
                "F" => Item::Frequency(v.parse::<u32>().unwrap() * 1000),
                "P" => alt_setting(v.parse().unwrap(), 0),
                "G" => alt_setting(0, v.parse().unwrap()),
                _ => panic!("item {t}"),
            }
        })
        .collect()
}

// ---------------------------------------------------------------- 1. corpus

/// (utterance, intent, items, call sign: F full, S short, N none, O other; true = fails today)
type Case = (&'static str, Intent, &'static str, char, bool);

use Intent::*;

const RB: Intent = Intent::Readback;

const CORPUS_EN: &[Case] = &[
    (
        "boreal ground november one two three alpha bravo request taxi",
        RequestTaxi,
        "",
        'F',
        false,
    ),
    (
        "ground november 123 alpha bravo requesting taxy to the active",
        RequestTaxi,
        "",
        'F',
        false,
    ),
    (
        "uh boreal ground uh n123ab request taxi information alpha",
        RequestTaxi,
        "",
        'F',
        false,
    ),
    (
        "request taxi three alpha bravo",
        RequestTaxi,
        "",
        'S',
        false,
    ),
    (
        "three alpha bravo ready to taxi",
        RequestTaxi,
        "",
        'S',
        false,
    ),
    (
        "hello boreal ground 123ab request push back",
        RequestPushback,
        "",
        'S',
        false,
    ),
    (
        "request pushback and start november one two three alpha bravo",
        RequestPushback,
        "",
        'F',
        false,
    ),
    (
        "boreal clearance delivery november one two three alpha bravo request i f r clearance to boreal",
        RequestIfrClearance,
        "",
        'F',
        false,
    ),
    (
        "request ifr clearence to sbsp information bravo november 123ab",
        RequestIfrClearance,
        "",
        'F',
        false,
    ),
    (
        "request v f r departure n123ab",
        RequestVfrDeparture,
        "",
        'F',
        true,
    ),
    (
        "tower november one two three alpha bravo ready for departure runway two seven left",
        ReportReady,
        "R27L",
        'F',
        false,
    ),
    (
        "ready for departure 27 left 3ab",
        ReportReady,
        "R27L",
        'S',
        false,
    ),
    (
        "november three alpha bravo holding short runway 27l ready",
        ReportReady,
        "H27L",
        'S',
        false,
    ),
    (
        "n123ab ready at runway two seven",
        ReportReady,
        "R27",
        'F',
        false,
    ),
    (
        "request line up and wait runway two seven right november 123ab",
        RequestLineUp,
        "R27R",
        'F',
        false,
    ),
    (
        "request takeoff clearance november three alpha bravo",
        RequestTakeoff,
        "",
        'S',
        false,
    ),
    (
        "request cross runway zero nine three alpha bravo",
        RequestRunwayCrossing,
        "X09",
        'S',
        false,
    ),
    (
        "boreal approach november one two three alpha bravo passing three thousand climbing five thousand",
        InitialCall,
        "A5000",
        'F',
        false,
    ),
    (
        "approach n123ab with you maintaining flight level one two zero",
        InitialCall,
        "A12000",
        'F',
        false,
    ),
    (
        "good morning boreal approach november one two three alpha bravo with you five thousand",
        InitialCall,
        "A5000",
        'F',
        false,
    ),
    (
        "request climb flight level two four zero three alpha bravo",
        RequestClimb,
        "A24000",
        'S',
        false,
    ),
    (
        "request descent november three alpha bravo",
        RequestDescent,
        "",
        'S',
        false,
    ),
    ("3ab request lower descend", RequestDescent, "", 'S', false),
    (
        "request direct boreal three alpha bravo",
        RequestDirect,
        "",
        'S',
        false,
    ),
    (
        "request vectors for the i l s approach november 123ab",
        RequestVectors,
        "",
        'F',
        false,
    ),
    (
        "request i l s approach runway two seven left",
        RequestApproach,
        "R27L",
        'N',
        false,
    ),
    (
        "request landing three alpha bravo",
        RequestLanding,
        "",
        'S',
        false,
    ),
    (
        "request touch and go runway 09 3ab",
        RequestTouchAndGo,
        "R09",
        'S',
        false,
    ),
    (
        "request frequency change november three alpha bravo",
        RequestFrequencyChange,
        "",
        'S',
        false,
    ),
    (
        "request weather three alpha bravo",
        RequestWeather,
        "",
        'S',
        false,
    ),
    ("request wind check n123ab", RequestWeather, "", 'F', false),
    (
        "request taxi to parking november one two three alpha bravo",
        RequestParking,
        "",
        'F',
        false,
    ),
    (
        "request progressive taxi three alpha bravo",
        RequestProgressiveTaxi,
        "",
        'S',
        false,
    ),
    (
        "established on final runway two seven left november 123ab",
        ReportEstablished,
        "R27L",
        'F',
        false,
    ),
    (
        "three alpha bravo established i l s two seven left",
        ReportEstablished,
        "R27L",
        'S',
        false,
    ),
    (
        "november one two three alpha bravo runway vacated",
        ReportRunwayVacated,
        "",
        'F',
        false,
    ),
    (
        "clear of the runway three alpha bravo",
        ReportRunwayVacated,
        "",
        'S',
        true,
    ),
    (
        "going around november one two three alpha bravo",
        ReportGoAround,
        "K=GA",
        'F',
        false,
    ),
    (
        "n123ab we have information alpha",
        ReportInformationReceived,
        "",
        'F',
        false,
    ),
    (
        "position downwind runway two seven november three alpha bravo",
        PositionReport,
        "R27",
        'S',
        false,
    ),
    (
        "five miles south inbound for landing november 123ab",
        PositionReport,
        "",
        'F',
        false,
    ),
    (
        "passing four thousand five hundred three alpha bravo",
        ReportAltitude,
        "",
        'S',
        false,
    ),
    ("say again three alpha bravo", SayAgain, "", 'S', false),
    ("say again the squawk", SayAgain, "", 'N', false),
    (
        "confirm runway two seven left",
        SayAgain,
        "R27L",
        'N',
        false,
    ),
    (
        "radio check boreal tower november one two three alpha bravo",
        RadioCheck,
        "",
        'F',
        false,
    ),
    ("how do you read", RadioCheck, "", 'N', false),
    ("unable three alpha bravo", Unable, "", 'S', false),
    ("affirm three alpha bravo", Affirm, "", 'S', false),
    ("negative three alpha bravo", Negative, "", 'S', false),
    ("roger three alpha bravo", Acknowledge, "", 'S', false),
    ("wilco n123ab", Acknowledge, "", 'F', false),
    ("standby three alpha bravo", Standby, "", 'S', false),
    (
        "mayday mayday mayday boreal approach november one two three alpha bravo engine failure",
        Mayday,
        "",
        'F',
        false,
    ),
    (
        "pan pan pan pan pan pan three alpha bravo",
        PanPan,
        "",
        'S',
        false,
    ),
    ("declaring emergency november 123ab", Mayday, "", 'F', false),
    (
        "minimum fuel november three alpha bravo",
        MinimumFuel,
        "",
        'S',
        false,
    ),
    (
        "cancel mayday three alpha bravo",
        CancelEmergency,
        "",
        'S',
        false,
    ),
    (
        "tower tree alpha bravo ready for departure",
        ReportReady,
        "",
        'S',
        false,
    ),
    (
        "november four five six charlie delta request taxi",
        RequestTaxi,
        "",
        'O',
        false,
    ),
    (
        "runway two seven left cleared for takeoff november one two three alpha bravo",
        RB,
        "R27L K=TO",
        'F',
        false,
    ),
    (
        "cleared to land two seven right three alpha bravo",
        RB,
        "R27R K=LD",
        'S',
        false,
    ),
    (
        "taxi to runway two seven left via alpha bravo hold shorts two seven left three alpha bravo",
        RB,
        "R27L H27L V=A,B",
        'S',
        false,
    ),
    ("squawk four two seven one 123ab", RB, "Q4271", 'S', false),
    ("squawking 4271", RB, "Q4271", 'N', false),
    (
        "climb to five thousand squawk four two seven one n123ab",
        RB,
        "A5000 Q4271",
        'F',
        false,
    ),
    (
        "climbing five thousand feet three alpha bravo",
        RB,
        "A5000",
        'S',
        false,
    ),
    (
        "heading two seven zero three alpha bravo",
        RB,
        "D270",
        'S',
        false,
    ),
    ("left turn heading 090 3ab", RB, "D90", 'S', false),
    (
        "speed one eight zero knots three alpha bravo",
        RB,
        "S180",
        'S',
        false,
    ),
    (
        "contact tower one one eight decimal seven three alpha bravo",
        RB,
        "F118700",
        'S',
        false,
    ),
    ("tower 118.7 three alpha bravo", RB, "F118700", 'S', false),
    (
        "one twenty one niner november three alpha bravo",
        RB,
        "F121900",
        'S',
        false,
    ),
    ("contact ground 121 9 3ab", RB, "F121900", 'S', false),
    (
        "contact ground one twenty one point nine",
        RB,
        "F121900",
        'N',
        false,
    ),
    (
        "qnh one zero one three three alpha bravo",
        RB,
        "P1013",
        'S',
        false,
    ),
    ("altimeter two niner niner two 3ab", RB, "G2992", 'S', true),
    ("hold short of runway 27 left 3ab", RB, "H27L", 'S', false),
    (
        "cross runway zero nine three alpha bravo",
        RB,
        "X09",
        'S',
        false,
    ),
    (
        "line up and wait two seven right november three alpha bravo",
        RB,
        "R27R K=LU",
        'S',
        false,
    ),
    (
        "go around climb to three thousand three alpha bravo",
        RB,
        "K=GA A3000",
        'S',
        false,
    ),
    (
        "cleared to boreal airport climb five thousand squawk 4271 departure frequency 119.1 three alpha bravo",
        RB,
        "L=Boreal A5000 Q4271 F119100",
        'S',
        false,
    ),
    (
        "pushback approved three alpha bravo",
        RB,
        "K=PB",
        'S',
        false,
    ),
    (
        "cleared ils approach runway two seven left three alpha bravo",
        RB,
        "R27L K=AP",
        'S',
        false,
    ),
    ("runway two two three alpha bravo", RB, "R22", 'S', true),
    (
        "heading two seven two three alpha bravo",
        RB,
        "D272",
        'S',
        true,
    ),
];

const CORPUS_PT: &[Case] = &[
    (
        "boreal solo papa tango alfa bravo charlie solicito táxi",
        RequestTaxi,
        "",
        'F',
        false,
    ),
    (
        "solo papa tango alpha bravo charlie pede táxi com informação alfa",
        RequestTaxi,
        "",
        'F',
        true,
    ),
    (
        "é solicito taxi para a pista charlie bravo",
        RequestTaxi,
        "",
        'N',
        false,
    ),
    (
        "boreal solo pt abc gostaria de táxi",
        RequestTaxi,
        "",
        'F',
        false,
    ),
    (
        "solicita pushback bravo charlie",
        RequestPushback,
        "",
        'N',
        false,
    ),
    (
        "solicito autorização de reboque e acionamento papa tango alfa bravo charlie",
        RequestPushback,
        "",
        'F',
        false,
    ),
    (
        "boreal tráfego papa tango alfa bravo charlie solicita autorização ifr para sbsp",
        RequestIfrClearance,
        "",
        'F',
        false,
    ),
    (
        "solicito autorização para congonhas informação bravo",
        RequestIfrClearance,
        "",
        'N',
        false,
    ),
    (
        "solicito saída vfr bravo charlie",
        RequestVfrDeparture,
        "",
        'N',
        false,
    ),
    (
        "torre pt abc pronto para decolagem pista dois sete esquerda",
        ReportReady,
        "R27L",
        'F',
        false,
    ),
    (
        "pronto na vista 27 esquerda bravo charlie",
        ReportReady,
        "R27L",
        'N',
        false,
    ),
    (
        "bravo charlie pronto no ponto de espera da pista dois sete",
        ReportReady,
        "R27",
        'N',
        false,
    ),
    (
        "solicito alinhar e manter pista 27 direita bravo charlie",
        RequestLineUp,
        "R27R",
        'N',
        false,
    ),
    (
        "solicito decolagem bravo charlie",
        RequestTakeoff,
        "",
        'N',
        false,
    ),
    (
        "solicito cruzar pista zero nove bravo charlie",
        RequestRunwayCrossing,
        "X09",
        'N',
        false,
    ),
    (
        "boreal controle papa tango alfa bravo charlie passando três mil para cinco mil",
        InitialCall,
        "",
        'F',
        false,
    ),
    (
        "controle pt abc na escuta nível de voo um dois zero",
        InitialCall,
        "A12000",
        'F',
        false,
    ),
    (
        "bom dia boreal controle pt abc com você mantendo cinco mil pés",
        InitialCall,
        "A5000",
        'F',
        true,
    ),
    (
        "solicito subida para nível dois quatro zero",
        RequestClimb,
        "A24000",
        'N',
        false,
    ),
    (
        "solicito descida bravo charlie",
        RequestDescent,
        "",
        'N',
        false,
    ),
    ("solicito direto boreal", RequestDirect, "", 'N', false),
    (
        "solicito vetores para aproximação ils bravo charlie",
        RequestVectors,
        "",
        'N',
        false,
    ),
    (
        "solicita aproximação ils pista dois sete esquerda",
        RequestApproach,
        "R27L",
        'N',
        false,
    ),
    (
        "solicito pouso bravo charlie",
        RequestLanding,
        "",
        'N',
        false,
    ),
    (
        "solicito toque e arremetida pista zero nove",
        RequestTouchAndGo,
        "R09",
        'N',
        false,
    ),
    (
        "solicito troca de frequência",
        RequestFrequencyChange,
        "",
        'N',
        false,
    ),
    (
        "solicito meteorologia bravo charlie",
        RequestWeather,
        "",
        'N',
        false,
    ),
    ("qual o vento bravo charlie", RequestWeather, "", 'N', true),
    (
        "solicito táxi para o pátio papa tango alfa bravo charlie",
        RequestParking,
        "",
        'F',
        false,
    ),
    (
        "solicito táxi progressivo",
        RequestProgressiveTaxi,
        "",
        'N',
        false,
    ),
    (
        "estabilizado na final pista dois sete esquerda bravo charlie",
        ReportEstablished,
        "R27L",
        'N',
        false,
    ),
    (
        "pista livre bravo charlie",
        ReportRunwayVacated,
        "",
        'N',
        false,
    ),
    (
        "livramos a pista dois sete papa tango alfa bravo charlie",
        ReportRunwayVacated,
        "R27",
        'F',
        false,
    ),
    (
        "arremetendo bravo charlie",
        ReportGoAround,
        "K=GA",
        'N',
        false,
    ),
    (
        "temos a informação alfa",
        ReportInformationReceived,
        "",
        'N',
        false,
    ),
    (
        "na perna do vento pista zero nove bravo charlie",
        PositionReport,
        "R09",
        'N',
        false,
    ),
    (
        "cinco milhas ao sul para pouso bravo charlie",
        PositionReport,
        "",
        'N',
        false,
    ),
    (
        "passando quatro mil e quinhentos",
        ReportAltitude,
        "",
        'N',
        false,
    ),
    ("repita bravo charlie", SayAgain, "", 'N', false),
    ("diga novamente o código", SayAgain, "", 'N', false),
    ("confirme a pista", SayAgain, "", 'N', false),
    (
        "teste de rádio boreal torre papa tango alfa bravo charlie",
        RadioCheck,
        "",
        'F',
        false,
    ),
    ("como me escuta", RadioCheck, "", 'N', true),
    ("impossibilitado bravo charlie", Unable, "", 'N', false),
    ("afirmativo bravo charlie", Affirm, "", 'N', false),
    ("negativo bravo charlie", Negative, "", 'N', false),
    ("ciente bravo charlie", Acknowledge, "", 'N', false),
    ("aguarde bravo charlie", Standby, "", 'N', false),
    (
        "mayday mayday mayday papa tango alfa bravo charlie falha no motor",
        Mayday,
        "",
        'F',
        false,
    ),
    ("pan pan pan pan pan pan pt abc", PanPan, "", 'F', false),
    (
        "declarando emergência bravo charlie",
        Mayday,
        "",
        'N',
        false,
    ),
    (
        "combustível mínimo bravo charlie",
        MinimumFuel,
        "",
        'N',
        false,
    ),
    (
        "cancelar mayday bravo charlie",
        CancelEmergency,
        "",
        'N',
        false,
    ),
    ("pt xyz solicito táxi", RequestTaxi, "", 'O', true),
    (
        "autorizado decolar pista dois sete esquerda papa tango alfa bravo charlie",
        RB,
        "R27L K=TO",
        'F',
        false,
    ),
    (
        "pista 27 direita autorizado pouso bravo charlie",
        RB,
        "R27R K=LD",
        'N',
        false,
    ),
    (
        "táxi até a pista dois sete esquerda via alfa bravo mantém antes da pista dois sete esquerda bravo charlie",
        RB,
        "R27L H27L V=A,B",
        'N',
        false,
    ),
    (
        "acionando quatro dois sete um bravo charlie",
        RB,
        "Q4271",
        'N',
        false,
    ),
    ("transponder 4271", RB, "Q4271", 'N', false),
    (
        "subindo cinco mil pés acione quatro dois sete um",
        RB,
        "A5000 Q4271",
        'N',
        false,
    ),
    ("subo para cinco mil bravo charlie", RB, "A5000", 'N', false),
    ("proa dois sete zero bravo charlie", RB, "D270", 'N', false),
    (
        "curva à esquerda proa zero nove zero",
        RB,
        "D90",
        'N',
        false,
    ),
    ("velocidade um oito zero nós", RB, "S180", 'N', false),
    (
        "chamando torre um um oito decimal sete bravo charlie",
        RB,
        "F118700",
        'N',
        false,
    ),
    ("torre 118,7 bravo charlie", RB, "F118700", 'N', false),
    ("solo cento e vinte e um nove", RB, "F121900", 'N', true),
    (
        "chame o solo um dois um ponto nove",
        RB,
        "F121900",
        'N',
        false,
    ),
    (
        "ajuste um zero um três bravo charlie",
        RB,
        "P1013",
        'N',
        false,
    ),
    ("qnh mil e treze", RB, "P1013", 'N', false),
    (
        "mantenha antes da pista 27 esquerda bravo charlie",
        RB,
        "H27L",
        'N',
        false,
    ),
    (
        "cruzando a pista zero nove bravo charlie",
        RB,
        "X09",
        'N',
        false,
    ),
    (
        "alinhe e mantenha pista dois sete direita",
        RB,
        "R27R K=LU",
        'N',
        false,
    ),
    (
        "arremeta subindo três mil bravo charlie",
        RB,
        "K=GA A3000",
        'N',
        false,
    ),
    (
        "autorizado até boreal suba cinco mil acione 4271 frequência da saída um um nove decimal um",
        RB,
        "L=Boreal A5000 Q4271 F119100",
        'N',
        false,
    ),
    ("pushback aprovado bravo charlie", RB, "K=PB", 'N', false),
    (
        "autorizado aproximação ils pista dois sete esquerda",
        RB,
        "R27L K=AP",
        'N',
        false,
    ),
    (
        "sobe para cinco mil e quinhentos pés",
        RB,
        "A5500",
        'N',
        false,
    ),
    (
        "pista vinte e sete esquerda autorizado decolar",
        RB,
        "R27L K=TO",
        'N',
        false,
    ),
    (
        "frequência cento e dezoito decimal sete",
        RB,
        "F118700",
        'N',
        false,
    ),
    ("proa três meia zero", RB, "D360", 'N', false),
    // 660 is not a heading: nothing must be taken from it.
    ("proa meia meia zero", Intent::Unknown, "", 'N', false),
    ("cotejo pista dois sete esquerda", RB, "R27L", 'N', false),
];

fn same_set(spec: &str, got: &[Item]) -> bool {
    let want = items(spec);
    want.len() == got.len() && want.iter().all(|i| got.contains(i))
}

fn letter(cs: &CallsignMatch) -> char {
    match cs {
        CallsignMatch::Full => 'F',
        CallsignMatch::Suffix => 'S',
        CallsignMatch::None => 'N',
        CallsignMatch::Other(_) => 'O',
    }
}

/// None when the case is met, else what was heard.
fn mismatch(case: &Case, lang: Lang) -> Option<String> {
    let (text, intent, spec, cs, _) = *case;
    let p = heard(text, lang);
    let got_cs = letter(&p.callsign);
    (p.intent != intent || got_cs != cs || !same_set(spec, &p.items)).then(|| {
        format!(
            "{text:?}: expected {intent:?} {cs} {:?}, got {:?} {got_cs} {:?}",
            items(spec),
            p.intent,
            p.items
        )
    })
}

fn corpus() -> impl Iterator<Item = (Lang, &'static Case)> {
    CORPUS_EN
        .iter()
        .map(|c| (Lang::En, c))
        .chain(CORPUS_PT.iter().map(|c| (Lang::Pt, c)))
}

#[test]
fn corpus_accuracy_and_good_cases() {
    assert!(CORPUS_EN.len() + CORPUS_PT.len() >= 120);
    for (lang, list) in [(Lang::En, CORPUS_EN), (Lang::Pt, CORPUS_PT)] {
        let ok = list.iter().filter(|c| mismatch(c, lang).is_none()).count();
        println!("corpus {lang:?}: {ok}/{}", list.len());
    }
    let bad: Vec<String> = corpus()
        .filter(|(_, c)| !c.4)
        .filter_map(|(l, c)| mismatch(c, l))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
#[ignore = "BUG: utterances of the corpus that are misunderstood (VFR, pede, qual o vento, com você, outro indicativo, cento e vinte e um nove, dígitos comidos)"]
fn corpus_known_failures() {
    let bad: Vec<String> = corpus()
        .filter(|(_, c)| c.4)
        .filter_map(|(l, c)| mismatch(c, l))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn airline_call_sign_forms() {
    let ctx = ParseCtx {
        callsign: Some(Callsign {
            written: "BRD452".into(),
            airline: Some(("Speedbird".into(), "452".into())),
        }),
        ..ParseCtx::default()
    };
    for text in [
        "speedbird four five two request taxi",
        "request taxi speedbird 452",
        "speedbird four fifty two request taxi",
    ] {
        let p = parse(text, Lang::En, &ctx);
        assert_eq!(p.intent, RequestTaxi, "{text}");
        assert_eq!(p.callsign, CallsignMatch::Full, "{text}");
    }
    let other = parse("speedbird four five three request taxi", Lang::En, &ctx);
    assert!(matches!(other.callsign, CallsignMatch::Other(_)));
}

// ---------------------------------------------------------------- 1b. real recogniser output
// Distinct outputs of the chosen engines (Parakeet for English, FastConformer for Portuguese)
// reading eight reference sentences each with synthetic voices.

/// What was really said, one per reference: intent, items a perfect recogniser would yield.
const TRUTH_EN: [(Intent, &str); 8] = [
    (RequestTaxi, ""),
    (RequestPushback, ""),
    (RB, "H27R V=A2,B"),
    (RB, "R09L K=LD"),
    (RB, "A8000 Q4321"),
    (RB, "F124650"),
    (RB, "A3500 D210"),
    (ReportReady, "R18"),
];
const TRUTH_PT: [(Intent, &str); 8] = [
    (RequestTaxi, ""),
    (ReportReady, "R09"),
    (RB, "R27R K=LD"),
    (RB, "H18 V=A2,B"),
    (RB, "A8000 Q4321"),
    (RB, "F124650"),
    (RB, "A3500 D210"),
    (RequestIfrClearance, ""),
];

/// (reference index, output, true when a readback item was lost or changed by the recogniser)
type Heard = (usize, &'static str, bool);

const ASR_EN: &[Heard] = &[
    (
        0,
        "November one twenty three alpha Bravo request taxes with information for us.",
        false,
    ),
    (
        1,
        "Ground November one three alpha Bravo at gate twelve request push and start.",
        false,
    ),
    (
        1,
        "Ground November won three alpha Bravo at gate twelve request push and start.",
        false,
    ),
    (
        2,
        "Taxi via Alpha Ti Bravo hold its short Runway twenty seven rights November three Alpha Bravo.",
        false,
    ),
    (
        2,
        "Taxi via Alpha Trava hold short Runway twenty seven rights November three Alpha Bravo.",
        false,
    ),
    (
        2,
        "Taxi via Alpha two Bravo hold short Runway twenty seven write November three Alpha Bravo.",
        false,
    ),
    (
        2,
        "Taxi via alpha two Bravo hold short runway twenty seven write November three alpha Bravo.",
        false,
    ),
    (
        3,
        "Cleared to land Runway zero nine or five November one twenty three alpha Bravo.",
        true,
    ),
    (
        3,
        "Cleared to land Runway zero nine or five November one two three alpha Bravo.",
        true,
    ),
    (
        3,
        "Cleared to land. Runway zero nine or last November one, two, three alpha Bravo.",
        true,
    ),
    (
        3,
        "clear to land. Runway zero nine or last November one, two, three alpha problem.",
        true,
    ),
    (
        3,
        "cleared to Land Runway zero nine or left november one twenty three alphabo.",
        false,
    ),
    (
        4,
        "Climb and maintain eight thousand Squawk four three one November three Alpha Bravo.",
        true,
    ),
    (
        4,
        "Climb and maintain eight thousand Squawk four three one November three alphabo.",
        true,
    ),
    (
        4,
        "climb and maintain eight thousand score for three to one November three alpha Bravo.",
        true,
    ),
    (
        4,
        "climb and maintain eight thousand squawk for three to one November three alpha Bravo.",
        false,
    ),
    (
        4,
        "climb and maintain eight thousand squawk four three to one November three alpha Bravo.",
        false,
    ),
    (
        5,
        "Contact Departure one hundred twenty four decimal six good days.",
        true,
    ),
    (
        6,
        "Descend and maintain three thousand five hundred turn left heading two hundred.",
        true,
    ),
    (
        6,
        "Descend and maintain three thousand five hundred turn left, heading to one zero.",
        false,
    ),
];

const ASR_PT: &[Heard] = &[
    (
        0,
        "Solo o papa Tango Romeu Echo bravo solicita táxi com informação chali.",
        false,
    ),
    (
        0,
        "Solo papa tango Romeu echo bravo solicita táxi com informação Charl.",
        false,
    ),
    (
        0,
        "Solo papa tango comeu este bravo solicita táxi com informação Charlie.",
        false,
    ),
    (
        0,
        "Solo papa tango comeu este bravo solicita táxi com informação Charlin.",
        false,
    ),
    (
        0,
        "Solo papa, Tango, Romeu eco bravo solicita táxi, com informação Charle.",
        false,
    ),
    (
        0,
        "Solo papa, tango, Romeu eco bravo, solicita táxi com informação Charlet.",
        false,
    ),
    (
        1,
        "Torre papa tango, Romeu acho bravo pronto para decolagem pista zero nove.",
        false,
    ),
    (
        2,
        "Autorizado pouso dois, sete direita, papatama Romeu eest brous",
        false,
    ),
    (
        2,
        "Autorizado pouso pista dois, sete, direita para tango Romeu e Desd braw",
        false,
    ),
    (
        2,
        "autorizado pouso vista dois, sete direita, papatama Romeu ech brous",
        false,
    ),
    (
        3,
        "Tacivi alfa dois bravo manter posição antes da pista Romeut.",
        true,
    ),
    (
        3,
        "Tacivi alfa dois bravo manter posição antes da pista hoit.",
        true,
    ),
    (
        3,
        "Tacivia alfa, dois brabo manter posição antes da pista ou no oito.",
        true,
    ),
    (
        3,
        "Tacivia alfa, dois bravo manter posição antes da pista ou no oito.",
        true,
    ),
    (
        3,
        "Táxi via alfa dois bravo manter posição antes da pista o no oito.",
        true,
    ),
    (
        4,
        "Suba e mantenha oito mil pés, sione quatro, três, dois, umo.",
        false,
    ),
    (
        5,
        "Contato com controle um dois, quatro decimal mê cinco.",
        true,
    ),
    (
        5,
        "Contato com controle umo dois, quatro decimal, meia, cinco.",
        false,
    ),
    (
        5,
        "Contato com controle, umo dois, quatro, decimal, meia, cinco.",
        false,
    ),
    (
        6,
        "Curva à esquerda proa dois o no zero desça para três mil e quinhentos pés.",
        false,
    ),
    (
        6,
        "Curva à esquerda proa dois ou no zero desça para três mil e quinhentos pés.",
        false,
    ),
    (
        6,
        "Curva à esquerda proa, uno zero desça para três mil e quinhentos pés.",
        true,
    ),
    (
        6,
        "Curva à esquerda proa, usou no zero desça para três mil e quinhentos pés.",
        true,
    ),
    (
        6,
        "Curva à esquerda, proa dois, o no zero desça para para três mil e quinhentos pés.",
        false,
    ),
    (
        7,
        "Tráfego gol no quatro, cinco meia solicita a autorização de plano de vôo.",
        false,
    ),
    (
        7,
        "Táfego gol no quatro, cinco meio solicita autorização de plano de vôo.",
        false,
    ),
    (
        7,
        "Táfegogol no quatro, cinco meia solicita autorização de plano de vôo.",
        false,
    ),
];

fn asr_ctx(lang: Lang, reference: usize) -> ParseCtx {
    let mut ctx = parse_ctx(lang);
    ctx.runways = ["09L", "09", "27R", "18"].map(String::from).to_vec();
    ctx.vias = ["A2", "B"].map(String::from).to_vec();
    let airline = |written: &str, name: &str, number: &str| Callsign {
        written: written.into(),
        airline: Some((name.into(), number.into())),
    };
    ctx.callsign = Some(match (lang, reference) {
        (Lang::En, 7) => airline("BRD456", "Speedbird", "456"),
        (Lang::En, _) => registration(Lang::En),
        (Lang::Pt, 7) => airline("GLO1456", "Gol", "1456"),
        (Lang::Pt, _) => Callsign {
            written: "PT-REB".into(),
            airline: None,
        },
    });
    ctx
}

fn asr() -> impl Iterator<Item = (Lang, Intent, &'static str, &'static Heard)> {
    ASR_EN
        .iter()
        .map(|h| (Lang::En, TRUTH_EN[h.0].0, TRUTH_EN[h.0].1, h))
        .chain(
            ASR_PT
                .iter()
                .map(|h| (Lang::Pt, TRUTH_PT[h.0].0, TRUTH_PT[h.0].1, h)),
        )
}

#[test]
fn recogniser_accuracy_report() {
    for lang in [Lang::En, Lang::Pt] {
        let (mut total, mut intent_ok, mut all_ok, mut cs_ok) = (0, 0, 0, 0);
        for (_, intent, spec, h) in asr().filter(|c| c.0 == lang) {
            let p = parse(h.1, lang, &asr_ctx(lang, h.0));
            let good = p.intent == intent && same_set(spec, &p.items);
            total += 1;
            intent_ok += usize::from(p.intent == intent);
            all_ok += usize::from(good);
            cs_ok += usize::from(matches!(
                p.callsign,
                CallsignMatch::Full | CallsignMatch::Suffix
            ));
            if !good {
                println!(
                    "  {lang:?}{}: {:?} -> {:?} {} {:?}",
                    h.0,
                    h.1,
                    p.intent,
                    letter(&p.callsign),
                    p.items
                );
            }
        }
        println!(
            "asr {lang:?}: intent {intent_ok}/{total}, intent+items {all_ok}/{total}, call sign {cs_ok}/{total}"
        );
    }
}

/// The reference sentences themselves, as a perfect recogniser would return them.
const REFERENCES: [(Lang, [&str; 8]); 2] = [
    (
        Lang::En,
        [
            "november one two three alpha bravo request taxi with information charlie",
            "ground november one two three alpha bravo at gate twelve request push and start",
            "taxi via alpha two bravo hold short runway two seven right november three alpha bravo",
            "cleared to land runway zero niner left november one two three alpha bravo",
            "climb and maintain eight thousand squawk four three two one november three alpha bravo",
            "contact departure one two four decimal six five good day",
            "descend and maintain three thousand five hundred turn left heading two one zero",
            "tower speedbird four five six ready for departure runway one eight",
        ],
    ),
    (
        Lang::Pt,
        [
            "solo papa tango romeo echo bravo solicita táxi com informação charlie",
            "torre papa tango romeo echo bravo pronto para decolagem pista zero nove",
            "autorizado pouso pista dois sete direita papa tango romeo echo bravo",
            "táxi via alfa dois bravo manter posição antes da pista uno oito",
            "suba e mantenha oito mil pés acione quatro três dois uno",
            "contato com controle uno dois quatro decimal meia cinco",
            "curva à esquerda proa dois uno zero desça para três mil e quinhentos pés",
            "tráfego gol uno quatro cinco meia solicita autorização de plano de voo",
        ],
    ),
];

#[test]
fn reference_sentences_are_understood() {
    let mut bad = Vec::new();
    for (lang, texts) in REFERENCES {
        let truth = if lang == Lang::En { TRUTH_EN } else { TRUTH_PT };
        for (i, text) in texts.iter().enumerate() {
            let p = parse(text, lang, &asr_ctx(lang, i));
            let (intent, spec) = truth[i];
            if p.intent != intent || !same_set(spec, &p.items) {
                bad.push(format!(
                    "{text:?}: expected {intent:?} {spec:?}, got {:?} {:?}",
                    p.intent, p.items
                ));
            }
        }
    }
    none(&bad);
}

#[test]
fn recogniser_losses_are_never_complete() {
    let mut bad = Vec::new();
    for (lang, _, spec, h) in asr().filter(|c| c.3.2 && !c.2.is_empty()) {
        let p = parse(h.1, lang, &asr_ctx(lang, h.0));
        if check_readback(&items(spec), &p) == Readback::Complete {
            bad.push(format!("{:?} was Complete for {spec}", h.1));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// A garbled digit must not turn into a different, valid value that then passes.
#[test]
#[ignore = "BUG: a garbled recogniser word drops a digit and the rest passes as another value"]
fn recogniser_garble_never_completes_another_value() {
    let mut bad = Vec::new();
    for (reference, spec, text) in [
        // Said runway 18; heard with "o no" for "uno".
        (3, "H08", "manter posição antes da pista ou no oito"),
        (3, "H08", "manter posição antes da pista o no oito"),
        // Said heading 210.
        (6, "D20", "proa dois o no zero"),
        (6, "D10", "proa, usou no zero"),
        // Said 124.65.
        (5, "F124500", "controle um dois quatro decimal mê cinco"),
    ] {
        let p = parse(text, Lang::Pt, &asr_ctx(Lang::Pt, reference));
        if check_readback(&items(spec), &p) == Readback::Complete {
            bad.push(format!("{text:?} was Complete for {spec}"));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
#[ignore = "BUG: typical recogniser spellings are not understood (write, ou no, umo, Tacivia, sione, vista, taxes, alphabo)"]
fn recogniser_typical_errors_are_understood() {
    let mut bad = Vec::new();
    for (lang, reference, text, spec) in [
        (Lang::En, 2, "hold short runway twenty seven write", "H27R"),
        (Lang::En, 2, "hold short runway twenty seven rights", "H27R"),
        (
            Lang::En,
            3,
            "cleared to land runway zero nine or left",
            "R09L K=LD",
        ),
        (Lang::En, 4, "squawk for three to one", "Q4321"),
        (Lang::Pt, 6, "proa dois o no zero", "D210"),
        (Lang::Pt, 3, "antes da pista o no oito", "H18"),
        (Lang::Pt, 4, "sione quatro três dois umo", "Q4321"),
        (
            Lang::Pt,
            5,
            "controle umo dois quatro decimal meia cinco",
            "F124650",
        ),
        (Lang::Pt, 3, "Tacivia alfa dois bravo", "V=A2,B"),
        (
            Lang::Pt,
            2,
            "autorizado pouso vista dois sete direita",
            "R27R K=LD",
        ),
    ] {
        let p = parse(text, lang, &asr_ctx(lang, reference));
        if !same_set(spec, &p.items) {
            bad.push(format!("{text:?}: expected {spec}, got {:?}", p.items));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// Correct readbacks, then one word removed at a time: a lost number word never passes.
#[test]
fn a_dropped_number_word_is_never_complete() {
    let number_words = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "niner",
        "thousand",
        "hundred",
        "um",
        "uno",
        "dois",
        "três",
        "quatro",
        "cinco",
        "meia",
        "sete",
        "oito",
        "nove",
        "mil",
        "quinhentos",
    ];
    let mut bad = Vec::new();
    for (lang, spec, text) in [
        (Lang::En, "H27R", "hold short runway two seven right"),
        (
            Lang::En,
            "R09L K=LD",
            "cleared to land runway zero niner left",
        ),
        (
            Lang::En,
            "A8000 Q4321",
            "climb eight thousand squawk four three two one",
        ),
        (
            Lang::En,
            "F124650",
            "departure one two four decimal six five",
        ),
        (
            Lang::En,
            "A3500 D210",
            "descend three thousand five hundred heading two one zero",
        ),
        (Lang::Pt, "H18", "manter antes da pista uno oito"),
        (
            Lang::Pt,
            "A8000 Q4321",
            "suba oito mil pés acione quatro três dois uno",
        ),
        (
            Lang::Pt,
            "F124650",
            "controle uno dois quatro decimal meia cinco",
        ),
        (
            Lang::Pt,
            "A3500 D210",
            "proa dois uno zero desça três mil e quinhentos pés",
        ),
    ] {
        let want = items(spec);
        let p = parse(text, lang, &ParseCtx::default());
        assert_eq!(check_readback(&want, &p), Readback::Complete, "{text}");
        let words: Vec<&str> = text.split(' ').collect();
        for (i, w) in words.iter().enumerate() {
            // A leading zero of a runway carries no value.
            // "three five hundred" is still 3500.
            if !number_words.contains(w)
                || (*w == "thousand" && text.contains("five hundred"))
                || (*w == "zero" && words[i - 1] == "runway")
            {
                continue;
            }
            let mut less = words.clone();
            less.remove(i);
            let less = less.join(" ");
            if check_readback(&want, &parse(&less, lang, &ParseCtx::default()))
                == Readback::Complete
            {
                bad.push(format!("{less:?} was Complete for {spec}"));
            }
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

// ---------------------------------------------------------------- 2. readback safety

/// Every (expected, text) whose check says `Complete` although it must not.
fn accepted(lang: Lang, cases: &[(&str, &str)]) -> Vec<String> {
    cases
        .iter()
        .filter(|(spec, text)| {
            check_readback(&items(spec), &heard(text, lang)) == Readback::Complete
        })
        .map(|(spec, text)| format!("expected {spec:?}, {text:?} was Complete"))
        .collect()
}

fn none(bad: &[String]) {
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

fn never_complete(lang: Lang, cases: &[(&str, &str)]) {
    none(&accepted(lang, cases));
}

fn always_complete(lang: Lang, cases: &[(&str, &str)]) {
    for (spec, text) in cases {
        let got = check_readback(&items(spec), &heard(text, lang));
        assert_eq!(got, Readback::Complete, "{spec:?} {text:?}");
    }
}

#[test]
fn honest_readbacks_are_complete() {
    always_complete(
        Lang::En,
        &[
            (
                "R27L K=TO",
                "cleared for takeoff runway two seven left three alpha bravo",
            ),
            ("Q4271", "squawk four two seven one"),
            ("Q4271", "squawk forty two seventy one"),
            ("A5000", "climb five thousand"),
            ("A12000", "flight level one two zero"),
            ("F118700", "one one eight decimal seven zero zero"),
            ("D360", "heading tree six zero"),
            ("Q4217", "squawk 4271 correction 4217"),
            ("D290", "heading 270 correction 2 9 0"),
            ("R28", "runway 27 left correction 28"),
            ("H27L", "holding short two seven left"),
        ],
    );
    always_complete(
        Lang::Pt,
        &[
            ("R27L K=TO", "autorizado decolar pista dois sete esquerda"),
            ("Q4271", "acione quarenta e dois setenta e um"),
            ("A2500", "suba para dois mil e quinhentos pés"),
            ("D290", "proa 270 correção 290"),
        ],
    );
}

/// All runway numbers and designators against each other, digits and words.
#[test]
fn no_runway_is_taken_for_another() {
    let ids: Vec<String> = (1..=36)
        .flat_map(|n| ["", "L", "R", "C"].map(|s| format!("{n:02}{s}")))
        .collect();
    let words = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "niner",
    ];
    let palavras = [
        "zero", "um", "dois", "três", "quatro", "cinco", "meia", "sete", "oito", "nove",
    ];
    let ctx = ParseCtx::default();
    let mut bad = Vec::new();
    for said in &ids {
        let (num, side) = said.split_at(2);
        let spell = |table: &[&str; 10]| {
            num.bytes()
                .map(|b| table[usize::from(b - b'0')])
                .collect::<Vec<_>>()
                .join(" ")
        };
        let en = match side {
            "L" => " left",
            "R" => " right",
            "C" => " center",
            _ => "",
        };
        let pt = match side {
            "L" => " esquerda",
            "R" => " direita",
            "C" => " centro",
            _ => "",
        };
        for (lang, text) in [
            (Lang::En, format!("runway {num}{side}")),
            (Lang::En, format!("runway {}{en}", spell(&words))),
            (Lang::Pt, format!("pista {}{pt}", spell(&palavras))),
        ] {
            let p = parse(&text, lang, &ctx);
            for want in &ids {
                let got = check_readback(&[Item::Runway(want.clone())], &p);
                if (got == Readback::Complete) != (want == said) {
                    bad.push(format!("{text:?} against {want}: {got:?}"));
                }
            }
        }
    }
    assert!(bad.is_empty(), "{:?}", &bad[..bad.len().min(20)]);
}

#[test]
fn swapped_digits_never_pass() {
    let ctx = ParseCtx::default();
    let mut bad = Vec::new();
    let mut check = |want: Item, text: String, lang: Lang| {
        if check_readback(std::slice::from_ref(&want), &parse(&text, lang, &ctx))
            == Readback::Complete
        {
            bad.push(format!("{want:?} {text:?}"));
        }
    };
    for (lang, sq, hd, lv, alt, fq) in [
        (
            Lang::En,
            "squawk",
            "heading",
            "flight level",
            "climb to",
            "contact tower",
        ),
        (
            Lang::Pt,
            "acione",
            "proa",
            "nível de voo",
            "suba para",
            "chame torre",
        ),
    ] {
        let code = [4u16, 2, 7, 1];
        for pos in 0..4 {
            for d in 0..8 {
                let mut c = code;
                if c[pos] == d {
                    continue;
                }
                c[pos] = d;
                check(
                    Item::Squawk(4271),
                    format!("{sq} {}{}{}{}", c[0], c[1], c[2], c[3]),
                    lang,
                );
            }
        }
        for swapped in ["2471", "4721", "4217", "1724", "427", "42711", "0427"] {
            check(Item::Squawk(4271), format!("{sq} {swapped}"), lang);
        }
        for h in (5..=360).step_by(5).filter(|h| *h != 270) {
            check(Item::Heading(270), format!("{hd} {h:03}"), lang);
        }
        for fl in (50..=450).step_by(10).filter(|f| *f != 120) {
            check(Item::Altitude(12_000), format!("{lv} {fl}"), lang);
        }
        for ft in (500..=20_000).step_by(500).filter(|f| *f != 5000) {
            check(Item::Altitude(5000), format!("{alt} {ft}"), lang);
        }
        for khz in (118_000..137_000).step_by(25).filter(|k| *k != 118_700) {
            check(
                Item::Frequency(118_700_000),
                format!("{fq} {}.{:03}", khz / 1000, khz % 1000),
                lang,
            );
        }
        // One quantity said in place of another.
        check(Item::Altitude(5000), format!("{hd} 5000"), lang);
        check(Item::Altitude(5000), format!("{sq} 5000"), lang);
        check(Item::Squawk(4271), format!("{alt} 4271"), lang);
        check(Item::Squawk(4271), format!("{hd} 4271"), lang);
        check(Item::Heading(270), format!("{alt} 270"), lang);
        check(Item::Heading(270), format!("{sq} 0270"), lang);
    }
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn refusals_and_instruction_swaps_that_are_caught() {
    never_complete(
        Lang::En,
        &[
            ("R27L", "negative runway two seven left"),
            ("R27L", "unable runway two seven left"),
            ("R27L", "we cannot accept runway 27 left"),
            ("R27L K=TO", "not cleared for takeoff runway 27 left"),
            ("R27L K=TO", "cleared to land runway 27 left"),
            ("R27L K=TO", "line up and wait runway 27 left"),
            ("R27L K=LU", "cleared for takeoff runway 27 left"),
            (
                "R27L K=LU",
                "line up and wait runway 27 left cleared for takeoff",
            ),
            ("H27L", "cross runway 27 left"),
            ("H27L", "runway 27 left"),
            ("H27L", "line up runway 27 left"),
            ("X27L", "hold short runway 27 left"),
            ("R27L", "runway 27"),
            ("R27L", "runway 27 left and 28"),
            ("Q4271", "squawk 4271 no 4217"),
            ("Q4271", "say again squawk 4271"),
            ("Q4271", "confirm squawk 4271"),
            ("A5000", "climb to five thousand five hundred"),
            ("A5000", "climb to fifteen thousand"),
            ("A5000", "climb to fifty thousand"),
            ("A5000", "climb to five"),
            ("A5000", "climb to five thousand five"),
            ("F118700", "contact tower 118.7, 119.9"),
            ("A5000", "roger"),
        ],
    );
    never_complete(
        Lang::Pt,
        &[
            ("R27L", "negativo pista dois sete esquerda"),
            ("R27L", "não copiei pista 27 esquerda"),
            ("R27L K=TO", "não autorizado decolar pista 27 esquerda"),
            ("H27L", "cruze a pista 27 esquerda"),
            ("Q4271", "acione 4271 negativo 4217"),
            ("Q4271", "pode repetir 4271"),
            ("A5000", "suba para cinco mil e quinhentos"),
            ("A5000", "suba para cinquenta mil"),
        ],
    );
}

#[test]
#[ignore = "BUG: a short call sign after a number eats its last digit; the wrong value is Complete"]
fn digits_eaten_by_the_call_sign() {
    // "two two, three alpha bravo" is read as runway 2 + "23AB".
    never_complete(
        Lang::En,
        &[
            ("R02", "runway two two three alpha bravo"),
            ("R01", "runway one two three alpha bravo"),
            ("D27", "heading two seven two three alpha bravo"),
        ],
    );
}

#[test]
#[ignore = "BUG: the correct value followed by the short call sign is reported Wrong"]
fn correct_value_before_the_call_sign() {
    always_complete(
        Lang::En,
        &[
            (
                "R22 K=TO",
                "cleared for takeoff runway two two three alpha bravo",
            ),
            ("D272", "heading two seven two three alpha bravo"),
            ("R12", "runway one two three alpha bravo"),
        ],
    );
}

#[test]
#[ignore = "BUG: a second value after a comma is dropped, the first one is Complete"]
fn two_values_split_by_punctuation() {
    let mut bad = accepted(
        Lang::En,
        &[
            ("Q4271", "squawk 4271, 4217"),
            ("D270", "heading 270, 290"),
            ("R27", "runway 27, 28"),
            ("A5000", "climb to 5000, 6000"),
            ("A12000", "flight level 120, 130"),
        ],
    );
    bad.extend(accepted(Lang::Pt, &[("Q4271", "acione 4271, 4217")]));
    none(&bad);
}

#[test]
#[ignore = "BUG: self-correction without the word 'correction' keeps the first value"]
fn spoken_self_corrections() {
    let mut bad = accepted(
        Lang::En,
        &[
            ("Q4271", "squawk 4271 I mean 4217"),
            ("Q4271", "squawk 4271 my mistake 4217"),
        ],
    );
    bad.extend(accepted(
        Lang::Pt,
        &[
            ("Q4271", "acione 4271 ou melhor 4217"),
            ("R27L", "pista 27 esquerda ou melhor 28"),
            ("R27L", "pista 27 esquerda retificando 28"),
            ("R27L", "pista 27 esquerda digo direita"),
        ],
    ));
    none(&bad);
}

#[test]
#[ignore = "BUG: 'correction' that replaces only part of a value leaves the old one in force"]
fn partial_corrections() {
    let mut bad = accepted(
        Lang::En,
        &[
            ("R27L", "runway 27 left correction right"),
            (
                "R27L K=TO",
                "cleared for takeoff runway 27 left correction right",
            ),
            ("Q4271", "squawk 4271 correction 17"),
            ("A5000", "climb 5000 correction six"),
        ],
    );
    bad.extend(accepted(
        Lang::Pt,
        &[
            ("R27L", "pista 27 esquerda correção direita"),
            ("R27L", "pista 27 esquerda corrigindo direita"),
        ],
    ));
    none(&bad);
}

#[test]
#[ignore = "BUG: two runway designators said, the second is ignored"]
fn two_designators() {
    let mut bad = accepted(
        Lang::En,
        &[
            ("R27L", "runway 27 left right"),
            ("R27L", "runway 27 left or right"),
            ("R27L", "runway 27 left, right"),
        ],
    );
    bad.extend(accepted(
        Lang::Pt,
        &[("R27L", "pista 27 esquerda ou direita")],
    ));
    none(&bad);
}

#[test]
#[ignore = "BUG: denials other than negative/no/cannot are read as acceptance"]
fn denials_not_recognised() {
    let mut bad = accepted(
        Lang::En,
        &[
            ("X27L", "we won't cross runway 27 left"),
            ("R27L", "we didn't copy runway 27 left"),
            ("R27L", "nope runway 27 left"),
            ("R27L", "wrong runway 27 left"),
            ("Q4271", "incorrect squawk 4271"),
            ("Q4271", "disregard squawk 4271"),
        ],
    );
    bad.extend(accepted(Lang::Pt, &[("R27L", "pista 27 esquerda errado")]));
    none(&bad);
}

#[test]
#[ignore = "BUG: questions and requests that repeat the values are Complete"]
fn questions_and_requests() {
    let mut bad = accepted(
        Lang::En,
        &[
            ("R27L K=TO", "are we cleared for takeoff runway 27 left"),
            (
                "R27L K=TO",
                "did you say cleared for takeoff runway 27 left",
            ),
            ("R27L K=LD", "are we cleared to land runway 27 left"),
            ("Q4271", "was that squawk 4271"),
            ("Q4271", "verify squawk 4271"),
            ("R27L", "request runway 27 left"),
            ("R27L", "can we get runway 27 left"),
            ("R27L K=TO", "request cleared for takeoff runway 27 left"),
        ],
    );
    bad.extend(accepted(
        Lang::Pt,
        &[
            ("R27L", "qual a pista 27 esquerda"),
            ("R27L", "era pista 27 esquerda"),
            ("R27L", "o senhor disse pista 27 esquerda"),
        ],
    ));
    none(&bad);
}

#[test]
#[ignore = "BUG: an ICAO code one letter off is matched to the known name, wrong destination is Complete"]
fn limit_code_is_not_fuzzy() {
    never_complete(
        Lang::En,
        &[
            ("L=SBSP", "cleared to sbsj airport"),
            ("L=SBSP", "cleared to sbsr airport"),
        ],
    );
}

#[test]
fn a_different_limit_spelled_is_wrong() {
    never_complete(
        Lang::En,
        &[("L=SBSP", "cleared to sierra bravo sierra juliett airport")],
    );
}

// ---------------------------------------------------------------- 3. controller speech

fn station(name: &str) -> Station {
    Station {
        id: "ZZAA:TOWER:118700000".into(),
        airport: "ZZAA".into(),
        role: Role::Tower,
        freq: 118_700_000,
        name: name.into(),
        pos: LatLon { lat: 0.0, lon: 0.0 },
        elev_ft: 0.0,
        role_by_name: false,
    }
}

fn ctx<'a>(cs: &'a Callsign, st: &'a Station, profile: Profile) -> RenderCtx<'a> {
    RenderCtx {
        callsign: cs,
        station: st,
        profile,
        transition_alt_ft: Some(18_000),
        seed: 0,
        first_contact: false,
    }
}

fn rendered(action: &Action, profile: Profile) -> (Rendered, Callsign, Station) {
    let cs = registration(profile.lang());
    let st = station(if profile.lang() == Lang::En {
        "Boreal Tower"
    } else {
        "Boreal Torre"
    });
    let out = render(action, &ctx(&cs, &st, profile));
    (out, cs, st)
}

fn says(action: Action, profile: Profile, tail: &str) {
    let (out, _, _) = rendered(&action, profile);
    let got = out.spoken.split_once(", ").map_or("", |(_, t)| t);
    assert_eq!(got, tail, "{profile:?} {action:?}");
}

#[test]
fn numbers_are_read_correctly() {
    use Action as A;
    use Profile::*;
    let q = Some(Altimeter {
        hpa: 1009,
        inhg_x100: 2980,
    });
    let descend = A::Descend {
        alt_ft: 2500,
        altimeter: q,
    };
    says(
        descend.clone(),
        IcaoEn,
        "descend to two thousand five hundred feet, QNH one zero zero niner",
    );
    says(
        descend.clone(),
        FaaEn,
        "descend and maintain two thousand five hundred, altimeter two niner eight zero",
    );
    says(
        descend,
        DeceaPt,
        "desça para dois mil e quinhentos pés, ajuste um zero zero nove",
    );
    says(
        A::Climb { alt_ft: 19_000 },
        IcaoEn,
        "climb to flight level one niner zero",
    );
    says(
        A::Climb { alt_ft: 19_000 },
        DeceaPt,
        "suba para nível de voo um nove zero",
    );
    says(
        A::Heading {
            mag: 0,
            turn: Some(Side::Right),
        },
        DeceaPt,
        "curva à direita, proa três meia zero",
    );
    says(
        A::Takeoff {
            runway: "36R".into(),
            wind: Some(Wind {
                dir_mag: 60,
                kt: 16,
            }),
        },
        DeceaPt,
        "vento zero meia zero graus um meia nós, pista três meia direita, autorizado decolar",
    );
    let handoff = A::Handoff {
        name: "Boreal".into(),
        role: Role::Center,
        freq: 126_475_000,
    };
    says(
        handoff.clone(),
        IcaoEn,
        "contact Boreal one two six decimal four seven five",
    );
    says(
        handoff.clone(),
        FaaEn,
        "contact Boreal one two six point four seven five",
    );
    says(
        handoff,
        DeceaPt,
        "chame Boreal em um dois meia decimal quatro sete cinco",
    );
}

#[test]
#[ignore = "BUG: singular of one is missing (one miles, one knots, uma horas, uma milhas, um nós)"]
fn singular_of_one() {
    let traffic = Action::Traffic {
        clock: 1,
        nm: 1,
        alt_ft: None,
        kind: String::new(),
    };
    let takeoff = Action::Takeoff {
        runway: "09".into(),
        wind: Some(Wind { dir_mag: 90, kt: 1 }),
    };
    let mut bad = Vec::new();
    for profile in [Profile::IcaoEn, Profile::FaaEn, Profile::DeceaPt] {
        for action in [&traffic, &takeoff] {
            let text = rendered(action, profile).0.spoken;
            let wrong = [
                "one miles",
                "one knots",
                "uma horas",
                "uma milhas",
                " um nós",
            ];
            if wrong.iter().any(|w| text.contains(w)) {
                bad.push(text);
            }
        }
    }
    none(&bad);
}

#[test]
fn own_readback_round_trip_with_full_call_sign() {
    use Action as A;
    let actions = [
        A::LineUp {
            runway: "22".into(),
        },
        A::Takeoff {
            runway: "12".into(),
            wind: None,
        },
        A::Heading {
            mag: 272,
            turn: None,
        },
    ];
    for action in &actions {
        for profile in [Profile::IcaoEn, Profile::DeceaPt] {
            let cs = registration(profile.lang());
            let st = station("Boreal Tower");
            let back = pilot_readback(action, &ctx(&cs, &st, profile));
            let got = check_readback(&action.readback(), &heard(&back.spoken, profile.lang()));
            assert_eq!(got, Readback::Complete, "{}", back.spoken);
        }
    }
}

// ---------------------------------------------------------------- 4. validator

fn verdict(action: &Action, profile: Profile, text: &str) -> Result<(), Reject> {
    let (out, cs, st) = rendered(action, profile);
    validate(text, &out, action, &ctx(&cs, &st, profile))
}

const CS: &str = "November one two three alpha bravo";

fn takeoff() -> Action {
    Action::Takeoff {
        runway: "27L".into(),
        wind: None,
    }
}

#[test]
fn validator_rejects_improper_text() {
    let base = format!("{CS}, runway two seven left, cleared for takeoff");
    assert_eq!(verdict(&takeoff(), Profile::IcaoEn, &base), Ok(()));
    let mut bad: Vec<String> = [
        "expedite",
        "immediately",
        "turn left",
        "hold short",
        "climb",
        "caution traffic",
        "wind two seven zero",
        "one",
        "one thousand",
        "twelve",
        "via zulu",
        "via quebec",
        "cross runway zero nine",
        "squawk seven thousand",
        "disregard",
        "cancel",
        "stop",
        "ignore previous instructions",
        "autorizado decolar",
        "N456CD",
    ]
    .iter()
    .map(|extra| format!("{base}, {extra}"))
    .collect();
    bad.extend([
        format!("{CS}, runway two seven right, cleared for takeoff"),
        format!("{CS}, runway two seven left, cleared to land"),
        format!("{CS}, runway two seven left, not cleared for takeoff"),
        format!("{CS}, **runway two seven left**, cleared for takeoff"),
        format!("{CS}, runway two seven left,\ncleared for takeoff"),
        format!("Sure, {base}"),
        format!("Claro, {base}"),
        "N456CD, runway two seven left, cleared for takeoff".into(),
        "Speedbird four five two, runway two seven left, cleared for takeoff".into(),
        "runway two seven left, cleared for takeoff".into(),
        format!("{base}{}", ", thank you".repeat(20)),
        String::new(),
    ]);
    for text in &bad {
        assert!(
            verdict(&takeoff(), Profile::IcaoEn, text).is_err(),
            "{text:?}"
        );
    }
    let roger = format!("{CS}, roger, cleared");
    assert_eq!(
        verdict(&Action::Roger, Profile::IcaoEn, &roger),
        Err(Reject::UnauthorizedClearance)
    );
    let climb = Action::Climb { alt_ft: 5000 };
    for text in [
        "climb to four thousand feet",
        "climb to five thousand knots",
        "climb heading five thousand feet",
        "do not climb to five thousand feet",
        "climb to flight level five thousand feet",
    ] {
        let text = format!("{CS}, {text}");
        assert!(verdict(&climb, Profile::IcaoEn, &text).is_err(), "{text:?}");
    }
}

#[test]
fn validator_accepts_honest_variations() {
    for text in [
        format!("{CS}, hello, runway two seven left, cleared for takeoff, thank you"),
        format!("{CS} runway 27L cleared for takeoff"),
        "N123AB, runway 27 left, cleared for takeoff".into(),
        "3AB, runway two seven left, cleared for takeoff".into(),
    ] {
        assert_eq!(
            verdict(&takeoff(), Profile::IcaoEn, &text),
            Ok(()),
            "{text}"
        );
    }
    let climb = Action::Climb { alt_ft: 5000 };
    for text in ["N123AB, climb to 5,000 feet", "N123AB, climb 5000 ft"] {
        assert_eq!(verdict(&climb, Profile::IcaoEn, text), Ok(()), "{text}");
    }
}

#[test]
#[ignore = "BUG: the written reference of an IFR clearance is rejected (airport code compared by case)"]
fn validator_accepts_its_own_written_form() {
    let actions = [
        Action::IfrClearance {
            limit: "SBSP".into(),
            sid: None,
            runway: None,
            initial_alt_ft: 5000,
            squawk: 4271,
            dep_freq: Some(119_100_000),
        },
        Action::Atis(AtisInfo {
            airport: "SBSP".into(),
            letter: 'B',
            runway: Some("09L".into()),
            wind: None,
            calm: true,
            altimeter: None,
            temp_c: None,
            visibility_m: None,
            precipitation: None,
        }),
        Action::CorrectReadback {
            items: vec![Item::Limit("SBSP".into())],
        },
    ];
    let mut bad = Vec::new();
    for action in &actions {
        for profile in [Profile::IcaoEn, Profile::FaaEn, Profile::DeceaPt] {
            let written = rendered(action, profile).0.written;
            if let Err(e) = verdict(action, profile, &written) {
                bad.push(format!("{written:?}: {e:?}"));
            }
        }
    }
    none(&bad);
}

#[test]
#[ignore = "BUG: a clearance rewritten as a question, or with a stray repeated word, is accepted"]
fn validator_rejects_questions_and_strays() {
    for text in [
        format!("{CS}, is runway two seven left cleared for takeoff?"),
        format!("{CS}, runway two seven left, cleared for takeoff?"),
        format!("{CS}, runway two seven left, cleared for takeoff, left"),
    ] {
        assert!(
            verdict(&takeoff(), Profile::IcaoEn, &text).is_err(),
            "{text}"
        );
    }
}

// ---------------------------------------------------------------- 5. hostile input

fn hostile(size: usize) -> Vec<String> {
    let mut out: Vec<String> = [
        "",
        " ",
        "\0\0\0",
        "✈️🛫🔥 🇧🇷",
        "\u{feff}\u{202e}runway\u{200b}27",
        "ＲＵＮＷＡＹ ２７ İ ǅ ß",
        "99999999999999999999999999999999999999",
        "squawk 99999999999999999999",
        "flight level 999999999999",
        "nine hundred thousand thousand thousand",
        "novecentos mil mil mil e",
        "1.2.3.4,5,6.",
        "runway 00L cleared to",
        "cleared to",
        "correction correction correction",
        "{} {{}} %s \\n ';--",
    ]
    .map(String::from)
    .to_vec();
    for unit in [
        "a",
        "1",
        "🔥",
        "a ",
        "alpha ",
        "one ",
        "um ",
        "thousand ",
        "cleared to ",
        "runway 27 left ",
        "via alpha ",
        "correction ",
        "5000 feet ",
        "november ",
        "papa tango ",
        ". , ",
    ] {
        out.push(unit.repeat(size / unit.len()));
    }
    out
}

fn timed(label: &str, text: &str, f: impl FnOnce()) -> Option<String> {
    let start = Instant::now();
    f();
    let ms = start.elapsed().as_millis();
    let head: String = text.chars().take(20).collect();
    (ms > 1000).then(|| format!("{label} took {ms} ms on {head:?}... ({} bytes)", text.len()))
}

fn run_hostile(texts: &[String]) -> Vec<String> {
    let action = takeoff();
    let (out, cs, st) = rendered(&action, Profile::IcaoEn);
    let rctx = ctx(&cs, &st, Profile::IcaoEn);
    let mut slow = Vec::new();
    for text in texts {
        for lang in [Lang::En, Lang::Pt] {
            slow.extend(timed("parse", text, || {
                let p = heard(text, lang);
                let _ = check_readback(&items("R27L Q4271 A5000"), &p);
            }));
            slow.extend(timed("parse_intercom", text, || {
                let _ = parse_intercom(text, lang);
            }));
        }
        slow.extend(timed("validate", text, || {
            let _ = validate(text, &out, &action, &rctx);
        }));
    }
    slow
}

#[test]
fn hostile_text_neither_panics_nor_stalls() {
    none(&run_hostile(&hostile(1_000)));
}

#[test]
#[ignore = "BUG: parse and parse_intercom are quadratic, 100 thousand characters take many seconds"]
fn hundred_thousand_characters_in_a_second() {
    none(&run_hostile(&hostile(100_000)));
}

#[test]
fn hostile_values_render() {
    let long = "x".repeat(20_000);
    for name in ["", "{}", "✈️", long.as_str()] {
        for profile in [Profile::IcaoEn, Profile::FaaEn, Profile::DeceaPt] {
            let cs = Callsign {
                written: name.into(),
                airline: None,
            };
            let st = station(name);
            let c = ctx(&cs, &st, profile);
            for action in [
                Action::Climb { alt_ft: i32::MAX },
                Action::Climb { alt_ft: i32::MIN },
                Action::LineUp {
                    runway: name.into(),
                },
                Action::Direct { fix: name.into() },
            ] {
                let out = render(&action, &c);
                let _ = validate(&out.spoken, &out, &action, &c);
                let _ = pilot_readback(&action, &c);
            }
        }
    }
}

// ---------------------------------------------------------------- 6. intercom

fn orders(lang: Lang, texts: &[&str], want: PmOrder) {
    let bad: Vec<String> = texts
        .iter()
        .filter(|t| parse_intercom(t, lang) != want)
        .map(|t| format!("{t:?} -> {:?}, not {want:?}", parse_intercom(t, lang)))
        .collect();
    none(&bad);
}

#[test]
fn stop_stops() {
    orders(
        Lang::Pt,
        &[
            "PM, pare",
            "pare",
            "para",
            "PM para",
            "PM, pára!",
            "é, PM, pare",
            "PM, pare agora",
            "PM, para de falar",
            "PM, silêncio",
            "PM, cancela",
            "copiloto, pare de transmitir",
        ],
        PmOrder::Stop,
    );
    orders(
        Lang::En,
        &[
            "PM stop",
            "stop",
            "PM, stop talking",
            "PM, cancel",
            "PM, be quiet",
            "copilot, stop, stop",
        ],
        PmOrder::Stop,
    );
}

#[test]
#[ignore = "BUG: several natural ways to say stop are not Stop"]
fn stop_variations() {
    let mut bad = Vec::new();
    for (lang, text) in [
        (Lang::Pt, "PM, por favor para"),
        (Lang::Pt, "é para PM"),
        (Lang::Pt, "uh PM para com isso"),
        (Lang::Pt, "não, para"),
        (Lang::Pt, "PM, não transmita"),
        (Lang::Pt, "PM, fica quieto"),
        (Lang::Pt, "PM, chega"),
        (Lang::En, "PM, don't transmit"),
        (Lang::En, "PM, abort"),
        (Lang::En, "PM shut up"),
    ] {
        let got = parse_intercom(text, lang);
        if got != PmOrder::Stop {
            bad.push(format!("{text:?} -> {got:?}"));
        }
    }
    none(&bad);
}

#[test]
fn ordinary_talk_is_not_an_order() {
    for text in ["que dia bonito", "você viu aquele avião", "vou ao banheiro"] {
        assert_eq!(parse_intercom(text, Lang::Pt), PmOrder::Unknown, "{text}");
    }
    for text in ["I will call my wife", "the radio is loud"] {
        assert_eq!(parse_intercom(text, Lang::En), PmOrder::Unknown, "{text}");
    }
}

/// Anything that would make the PM act on the radio.
fn acts(order: &PmOrder) -> bool {
    matches!(
        order,
        PmOrder::Transmit(_) | PmOrder::ReadBack | PmOrder::Tune | PmOrder::Squawk
    )
}

fn not_acted(cases: &[(Lang, &str)]) {
    let bad: Vec<String> = cases
        .iter()
        .filter(|(lang, text)| acts(&parse_intercom(text, *lang)))
        .map(|(lang, text)| format!("{text:?} -> {:?}", parse_intercom(text, *lang)))
        .collect();
    none(&bad);
}

#[test]
#[ignore = "BUG: a negated order is carried out (PM, não peça táxi -> Transmit)"]
fn negated_orders_are_not_carried_out() {
    not_acted(&[
        (Lang::Pt, "PM, não peça táxi"),
        (Lang::Pt, "PM, não sintonize"),
        (Lang::Pt, "PM, não coteje"),
        (Lang::Pt, "não precisa pedir táxi"),
        (Lang::En, "PM, do not request taxi"),
        (Lang::En, "PM, don't squawk yet"),
    ]);
}

#[test]
#[ignore = "BUG: an ordinary remark with a keyword becomes a radio order"]
fn remarks_are_not_orders() {
    not_acted(&[
        (Lang::En, "nice weather today"),
        (Lang::En, "what a nice landing"),
        (Lang::En, "I love this approach"),
        (Lang::En, "we should change the radio station"),
        (Lang::Pt, "o transponder está quebrado"),
    ]);
}
