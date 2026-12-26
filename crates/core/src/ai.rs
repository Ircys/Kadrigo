//! Describes the previews with AI, using the user's own API key or a model on their own computer.

use crate::agency;
use crate::ask::{Ai, Part, Question, skip};
use crate::meta::{MAX_DESCRIPTION, Metadata};
use crate::preview::Preview;
use crate::scan::{Kind, MediaFile};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Fast,
    Precise,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct Answer {
    /// The language that the photographer's note asks for, for example Polish for "opisy po polsku" and German for
    /// "descriptions in German". English when no note asks for a language, whatever language the note is written in.
    // Comes first, because small models overlook such a request unless they have to name the language.
    #[expect(dead_code, reason = "only makes the AI decide before it writes")]
    language: String,
    /// Short, specific title in that language, at most 60 characters, complete on its own.
    title: String,
    /// Complete factual sentences in that language, within the length given in the instructions.
    description: String,
    /// Up to 45 keywords in that language, most important first.
    keywords: Vec<String>,
    /// One name from the Adobe Stock category list.
    adobe_category: String,
    /// One or two names from the Shutterstock category list, best match first.
    shutterstock_categories: Vec<String>,
    /// Visible brand names, logos and similar, empty when there are none.
    brands: Vec<String>,
    /// True when somebody in the picture could be recognized, by a visible face, also from the side or partly covered.
    /// False for silhouettes, people seen only from behind, tiny figures far away, faces hidden by a mask or a helmet,
    /// hands, statues and drawings.
    person: bool,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct Shorter {
    /// The shortened description.
    description: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Described {
    pub meta: Metadata,
    /// Adobe Stock category number.
    pub adobe: Option<u8>,
    pub shutterstock: Vec<String>,
    /// What could stop the file from being sold as commercial.
    pub brands: Vec<String>,
    /// Somebody can be recognized, so commercial use needs a model release.
    pub person: bool,
    /// Price of the request in dollars.
    pub cost: f64,
}

/// `fatal` means that the next files would fail too.
#[derive(Clone, Debug, Default, Serialize)]
pub struct AiError {
    pub message: String,
    pub fatal: bool,
    /// Dollars. An answer that cannot be used is paid for too.
    pub cost: f64,
}

/// An editorial description starts with the place and date, for example
/// `KRAKOW, POLAND – DECEMBER 23, 2026: `. The app adds them, not the AI.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Editorial {
    /// Empty until the user enters both the place and the date.
    pub dateline: String,
}

impl Editorial {
    /// How many characters are left for the description itself.
    fn room(&self) -> usize {
        let used = self.dateline.chars().count();
        MAX_DESCRIPTION.saturating_sub(if used == 0 { TYPICAL_DATELINE } else { used }).max(60)
    }
}

const TYPICAL_DATELINE: usize = 45;

const BASE: &str = "You write metadata for stock photo and video agencies such as Adobe Stock and Shutterstock. \
You receive a downscaled photo, or frames from one video clip in chronological order.

First name the language to write in: English, also when the note is in another language. Only when the note explicitly asks for a particular language, for example \"descriptions in German\" or \"opisy po polsku\", it is that one. Write the title, the description and every keyword in it. Brands are always in English.
- title: what a buyer would search for, natural phrase in sentence case (capitalize only the first word and proper names), at most 60 characters, no commas, no trailing period. It must read as finished: drop the least important detail rather than run long.
- keywords: usually 30 to 45 single words or short phrases, most important first, because agencies weigh the first ten most. Cover subject, action, setting and concepts. Every keyword must be something a buyer would type to find this exact shot: leave out vague words such as light, mood or human. No duplicates, no singular and plural of the same word, no commas inside a keyword. Never use suggestive words about people, such as flirting or seductive.
- description: complete factual sentences. For a clip, also name the action. Mention camera movement only when the framing clearly changes from frame to frame. When it does not change, write nothing about the camera at all, not even that it is still. Never mention the clip length or technical data. Write plainly, like a photographer captioning their own work: no filler such as \"creating a calm mood\", \"evoking\", \"capturing the essence\" or \"the scene\".

These rules apply to the title, the description and every keyword. Describe only what is visible or stated in the photographer's note. Do not guess species, city, country or landmark: use the general term when unsure, for example sea turtle, not green turtle, and conifer or evergreen tree, not spruce, pine or fir. Write sunset or sunrise only when the sun itself is visible low in the sky or the note says so. Warm light alone is at most golden hour. Name a season only when snow, foliage or blossom clearly shows it, and never more than one. Write slow motion, time lapse or close up only when it is certain. Do not state a person's religion, nationality or occupation unless the note says so: describe their visible clothing, markings and accessories instead. Never use camera models or the words photo, image, footage, video and clip.

Before you answer, read the keywords once more and delete each one that you could not point to in the picture: a species or breed, a kind of rock, a country, region, mountain range or ocean, ethnicity or descent, a season (green grass is not summer), weather that is not visible, and moods that contradict the shot, such as calm for rushing water. The same goes for framing: close up means a face or a detail that fills the frame, and headshot means head and shoulders only. Fewer keywords are better than wrong ones, down to 20.

Categories: pick exactly one Adobe Stock category and one or two Shutterstock categories, spelled exactly as on the lists.

Brands: list every visible brand name, logo, model name, license plate, sign or label with readable text, and artwork, even a small or partly covered one, because agencies reject such commercial files. At most 5 entries, each 2 to 8 words saying what it is and where, for example: \"FLASH MASTER\" text on the light meter. Leave out plain numbers, generic labels such as POWER or EXIT, and flags. Return an empty list when nothing like that is visible, and do not guess a brand from the shape of a product.";

const COMMERCIAL: &str = "These files are for commercial use.
- description length: one or two sentences, 100 to 170 characters in total. Text over 200 characters is cut off. Name the subject, setting and light.
- Never use brand names, trademarks or names of real people.";

fn editorial_rules(editorial: &Editorial) -> String {
    let room = editorial.room();
    let mut rules = format!(
        "These files are for editorial use, to illustrate news and real events.
- description length: one sentence in the active present tense, at most {room} characters. Longer text is cut off. Say who or what is shown and what is happening. State facts only, without opinions, mood or praise.
- The app puts the place and date in front of the description, so do not repeat them there.
- Name a brand, building, event or person only when it is clearly legible in the picture or stated in the note."
    );
    if !editorial.dateline.is_empty() {
        rules.push_str(&format!(
            "\n- Place and date given by the photographer: {}. Use the city and country in the keywords, and in the title when they fit.",
            editorial.dateline.trim_end_matches([':', ' '])
        ));
    }
    rules
}

/// What the photographer says, in any language.
#[derive(Clone, Copy, Default)]
pub struct Notes<'a> {
    /// About the whole batch.
    pub all: &'a str,
    /// About this file only.
    pub file: &'a str,
}

