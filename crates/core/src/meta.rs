//! The texts of a file and the agency rules that the app enforces itself.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Title limit at Adobe Stock.
pub const MAX_TITLE: usize = 70;
/// Shutterstock accepts descriptions of up to 200 characters.
pub const MAX_DESCRIPTION: usize = 200;
/// Adobe Stock accepts 49 keywords, Shutterstock 50.
pub const MAX_KEYWORDS: usize = 49;
/// Limit of the IPTC Keywords field, in bytes.
const MAX_KEYWORD_BYTES: usize = 64;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    pub title: String,
    pub description: String,
    pub keywords: Vec<String>,
}

impl Metadata {
    /// Tidies the texts up: extra spaces, repeated keywords, length limits.
    pub fn cleaned(self) -> Self {
        self.cleaned_to(MAX_DESCRIPTION)
    }

    /// Like `cleaned`, with a custom limit for the description.
    pub fn cleaned_to(self, max_description: usize) -> Self {
        let mut seen = HashSet::new();
        let keywords = self
            .keywords
            .iter()
            .flat_map(|k| k.split([',', ';']))
            .map(squash)
            .filter(|k| !k.is_empty() && k.len() <= MAX_KEYWORD_BYTES)
            .filter(|k| seen.insert(k.to_lowercase()))
            .take(MAX_KEYWORDS)
            .collect();
        Self {
            title: shorten_phrase(&squash(&self.title), MAX_TITLE),
            description: shorten_sentences(&squash(&self.description), max_description),
            keywords,
        }
    }

    pub fn problem(&self) -> Option<&'static str> {
        if self.title.is_empty() {
            Some("the title is missing")
        } else if self.description.is_empty() {
            Some("the description is missing")
        } else if self.keywords.is_empty() {
            Some("the keywords are missing")
        } else {
            None
        }
    }
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Cuts at the end of a sentence, or between words when the first sentence is too long.
fn shorten_sentences(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let head: String = text.chars().take(max).collect();
    match head.rfind(". ") {
        Some(end) => head[..=end].to_string(),
        None if head.ends_with('.') => head,
        None => shorten(text, max),
    }
}

/// Words that cannot end a title.
const DANGLING: [&str; 32] = [
    "a", "an", "the", "and", "or", "with", "without", "of", "in", "on", "at", "by", "for", "to", "from", "into",
    "near", "over", "under", "behind", "between", "through", "while", "as", "is", "are", "its", "his", "her", "their",
    "against", "toward",
];

/// Cuts at the last comma if that keeps at least half of the text, otherwise between
/// words, and never leaves a loose "and" or "with" at the end.
fn shorten_phrase(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut cut = shorten(text, max);
    if let Some(comma) = cut.rfind(", ")
        && cut[..comma].chars().count() * 2 >= max
    {
        cut.truncate(comma);
    }
    while let Some((rest, last)) = cut.rsplit_once(' ') {
        if !DANGLING.contains(&last.to_lowercase().as_str()) {
            break;
        }
        cut = rest.trim_end_matches([' ', ',']).to_string();
    }
    cut
}

/// Cuts between words.
fn shorten(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let head: String = text.chars().take(max + 1).collect();
    let cut = match head.rfind(' ') {
        Some(space) => &head[..space],
        None => return text.chars().take(max).collect(),
    };
    cut.trim_end_matches([' ', ',', '.', ';', ':', '-']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_keywords_and_limits() {
        let mut keywords = vec!["beach".into(), "Beach, sea".into()];
        keywords.extend((0..80).map(|i| format!("word{i}")));
        let m = Metadata {
            title: "  Aerial   view\nof a long sandy beach with turquoise waves and people walking at sunset ".into(),
            description: "ok".into(),
            keywords,
        }
        .cleaned();
        assert!(m.title.chars().count() <= MAX_TITLE);
        assert!(m.title.starts_with("Aerial view of a long"));
        assert_eq!(m.keywords.len(), MAX_KEYWORDS);
        assert_eq!(m.keywords[..3], ["beach", "sea", "word0"]);
    }

    #[test]
    fn long_description_ends_with_a_full_sentence() {
        let first = "A fast stream rushes over moss-covered boulders beside golden autumn grass.";
        let text = format!("{first} Soft overcast light gives a calm mood, {}", "with a steady static camera ".repeat(8));
        assert_eq!(shorten_sentences(&text, MAX_DESCRIPTION), first);
        let single = "word ".repeat(60);
        assert!(shorten_sentences(single.trim(), MAX_DESCRIPTION).ends_with("word"));
    }

    #[test]
    fn long_title_still_reads_as_finished() {
        let man = "Elderly man with long gray beard and forehead markings, black and white portrait";
        assert_eq!(shorten_phrase(man, MAX_TITLE), "Elderly man with long gray beard and forehead markings");
        let sea = "Fishing boats rest on the empty sandy beach under a cloudy sky with the harbor wall";
        assert_eq!(shorten_phrase(sea, MAX_TITLE), "Fishing boats rest on the empty sandy beach under a cloudy sky");
    }

    #[test]
    fn shortens_without_spaces() {
        assert_eq!(shorten(&"ż".repeat(100), 70).chars().count(), 70);
    }
}
