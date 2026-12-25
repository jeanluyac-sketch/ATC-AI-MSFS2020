//! The phonetic alphabet as recognisers really write it, and what must not come of tolerating it.

use atc_contracts::atc::{Callsign, ClearanceVerb, Item, Lang};
use atc_phrase::{CallsignMatch, Intent, ParseCtx, Readback, check_readback, hints, parse};

fn ctx(own: &str) -> ParseCtx {
    ParseCtx {
        callsign: Some(Callsign {
            written: own.into(),
            airline: None,
        }),
        stations: vec!["Boreal Tower".into()],
        ..ParseCtx::default()
    }
}

fn heard(text: &str, lang: Lang) -> CallsignMatch {
    parse(text, lang, &ctx("ZZ-DMO")).callsign
}

#[test]
fn misspelt_letters_still_give_the_own_call_sign() {
    for form in [
        "zulu zulu delta mak oscar",
        "zulu zulu delta mick oscar",
        "zulu zulu delta micke oscar",
        "zulu zulu delta maick oscar",
        "zulu zulu delta mayk oscar",
        "zulu zulu delta micka oscar",
        "zulu zulu delta makoscar",
        "zulu zulo delta mike oscar",
        "zuluzulo delta mike oscar",
        "zulu zulu dlta mike oscar",
        "zuluzulo dlta makoscar",
        "Zulu Zulo Dlta Maick Oscar",
        "zulo zulo, delta Mickacar",
        "zulo, zuluzo delda mayk Oscar",
        "zuzulo delta Micke Oscar",
        "zululo delta Makoscar",
        "zullo, zullo Dlta Makoskar",
        "zulo, zulo, deu Micke Oscar",
        "zulo, zulu, da Micke Oscar",
        "zulo zulo delta Michael Oscar",
        "zulo, zulu, delta makscar",
        // One position not understood, or lost.
        "zulu zulu delta blergh oscar",
        "zulu zulu delta oscar",
        "zulu delta mike oscar",
    ] {
        for text in [
            format!("Pista 15, autorizado pouso, {form}"),
            format!("Torre Boreal, {form}, estabilizado na final, pista 15"),
            format!("{form} pista 15 autorizado pouso"),
        ] {
            let p = parse(&text, Lang::Pt, &ctx("ZZ-DMO"));
            assert_eq!(p.callsign, CallsignMatch::Full, "{text}");
            assert!(
                p.items.contains(&Item::Runway("15".into())),
                "{text}: {p:?}"
            );
        }
        let text = format!("Runway 15, cleared to land, {form}, good day");
        assert_eq!(heard(&text, Lang::En), CallsignMatch::Full, "{text}");
        let want = [
            Item::Runway("15".into()),
            Item::Clearance(ClearanceVerb::Land),
        ];
        let p = parse(&text, Lang::En, &ctx("ZZ-DMO"));
        assert_eq!(check_readback(&want, &p), Readback::Complete, "{text}");
    }
    let p = parse(
        "runway 27, papatango alphabo charlie",
        Lang::En,
        &ctx("PT-ABC"),
    );
    assert_eq!(p.callsign, CallsignMatch::Full);
}

#[test]
fn another_call_sign_stays_another() {
    for (own, form) in [
        ("ZZ-DMO", "zulu zulu delta tango oscar"),
        ("ZZ-DMO", "zulu zulu delta mike alfa"),
        ("ZZ-DMO", "zulu zulu delta mike papa"),
        ("ZZ-DTO", "zulu zulu delta mak oscar"),
        ("ZZ-DMO", "papa tango alfa bravo charlie"),
        ("N123AB", "november one two four alpha bravo"),
        ("N123AB", "november one two alpha bravo"),
        ("ZZ-DMO", "papa zulu zulu delta mike alfa"),
    ] {
        for text in [
            format!("runway 15, cleared to land, {form}"),
            format!("{form}, runway 15, cleared to land"),
        ] {
            let p = parse(&text, Lang::En, &ctx(own));
            assert!(
                !matches!(p.callsign, CallsignMatch::Full),
                "{own}: {text}: {p:?}"
            );
            let want = [
                Item::Runway("15".into()),
                Item::Clearance(ClearanceVerb::Land),
            ];
            assert_ne!(
                check_readback(&want, &p),
                Readback::Complete,
                "{own}: {text}"
            );
        }
    }
}