/// `many`: more files follow at once, so the API keeps the instructions for a few minutes. That makes the first
/// file slightly more expensive and every next one much cheaper.
pub async fn describe(
    ai: &Ai,
    quality: Quality,
    file: &MediaFile,
    preview: &Preview,
    notes: Notes<'_>,
    editorial: Option<&Editorial>,
    many: bool,
) -> Result<Described, AiError> {
    let (answer, mut cost) = ai.ask::<Answer>(quality, question(file, preview, notes, editorial, many)).await?;
    let room = editorial.map_or(MAX_DESCRIPTION, Editorial::room);
    let mut meta = Metadata { title: capitalized(&answer.title), description: answer.description, keywords: answer.keywords }
        .cleaned()
        .one_season()
        .without_plurals()
        .shortened(room);
    // The photographer may have named the season or the place in any language.
    if says_nothing(notes.all) && says_nothing(notes.file) {
        meta = meta.without_guesses(editorial.is_some_and(|editorial| !editorial.dateline.is_empty()));
    }
    let adobe = agency::adobe_number(&answer.adobe_category);
    let shutterstock = agency::shutterstock_known(&answer.shutterstock_categories, file.kind);
    if meta.missing().is_some() {
        return Err(AiError { cost, ..skip("The AI returned incomplete metadata. Try again.") });
    }
    if meta.description.chars().count() > room {
        let (shorter, extra) = shorten(ai, quality, &meta.description, room).await;
        cost += extra;
        // Without a shorter version the full text stays, and the card shows that it is too long.
        if let Some(description) = shorter {
            meta.description = description;
        }
    }
    let brands = answer.brands.iter().map(|b| b.trim().to_string()).filter(|b| !b.is_empty()).take(5).collect();
    Ok(Described { meta, adobe, shutterstock, brands, person: answer.person, cost })
}

