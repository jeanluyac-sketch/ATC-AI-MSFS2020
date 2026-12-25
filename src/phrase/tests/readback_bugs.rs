//! Wrong readbacks accepted as correct. A test ignored with "BUG:" exposes a defect still open;
//! run them with `cargo test -p atc-phrase --test readback_bugs -- --ignored`.

use atc_contracts::atc::*;
use atc_phrase::*;

fn runway(verb: ClearanceVerb) -> Vec<Item> {
    vec![Item::Runway("27L".into()), Item::Clearance(verb)]
}

fn hold_short() -> Vec<Item> {
    vec![Item::HoldShort("27L".into())]
}

fn none_complete(lang: Lang, cases: &[(Vec<Item>, &str)]) {
    let ctx = ParseCtx::default();
    let bad: Vec<&str> = cases
        .iter()
        .filter(|(want, text)| check_readback(want, &parse(text, lang, &ctx)) == Readback::Complete)
        .map(|c| c.1)
        .collect();
    assert!(bad.is_empty(), "accepted as correct: {bad:#?}");
}

#[test]
#[ignore = "BUG: 'pro' before a number is rewritten to 'proa', so a level or speed passes as a heading"]
fn pro_is_not_a_heading() {
    none_complete(
        Lang::Pt,
        &[
            (vec![Item::Heading(270)], "suba pro dois sete zero"),
            (vec![Item::Heading(270)], "desça pro dois sete zero"),
            (vec![Item::Heading(90)], "reduzindo pro zero nove zero"),
        ],
    );
}

#[test]
#[ignore = "BUG: take-off read back to a line-up clearance is accepted"]
fn take_off_is_not_a_line_up() {
    let want = runway(ClearanceVerb::LineUp);
    none_complete(
        Lang::En,
        &[
            (want.clone(), "line up and takeoff runway 27 left"),
            (want.clone(), "line up and wait runway 27 left then takeoff"),
        ],
    );
    none_complete(Lang::Pt, &[(want, "alinhar e decolar pista 27 esquerda")]);
}

#[test]
#[ignore = "BUG: 'holding position' or 'until cleared' together with the take-off is accepted"]
fn waiting_is_not_a_take_off_readback() {
    let want = runway(ClearanceVerb::Takeoff);
    none_complete(
        Lang::En,
        &[
            (
                want.clone(),
                "holding position runway 27 left cleared for takeoff",
            ),
            (
                want.clone(),
                "holding short until clear for takeoff runway 27 left",
            ),
            (
                want.clone(),
                "waiting to be cleared for takeoff runway 27 left",
            ),
        ],
    );
    none_complete(
        Lang::Pt,
        &[
            (
                want.clone(),
                "mantenho posição até autorizado decolar pista 27 esquerda",
            ),
            (
                want.clone(),
                "mantendo posição pista 27 esquerda autorizado decolar",
            ),
            (want, "aguardo autorizado decolar pista 27 esquerda"),
        ],
    );
}

#[test]
#[ignore = "BUG: saying the aircraft will cross is accepted as a hold-short readback"]
fn crossing_is_not_holding_short() {
    none_complete(
        Lang::En,
        &[
            (hold_short(), "holding short runway 27 left and crossing"),
            (
                hold_short(),
                "holding short runway 27 left cleared to cross",
            ),
            (hold_short(), "hold short runway 27 left then cross"),
        ],
    );
    none_complete(
        Lang::Pt,
        &[(
            hold_short(),
            "mantendo antes da pista 27 esquerda e cruzando",
        )],
    );
}

#[test]
#[ignore = "BUG: the 'or left' repair turns 'runway two or left' into runway 29 left"]
fn or_left_does_not_invent_a_nine() {
    none_complete(
        Lang::En,
        &[(vec![Item::Runway("29L".into())], "runway two or left")],
    );
}

/// The other side of the "pro" repair: a right altitude said the colloquial way is refused.
#[test]
#[ignore = "BUG: 'desça pro cinco mil' is not understood as an altitude"]
fn colloquial_pro_before_an_altitude() {
    let heard = parse("desça pro cinco mil", Lang::Pt, &ParseCtx::default());
    assert_eq!(
        check_readback(&[Item::Altitude(5000)], &heard),
        Readback::Complete
    );
}

/// "Clear to" is what the recogniser often returns for "cleared to". With "runway" in the same call
/// it becomes a runway-vacated report, so the engine never corrects the wrong values and hands off.
#[test]
#[ignore = "BUG: a readback that starts with 'clear to' is taken for a runway-vacated report"]
fn clear_to_is_still_a_readback() {
    for text in [
        "clear to Boreal airport, runway 09, climb 7000 ft, squawk 1111, ZZ-DMO",
        "clear to cross runway 09",
    ] {
        let heard = parse(text, Lang::En, &ParseCtx::default());
        assert_eq!(heard.intent, Intent::Readback, "{text}");
    }
}

/// Heard from the Brazilian voice flight with seed 2: "sete meia" comes back as "sete e meia", and
/// the clearance was asked for again and again for 24 minutes of the flight.
#[test]
#[ignore = "BUG: 'um sete e meia zero' is not understood as code 1760"]
fn e_between_two_digits_of_a_code() {
    let text = "acione transponder um sete e meia zero";
    let heard = parse(text, Lang::Pt, &ParseCtx::default());
    assert_eq!(
        check_readback(&[Item::Squawk(1760)], &heard),
        Readback::Complete
    );
}