#[test]
fn letters_are_guessed_only_where_letters_belong() {
    let vias = |text: &str, lang| {
        let p = parse(text, lang, &ctx("ZZ-DMO"));
        p.items
            .iter()
            .find_map(|i| match i {
                Item::Via(v) => Some(v.clone()),
                _ => None,
            })
            .unwrap_or_default()
    };
    assert_eq!(
        vias("táxi via maick, zulo, zulu zulu delta mike oscar", Lang::Pt),
        ["M", "Z"]
    );
    assert_eq!(
        vias("taxi via mick, zulu zulu delta mike oscar", Lang::En),
        ["M"]
    );
    // Between two letters nothing is chosen, and one letter is never another.
    assert_eq!(vias("taxi via bravo", Lang::En), ["B"]);
    assert!(vias("taxi via blorg", Lang::En).is_empty());
    for text in ["mick is here", "the mac is on", "climb to mick five"] {
        let p = parse(text, Lang::En, &ctx("ZZ-DMO"));
        assert_eq!(p.callsign, CallsignMatch::None, "{text}");
        assert!(
            p.items.is_empty() && p.info_letter.is_none(),
            "{text}: {p:?}"
        );
    }
    let p = parse("solicito táxi, informação zulo", Lang::Pt, &ctx("ZZ-DMO"));
    assert_eq!((p.intent, p.info_letter), (Intent::RequestTaxi, Some('Z')));
}

#[test]
fn a_misspelt_call_sign_never_mends_a_value() {
    let want = [Item::Runway("15".into())];
    for text in [
        "pista 16, zulu zulo delta mak oscar",
        "pista 1, zulu zulo delta mak oscar",
        "pista um cico, zulu zulo delta mak oscar",
        "pista 15 direita, zuluzulo dlta makoscar",
    ] {
        let p = parse(text, Lang::Pt, &ctx("ZZ-DMO"));
        assert_ne!(check_readback(&want, &p), Readback::Complete, "{text}");
    }
}

#[test]
fn hints_have_no_loose_common_words() {
    for lang in [Lang::En, Lang::Pt] {
        let all = hints(&ctx("ZZ-DMO"), lang);
        for word in ["or", "its", "im", "well", "ou", "numero"] {
            assert!(!all.iter().any(|h| h == word), "{word}");
        }
    }
}

/// Nothing checks the procedure's name, so a mangled one must not spoil the rest.
#[test]
fn a_mangled_departure_name_does_not_spoil_the_clearance() {
    let mut ctx = ctx("ZZ-DMO");
    ctx.names = vec!["Boreal Ficticio".into(), "AUR1A".into()];
    let want = [
        Item::Limit("Boreal Ficticio".into()),
        Item::Runway("27".into()),
        Item::Altitude(5000),
        Item::Squawk(5767),
        Item::Frequency(119_100_000),
    ];
    for (sid, squawk, complete) in [
        ("via saída, aore, um alfa", "sete", true),
        ("via saída ao aor um alfa", "sete", true),
        ("via a saída da orze um alfa", "sete", true),
        ("via saída a um alfa", "sete", true),
        ("via saída aor um alfa", "seis", false),
    ] {
        let text = format!(
            "Autorizado até boreal fictício, {sid}, pista dois, sete, suba para cinco mil pés, \
             acione cinco, sete, meia, {squawk}, frequência um um nove decimal, um, zulo zulo \
             delta makoscar."
        );
        let p = parse(&text, Lang::Pt, &ctx);
        let got = check_readback(&want, &p);
        assert_eq!(got == Readback::Complete, complete, "{text}\n{p:?}");
    }
}

/// "um" after "pista" and "proa" is fused by the recogniser. Ten voices saying "pista cinco",
/// "pista zero cinco" and "proa cinco zero" never gave these words.
#[test]
fn a_one_fused_with_the_word_before_it_is_still_said() {
    let item = |text: &str| parse(text, Lang::Pt, &ctx("ZZ-DMO")).items;
    for text in ["Pistam cinco", "Pistom cinco", "Pista um cinco"] {
        assert_eq!(item(text), [Item::Runway("15".into())], "{text}");
    }
    for text in [
        "Prom cinco, zero",
        "Pro um cinco, zero",
        "Proa um cinco zero",
    ] {
        assert_eq!(item(text), [Item::Heading(150)], "{text}");
    }
    assert_eq!(item("Pista cinco"), [Item::Runway("05".into())]);
    assert_eq!(item("Pista zero cinco"), [Item::Runway("05".into())]);
    assert_eq!(item("Pro cinco zero"), [Item::Heading(50)]);
}