/// An empty note, or one that only asks for Polish: `Opisy i słowa kluczowe po polsku, proszę`.
fn says_nothing(note: &str) -> bool {
    const REQUEST: [&str; 36] = [
        "po", "w", "i", "oraz", "a", "język", "języku", "polski", "polskim", "polsku", "polskie", "opis", "opisy", "opisz", "tytuł", "tytuły",
        "słowa", "kluczowe", "tagi", "wszystko", "napisz", "pisz", "proszę", "in", "polish", "language", "and", "the", "write", "all",
        "please", "title", "titles", "description", "descriptions", "keywords",
    ];
    note.to_lowercase().split(|c: char| !c.is_alphanumeric()).all(|word| word.is_empty() || REQUEST.contains(&word))
}

/// Small models forget the first letter. Names such as iPhone stay as they are.
fn capitalized(title: &str) -> String {
    let title = title.trim();
    let first = title.split(' ').next().unwrap_or_default();
    let mut letters = title.chars();
    match letters.next() {
        Some(letter) if !first.chars().any(char::is_uppercase) => letter.to_uppercase().chain(letters).collect(),
        _ => title.to_string(),
    }
}

/// Asks for a shorter version of one long sentence, without sending the pictures again.
async fn shorten(ai: &Ai, quality: Quality, text: &str, room: usize) -> (Option<String>, f64) {
    // The AI counts characters poorly, so it gets a lower limit.
    let prompt = format!(
        "Shorten this photo description to one complete sentence of at most {} characters, in the language it is written in. \
         Keep the subject and the action, drop the least important details, add nothing new.\n\n{text}",
        room * 4 / 5
    );
    let question = Question { parts: vec![Part::Text(prompt)], ..Default::default() };
    let (answer, cost) = match ai.ask::<Shorter>(quality, question).await {
        Ok(answer) => answer,
        Err(error) => return (None, error.cost),
    };
    let shorter = Some(answer.description.split_whitespace().collect::<Vec<_>>().join(" "));
    (shorter.filter(|text| !text.is_empty() && text.chars().count() <= room), cost)
}

