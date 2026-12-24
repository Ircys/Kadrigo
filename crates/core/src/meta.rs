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
    /// Tidies the texts up: extra spaces, repeated and surplus keywords. Never cuts a title or a description.
    pub fn cleaned(self) -> Self {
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
        Self { title: squash(&self.title), description: squash(&self.description), keywords }
    }

    /// Shortens texts from the AI. A description loses whole sentences only, so a single
    /// long sentence can still be over the limit.
    pub fn shortened(self, max_description: usize) -> Self {
        Self {
            title: shorten_phrase(&self.title, MAX_TITLE),
            description: keep_sentences(&self.description, max_description),
            ..self
        }
    }

    /// Two different seasons cannot both be true, so only the first one stays among the keywords.
    pub fn one_season(mut self) -> Self {
        let season = |keyword: &str| match keyword.to_lowercase().as_str() {
            "spring" | "springtime" => Some(0),
            "summer" | "summertime" => Some(1),
            "autumn" | "fall" => Some(2),
            "winter" | "wintertime" => Some(3),
            _ => None,
        };
        let first = self.keywords.iter().find_map(|k| season(k));
        self.keywords.retain(|k| season(k).is_none_or(|found| Some(found) == first));
        self
    }

    /// The AI likes to add a season to any green meadow. Unless the title or the description
    /// names it too, it was only a guess.
    pub fn without_guessed_season(mut self) -> Self {
        let texts = format!("{} {}", self.title, self.description).to_lowercase();
        let mentioned = |season: &str| texts.split(|c: char| !c.is_alphabetic()).any(|word| word == season);
        self.keywords.retain(|keyword| {
            let keyword = keyword.to_lowercase();
            let season = match keyword.as_str() {
                // Inside a phrase these can mean water or falling.
                "spring" | "springtime" => Some("spring"),
                "fall" => Some("autumn"),
                _ => ["summer", "autumn", "winter"].into_iter().find(|season| keyword.contains(season)),
            };
            season.is_none_or(|season| mentioned(season) || (season == "autumn" && mentioned("fall")))
        });
        self
    }

    pub fn missing(&self) -> Option<&'static str> {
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

    /// Why the texts cannot be saved.
    pub fn problem(&self) -> Option<&'static str> {
        if self.title.chars().count() > MAX_TITLE {
            Some("the title is too long")
        } else if self.description.chars().count() > MAX_DESCRIPTION {
            Some("the description is too long")
        } else {
            self.missing()
        }
    }
}

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Drops sentences from the end until the text fits. The first one always stays whole.
fn keep_sentences(text: &str, max: usize) -> String {
    let mut kept = text;
    while kept.chars().count() > max {
        match kept.trim_end_matches('.').rfind(". ") {
            Some(end) => kept = &kept[..=end],
            None => break,
        }
    }
    kept.to_string()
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
        .cleaned()
        .shortened(MAX_DESCRIPTION);
        assert!(m.title.chars().count() <= MAX_TITLE);
        assert!(m.title.starts_with("Aerial view of a long"));
        assert_eq!(m.keywords.len(), MAX_KEYWORDS);
        assert_eq!(m.keywords[..3], ["beach", "sea", "word0"]);
    }

    #[test]
    fn long_description_loses_whole_sentences_only() {
        let first = "A fast stream rushes over moss-covered boulders beside golden autumn grass.";
        let text = format!("{first} Soft overcast light gives a calm mood, {}.", "with a steady static camera ".repeat(8));
        assert_eq!(keep_sentences(&text, MAX_DESCRIPTION), first);
        let single = format!("{}end.", "word ".repeat(60));
        assert_eq!(keep_sentences(&single, MAX_DESCRIPTION), single);
        let meta = Metadata { title: "Stream".into(), description: single, keywords: vec!["stream".into()] };
        assert_eq!(meta.cleaned().problem(), Some("the description is too long"));
    }

    #[test]
    fn a_season_only_among_keywords_is_a_guess() {
        let kept = |description: &str| {
            let keywords = ["meadow", "Summer landscape", "spring", "hot spring", "fall"].map(String::from).to_vec();
            Metadata { description: description.into(), keywords, ..Metadata::default() }.without_guessed_season().keywords
        };
        assert_eq!(kept("Green grass by a waterfall."), ["meadow", "hot spring"]);
        assert_eq!(kept("Autumn grass."), ["meadow", "hot spring", "fall"]);
    }

    #[test]
    fn keywords_name_one_season() {
        let keywords = ["forest", "autumn", "Summer", "fall", "winter coat"].map(String::from).to_vec();
        let meta = Metadata { keywords, ..Metadata::default() }.one_season();
        assert_eq!(meta.keywords, ["forest", "autumn", "fall", "winter coat"]);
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
