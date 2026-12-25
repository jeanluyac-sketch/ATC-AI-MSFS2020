//! Station names as each profile says them: "Aurora Tower", "Torre Aurora".

use atc_contracts::atc::{Lang, Profile, Role, Station};

use crate::words::fold;

/// Role, its words in English and Portuguese; the first Portuguese word is the one we say.
///
/// Departure comes before Approach only for its own words: both are "Controle" in Brazil.
const ROLES: &[(Role, &[&str], &[&str])] = &[
    (
        Role::Clearance,
        &["clearance", "delivery", "del", "clr"],
        &["Tráfego", "Autorização"],
    ),
    (Role::Ground, &["ground", "gnd"], &["Solo"]),
    (Role::Tower, &["tower", "twr"], &["Torre"]),
    (
        Role::Departure,
        &["departure", "dep"],
        &["Controle", "Saída"],
    ),
    (
        Role::Approach,
        &["approach", "app", "control", "radar"],
        &["Controle", "Aproximação"],
    ),
    (Role::Center, &["center", "centre", "ctr"], &["Centro"]),
    (Role::Atis, &["atis", "information"], &["Informação"]),
    (Role::Fss, &["radio", "fss"], &["Rádio"]),
];

fn english(role: Role) -> &'static str {
    match role {
        Role::Clearance => "Clearance",
        Role::Ground => "Ground",
        Role::Tower => "Tower",
        Role::Departure => "Departure",
        Role::Center => "Center",
        Role::Atis => "Information",
        Role::Fss => "Radio",
        _ => "Approach",
    }
}

/// The station's name in the profile's language; a name without its role's word stays as it is.
pub fn station_name(station: &Station, profile: Profile) -> String {
    name_for(&station.name, Some(station.role), profile.lang())
}

/// Without `role`, the first role word found in the name decides.
pub(crate) fn name_for(name: &str, role: Option<Role>, lang: Lang) -> String {
    let entry = ROLES.iter().find(|(r, en, pt)| match role {
        Some(role) => *r == role,
        None => name
            .split_whitespace()
            .any(|w| english_word(w, en) || portuguese_word(w, pt)),
    });
    let Some((role, en, pt)) = entry else {
        return name.to_string();
    };
    let words: Vec<&str> = name.split_whitespace().collect();
    let in_en = words.iter().any(|w| english_word(w, en));
    let in_pt = words.iter().any(|w| portuguese_word(w, pt));
    // Already right: "Boreal Radar" and "Boreal Delivery" are names in use in English.
    let done = match lang {
        Lang::En => in_en || !in_pt,
        Lang::Pt => !in_en && !in_pt,
    };
    if done {
        return name.to_string();
    }
    let place: Vec<&str> = words
        .into_iter()
        .filter(|w| !english_word(w, en) && !portuguese_word(w, pt))
        .collect();
    let place = place.join(" ");
    match lang {
        Lang::En => format!("{place} {}", english(*role)),
        Lang::Pt => format!("{} {place}", pt[0]),
    }
    .trim()
    .to_string()
}

fn english_word(word: &str, list: &[&str]) -> bool {
    list.contains(&fold(word).as_str())
}

fn portuguese_word(word: &str, list: &[&str]) -> bool {
    list.iter().any(|w| fold(w) == fold(word))
}