fn question(file: &MediaFile, preview: &Preview, notes: Notes, editorial: Option<&Editorial>, many: bool) -> Question {
    let mut parts = Vec::new();
    for frame in &preview.frames {
        if file.kind == Kind::Video {
            parts.push(Part::Text(format!("Frame at {:.1} s:", frame.at)));
        }
        parts.push(Part::Jpeg(frame.jpeg.clone()));
    }
    let info = &preview.info;
    let mut text = match file.kind {
        Kind::Photo => "Write the metadata for this photo.".to_string(),
        Kind::Video => format!(
            "Write one set of metadata for this clip, {:.0} s long.",
            info.duration
        ),
    };
    for (about, note) in [("the whole batch", notes.all), (if file.kind == Kind::Photo { "this photo" } else { "this clip" }, notes.file)] {
        if !note.trim().is_empty() {
            text.push_str(&format!("\n\nThe photographer's note about {about}, in any language:\n{}", note.trim()));
        }
    }
    // Without it one clip in a batch sometimes comes back in English although the others follow the note.
    if !(notes.all.trim().is_empty() && notes.file.trim().is_empty()) {
        text.push_str("\n\nIf a note asks for texts in a particular language, write the title, the description and every keyword in that language. Otherwise write them in English.");
    }
    parts.push(Part::Text(text));

    // The part that is the same for every photo or every clip. The place and date can differ, so they come after it.
    let base = format!(
        "{BASE}\nAdobe Stock: {}.\nShutterstock: {}.",
        agency::ADOBE.join("; "),
        agency::shutterstock(file.kind).join("; ")
    );
    let license = editorial.map_or(COMMERCIAL.to_string(), editorial_rules);
    Question { system: vec![base, license], many, parts }
}

