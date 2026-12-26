//! The hero's names as options of the game.
//!
//! The original asks for them in a dialog at every new game
//! (`Fn_NAMEENTRY` `0x100019b0` of `NameEntry.sdll`): family and given
//! name, and how each is read. VNRevival asks through the interface, and
//! they can be changed in *Settings → Game* too. What was typed last is
//! kept across games in the globals `ChangeName0n`, as in the original.

use overflow_mainsystem::xml_save::Value;
use vnr_core::{GameOption, Language};

use crate::config::NAMES;
use crate::vm::Variables;

/// Most characters of a name.
const MAX_CHARS: usize = 6;

/// The names in the order of their variables: English, Spanish, Japanese.
const LABELS: [[&str; 3]; NAMES] = [
    ["Surname", "Apellido", "姓"],
    ["Given name", "Nombre", "名"],
    ["Surname (reading)", "Apellido (lectura)", "姓（よみ）"],
    ["Given name (reading)", "Nombre (lectura)", "名（よみ）"],
];

const HINT: [&str; 3] = [
    "Voices say the hero's name only while both readings are the original ones.",
    "Las voces dicen el nombre del protagonista solo si las dos lecturas son las originales.",
    "よみが両方とも初期値のときだけ、ボイスが主人公の名前を呼びます。",
];

fn word(words: [&str; 3], language: Language) -> String {
    match language {
        Language::English => words[0],
        Language::Spanish => words[1],
        Language::Japanese => words[2],
    }
    .to_string()
}

fn variable(i: usize) -> String {
    format!("ChangeName{i:02}")
}

/// Name `i` as typed last, if ever.
pub fn typed(globals: &Variables, i: usize) -> Option<&str> {
    match globals.get(&variable(i)) {
        Some(Value::Str(name)) if !name.is_empty() => Some(name),
        _ => None,
    }
}

/// Most characters name `i` can have: the default one may be longer in a
/// translation.
fn limit(own: &str) -> usize {
    own.chars().count().max(MAX_CHARS)
}

/// The fields of the interface: the names as they are `now`, and the
/// game's `own`.
pub fn fields(now: &[String; NAMES], own: &[String; NAMES], language: Language) -> Vec<GameOption> {
    (0..NAMES)
        .map(|i| GameOption {
            id: variable(i),
            label: word(LABELS[i], language),
            value: now[i].clone(),
            default: own[i].clone(),
            max_chars: limit(&own[i]),
            // The readings pick the voices.
            hint: (i >= 2).then(|| word(HINT, language)),
            choices: Vec::new(),
        })
        .collect()
}

/// The number of the name an option is.
pub fn index(id: &str) -> Option<usize> {
    (0..NAMES).find(|&i| variable(i) == id)
}

/// Keeps name `i`, whose default is `own`, and gives it as it is kept; an
/// error says why it cannot be.
pub fn set(globals: &mut Variables, i: usize, own: &str, value: &str) -> Result<String, String> {
    if value.is_empty() {
        return Err("it cannot be empty".into());
    }
    let limit = limit(own);
    if value.chars().count() > limit {
        return Err(format!("at most {limit} characters"));
    }
    // `NameEntry_MaskPrivateUse` (`0x10001080`): those stand for the
    // names in the texts.
    let name = value.replace(|c| ('\u{e000}'..='\u{f8ff}').contains(&c), "?");
    globals.insert(variable(i), Value::Str(name.clone()));
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_names_are_checked_and_kept() {
        let own = ["間", "瞬", "はざま", "しゅん"].map(String::from);
        let mut globals = Variables::new();
        let kept = set(&mut globals, 1, "瞬", "太郎\u{f8f0}").unwrap();
        assert_eq!(kept, "太郎?");
        assert!(set(&mut globals, 1, "瞬", "").is_err());
        assert!(set(&mut globals, 1, "瞬", "あいうえおかき").is_err());
        let mut now = own.clone();
        now[1] = kept;
        let fields = fields(&now, &own, Language::English);
        assert_eq!(
            (fields[1].value.as_str(), fields[1].default.as_str()),
            ("太郎?", "瞬")
        );
        assert_eq!(index(&fields[3].id), Some(3));
        assert_eq!(index("ChangeName04"), None);
        // A longer default can be typed again.
        assert!(set(&mut globals.clone(), 0, "Shirakawa", "Shirakawa").is_ok());
        assert_eq!(typed(&globals, 1), Some("太郎?"));
        assert_eq!(typed(&globals, 0), None);
    }
}
