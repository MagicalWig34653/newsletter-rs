//! One word per state of a person (card A4AC80AD): the administration interface reads the same file.

use std::{collections::HashMap, sync::LazyLock};

static WORDS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../frontend/src/verwaltung/status-words.json"))
        .expect("status-words.json")
});

/// German word for a stored status or status filter; `None` for anything else.
pub fn status_word(status: &str) -> Option<&'static str> {
    // „ohne“ is the stored form of „none“.
    let key = if status == "ohne" { "none" } else { status };
    WORDS.get(key).copied()
}

/// The word of a state that is known to exist.
pub fn word(status: &str) -> &'static str {
    status_word(status).expect("state with a word")
}

/// The same word where it starts a line.
pub fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}