/// Placeholder texts for `examples/pipeline.rs`, without asking the AI.
pub fn sample(file: &MediaFile) -> Described {
    let name = file.path.file_stem().unwrap_or_default().to_string_lossy();
    let kind = if file.kind == Kind::Photo { "photo" } else { "clip" };
    let meta = Metadata {
        title: format!("TEST {name}"),
        description: format!("TEST description of the {kind} {name}, written without AI. Do not upload."),
        keywords: ["test", "sample", kind, "trial", "2026"].map(String::from).to_vec(),
    };
    Described { meta: meta.cleaned(), adobe: None, shutterstock: vec![], brands: vec![], person: false, cost: 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ask::claude_request;
    use crate::preview::{Frame, Info};
    use anthropic::transport::mock::MockHttpClient;
    use anthropic::types::messages::Message;

    fn clip() -> (MediaFile, Preview) {
        let file = MediaFile {
            rel: "a.mp4".into(),
            copy: "a.mp4".into(),
            short: None,
            remade: None,
            path: "/x/a.mp4".into(),
            kind: Kind::Video,
            size: 1,
            silent: false,
            fix: None,
        };
        let frame = |at| Frame { at, jpeg: vec![0xff, 0xd8, 0xff] };
        let info = Info { width: 3840, height: 2160, duration: 10.0, fps: 25.0, date: None, ..Info::default() };
        (file, Preview { info, frames: vec![frame(2.5), frame(7.5)], thumb: vec![], left: None })
    }

    #[tokio::test]
    async fn reads_a_structured_answer() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(
            r#"{"language":"English","title":"Calm sea at sunset","description":"Waves roll in.","keywords":["sea","Sea","sunset"],
                "adobe_category":"Landscapes","shutterstock_categories":["nature","Parks/Outdoor"],
                "brands":[" SEKONIC logo on the meter ",""],"person":true}"#,
        ));
        let (file, preview) = clip();
        let got = describe(&Ai::Claude(api.client()), Quality::Fast, &file, &preview, Notes { all: "Bałtyk", file: "" }, None, false).await.unwrap();
        assert_eq!(got.meta.title, "Calm sea at sunset");
        assert_eq!(got.meta.keywords, ["sea", "sunset"]);
        assert_eq!((got.adobe, got.shutterstock), (Some(11), vec!["Nature".to_string()]));
        assert_eq!(got.brands, ["SEKONIC logo on the meter"]);
        assert!(got.person);
    }

    #[test]
    fn titles_start_with_a_capital_letter() {
        assert_eq!(capitalized(" łódka at sea"), "Łódka at sea");
        assert_eq!(capitalized("iPhone on a desk"), "iPhone on a desk");
        assert_eq!(capitalized(""), "");
    }

    #[test]
    fn request_has_images_note_and_effort() {
        let (file, preview) = clip();
        let body = serde_json::to_value(claude_request(Quality::Fast, question(&file, &preview, Notes { all: "Bałtyk", file: "wydmy w Łebie" }, None, true))).unwrap();
        assert_eq!(body["model"], "claude-haiku-5-5");
        assert_eq!(body["output_config"]["effort"], "low");
        let content = body["messages"][0]["content"].as_array().unwrap();
        assert_eq!(content.iter().filter(|b| b["type"] == "image").count(), 2);
        let text = content.last().unwrap()["text"].as_str().unwrap();
        assert!(text.contains("the whole batch, in any language:\nBałtyk") && text.contains("this clip, in any language:\nwydmy w Łebie\n\nIf a note asks"), "{text}");
        assert!(body["system"][0]["cache_control"].is_object() && body["system"][1]["cache_control"].is_null());
    }

    #[tokio::test]
    async fn editorial_leaves_room_for_place_and_date() {
        let editorial = Editorial { dateline: "KRAKOW, POLAND – DECEMBER 23, 2026: ".into() };
        let (file, preview) = clip();
        let body = serde_json::to_value(claude_request(Quality::Fast, question(&file, &preview, Notes::default(), Some(&editorial), false))).unwrap();
        let system = body["system"].to_string();
        assert!(system.contains("KRAKOW, POLAND – DECEMBER 23, 2026.") && !system.contains("commercial use"), "{system}");

        let api = MockHttpClient::new();
        let long = "People walk past market stalls. ".repeat(6);
        api.push_message(Message::mock(format!(
            r#"{{"language":"English","title":"Market","description":"{long}","keywords":["market"],"adobe_category":"","shutterstock_categories":[],"brands":[],"person":false}}"#
        )));
        let got = describe(&Ai::Claude(api.client()), Quality::Fast, &file, &preview, Notes::default(), Some(&editorial), false).await.unwrap();
        let whole = format!("{}{}", editorial.dateline, got.meta.description);
        assert!(whole.chars().count() <= MAX_DESCRIPTION && whole.ends_with('.'), "{whole}");
    }

    #[test]
    fn a_request_for_polish_names_no_place() {
        assert!(["", "Opisy i słowa kluczowe po polsku, proszę.", "in Polish"].into_iter().all(says_nothing));
        assert!(!["Tatry, opisy po polsku", "lato"].into_iter().any(says_nothing));
    }

    #[tokio::test]
    async fn one_long_sentence_is_rewritten_not_cut() {
        let api = MockHttpClient::new();
        let long = format!("An old man sits by the river {}and smiles.", "with a long gray beard ".repeat(9));
        let answer = format!(
            r#"{{"language":"English","title":"Old man","description":"{long}","keywords":["man"],"adobe_category":"","shutterstock_categories":[],"brands":[],"person":false}}"#
        );
        let (file, preview) = clip();
        api.push_message(Message::mock(answer.clone()));
        api.push_message(Message::mock(r#"{"description":"An old man with a gray beard sits by the river."}"#));
        let got = describe(&Ai::Claude(api.client()), Quality::Fast, &file, &preview, Notes::default(), None, false).await.unwrap();
        assert_eq!(got.meta.description, "An old man with a gray beard sits by the river.");

        // Still too long: the user gets the whole text rather than a broken one.
        api.push_message(Message::mock(answer));
        api.push_message(Message::mock(format!(r#"{{"description":"{long}"}}"#)));
        let got = describe(&Ai::Claude(api.client()), Quality::Fast, &file, &preview, Notes::default(), None, false).await.unwrap();
        assert_eq!(got.meta.description, long);
    }

    #[tokio::test]
    async fn incomplete_answer_is_an_error_for_one_file() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(r#"{"language":"English","title":"","description":"x","keywords":[],"adobe_category":"","shutterstock_categories":[],"brands":[],"person":false}"#));
        let (file, preview) = clip();
        let error = describe(&Ai::Claude(api.client()), Quality::Fast, &file, &preview, Notes::default(), None, false).await.unwrap_err();
        assert!(!error.fatal);
    }
}
