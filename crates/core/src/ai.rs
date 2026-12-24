//! Describes the previews with Claude, using the user's own API key.

use crate::agency;
use crate::meta::{MAX_DESCRIPTION, Metadata};
use crate::preview::Preview;
use crate::scan::{Kind, MediaFile};
use anthropic::types::messages::{
    Base64ImageSourceMediaType, CacheControl, ContentBlockParam, EffortLevel, ImageBlockParam, MessageCreateParams, MessageParam,
    OutputConfig, StopReason, TextBlockParam, Usage,
};
use anthropic::{ApiErrorKind, CallError, Client};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Fast,
    Precise,
}

impl Quality {
    pub fn model(self) -> &'static str {
        match self {
            Quality::Fast => "claude-haiku-5-5",
            Quality::Precise => "claude-sonnet-5-6",
        }
    }

    /// Dollars per million tokens, prices from December 2026: input, output, and input that the API
    /// puts aside for the next requests or already has from an earlier one.
    fn price(self) -> [f64; 4] {
        match self {
            Quality::Fast => [0.10, 0.50, 0.125, 0.01],
            Quality::Precise => [2.0, 10.0, 2.50, 0.10],
        }
    }

    pub(crate) fn cost(self, usage: &Usage) -> f64 {
        let [input, output, stored, known] = self.price();
        let tokens = |count: Option<i64>| count.unwrap_or(0) as f64;
        (usage.input_tokens as f64 * input
            + usage.output_tokens as f64 * output
            + tokens(usage.cache_creation_input_tokens) * stored
            + tokens(usage.cache_read_input_tokens) * known)
            / 1e6
    }
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct Answer {
    /// Short, specific title in English, at most 60 characters, complete on its own.
    title: String,
    /// Complete factual sentences in English, within the length given in the instructions.
    description: String,
    /// Up to 45 English keywords, most important first.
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
#[derive(Clone, Debug, Serialize)]
pub struct AiError {
    pub message: String,
    pub fatal: bool,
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

Write everything in English.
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

pub fn client(key: &str) -> Result<Client, AiError> {
    // A big folder can run into the limit of requests per minute, which passes after a short wait.
    let client = Client::builder().api_key(key.trim()).max_retries(5).build();
    client.map_err(|_| AiError { message: "The API key has an invalid format.".into(), fatal: true })
}

/// The smallest possible request: checks the key and the account balance.
pub async fn check_key(client: &Client) -> Result<(), AiError> {
    let params = MessageCreateParams::new(Quality::Fast.model(), [MessageParam::user("Reply with: ok")], 256);
    client.messages().create(params).await.map(|_| ()).map_err(explain)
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
    client: &Client,
    quality: Quality,
    file: &MediaFile,
    preview: &Preview,
    notes: Notes<'_>,
    editorial: Option<&Editorial>,
    many: bool,
) -> Result<Described, AiError> {
    let reply = client.messages().parse::<Answer>(request(quality, file, preview, notes, editorial, many)).await.map_err(explain)?;
    let mut cost = quality.cost(&reply.message.usage);

    let one = |message: &str| AiError { message: message.into(), fatal: false };
    if reply.message.stop_reason == Some(StopReason::Refusal) {
        return Err(one("The AI declined to describe this file. Skip it or process it separately."));
    }
    if reply.message.stop_reason != Some(StopReason::EndTurn) {
        return Err(one("The AI answer was cut off. Try again."));
    }
    let answer = reply.parsed_output.map_err(|_| one("The AI answered in the wrong format. Try again."))?;
    let room = editorial.map_or(MAX_DESCRIPTION, Editorial::room);
    let mut meta = Metadata { title: answer.title, description: answer.description, keywords: answer.keywords }
        .cleaned()
        .one_season()
        .without_plurals()
        .shortened(room);
    // The photographer may have named the season or the place in any language.
    if [notes.all, notes.file].concat().trim().is_empty() {
        meta = meta.without_guesses(editorial.is_some_and(|editorial| !editorial.dateline.is_empty()));
    }
    let adobe = agency::adobe_number(&answer.adobe_category);
    let shutterstock = agency::shutterstock_known(&answer.shutterstock_categories, file.kind);
    if meta.missing().is_some() {
        return Err(one("The AI returned incomplete metadata. Try again."));
    }
    if meta.description.chars().count() > room {
        let (shorter, extra) = shorten(client, quality, &meta.description, room).await;
        cost += extra;
        // Without a shorter version the full text stays, and the card shows that it is too long.
        if let Some(description) = shorter {
            meta.description = description;
        }
    }
    let brands = answer.brands.iter().map(|b| b.trim().to_string()).filter(|b| !b.is_empty()).take(5).collect();
    Ok(Described { meta, adobe, shutterstock, brands, person: answer.person, cost })
}

/// Asks for a shorter version of one long sentence, without sending the pictures again.
async fn shorten(client: &Client, quality: Quality, text: &str, room: usize) -> (Option<String>, f64) {
    // The AI counts characters poorly, so it gets a lower limit.
    let prompt = format!(
        "Shorten this photo description to one complete sentence of at most {} characters. \
         Keep the subject and the action, drop the least important details, add nothing new.\n\n{text}",
        room * 4 / 5
    );
    let params = MessageCreateParams::new(quality.model(), [MessageParam::user(prompt)], 4000)
        .output_config(OutputConfig::new().effort(EffortLevel::Low));
    let Ok(reply) = client.messages().parse::<Shorter>(params).await else { return (None, 0.0) };
    let cost = quality.cost(&reply.message.usage);
    let shorter = reply.parsed_output.ok().map(|answer| answer.description.split_whitespace().collect::<Vec<_>>().join(" "));
    (shorter.filter(|text| !text.is_empty() && text.chars().count() <= room), cost)
}

fn request(
    quality: Quality,
    file: &MediaFile,
    preview: &Preview,
    notes: Notes,
    editorial: Option<&Editorial>,
    many: bool,
) -> MessageCreateParams {
    let mut content: Vec<ContentBlockParam> = Vec::new();
    for frame in &preview.frames {
        if file.kind == Kind::Video {
            content.push(ContentBlockParam::text(format!("Frame at {:.1} s:", frame.at)));
        }
        content.push(ImageBlockParam::from_bytes(frame.jpeg.clone(), Base64ImageSourceMediaType::Jpeg).into());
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
            text.push_str(&format!("\n\nThe photographer's note about {about}, possibly in Polish:\n{}", note.trim()));
        }
    }
    content.push(ContentBlockParam::text(text));

    // The part that is the same for every photo or every clip. The place and date can differ, so they come after it.
    let mut base = TextBlockParam::new(format!(
        "{BASE}\nAdobe Stock: {}.\nShutterstock: {}.",
        agency::ADOBE.join("; "),
        agency::shutterstock(file.kind).join("; ")
    ));
    if many {
        base = base.cache_control(CacheControl::ephemeral());
    }
    let license = TextBlockParam::new(editorial.map_or(COMMERCIAL.to_string(), editorial_rules));
    MessageCreateParams::new(quality.model(), [MessageParam::user(content)], 8000)
        .system([base, license])
        .output_config(OutputConfig::new().effort(EffortLevel::Low))
}

pub(crate) fn explain(error: CallError) -> AiError {
    let (message, fatal) = match &error {
        CallError::Api(api) => match api.kind() {
            ApiErrorKind::Authentication => ("The API key is invalid or has been deleted.".into(), true),
            ApiErrorKind::PaymentRequired => (NO_FUNDS.into(), true),
            ApiErrorKind::PermissionDenied => ("This API key has no access to the selected model.".into(), true),
            // A spending limit comes as a bad request or, for the limit of the whole account, as too many requests.
            ApiErrorKind::BadRequest | ApiErrorKind::RateLimit if api.to_string().contains("API usage limits") => {
                (SPENDING_LIMIT.into(), true)
            }
            ApiErrorKind::RateLimit => ("Too many requests at once. Wait a minute and try again.".into(), false),
            // The API also reports missing credit as an ordinary bad request.
            ApiErrorKind::BadRequest if api.to_string().contains("credit balance") => (NO_FUNDS.into(), true),
            ApiErrorKind::Overloaded | ApiErrorKind::ServiceUnavailable => {
                ("The AI service is busy. Try again in a few minutes.".into(), false)
            }
            _ => (format!("The AI service reported an error: {api}"), false),
        },
        CallError::Timeout(_) => ("The AI did not answer in time. Try again.".into(), false),
        CallError::Connection(_) => ("Cannot reach the AI service. Check your internet connection.".into(), true),
        other => (format!("AI connection error: {other}"), false),
    };
    AiError { message, fatal }
}

const NO_FUNDS: &str = "Your API account is out of credit. Add credit in the Claude Console.";
const SPENDING_LIMIT: &str = "This API key has reached its spending limit. You can change the limit in the Claude Console.";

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
    use crate::preview::{Frame, Info};
    use anthropic::transport::mock::MockHttpClient;
    use anthropic::types::messages::Message;

    fn clip() -> (MediaFile, Preview) {
        let file = MediaFile {
            rel: "a.mp4".into(),
            copy: "a.mp4".into(),
            short: None,
            jpg: None,
            path: "/x/a.mp4".into(),
            kind: Kind::Video,
            size: 1,
            silent: false,
            fix: None,
        };
        let frame = |at| Frame { at, jpeg: vec![0xff, 0xd8, 0xff] };
        let info = Info { width: 3840, height: 2160, duration: 10.0, fps: 25.0, date: None, ..Info::default() };
        (file, Preview { info, frames: vec![frame(2.5), frame(7.5)], thumb: vec![] })
    }

    #[tokio::test]
    async fn reads_a_structured_answer() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(
            r#"{"title":"Calm sea at sunset","description":"Waves roll in.","keywords":["sea","Sea","sunset"],
                "adobe_category":"Landscapes","shutterstock_categories":["nature","Parks/Outdoor"],
                "brands":[" SEKONIC logo on the meter ",""],"person":true}"#,
        ));
        let (file, preview) = clip();
        let got = describe(&api.client(), Quality::Fast, &file, &preview, Notes { all: "Bałtyk", file: "" }, None, false).await.unwrap();
        assert_eq!(got.meta.title, "Calm sea at sunset");
        assert_eq!(got.meta.keywords, ["sea", "sunset"]);
        assert_eq!((got.adobe, got.shutterstock), (Some(11), vec!["Nature".to_string()]));
        assert_eq!(got.brands, ["SEKONIC logo on the meter"]);
        assert!(got.person);
    }

    #[test]
    fn request_has_images_note_and_effort() {
        let (file, preview) = clip();
        let body = serde_json::to_value(request(Quality::Fast, &file, &preview, Notes { all: "Bałtyk", file: "wydmy w Łebie" }, None, true)).unwrap();
        assert_eq!(body["model"], "claude-haiku-5-5");
        assert_eq!(body["output_config"]["effort"], "low");
        let content = body["messages"][0]["content"].as_array().unwrap();
        assert_eq!(content.iter().filter(|b| b["type"] == "image").count(), 2);
        let text = content.last().unwrap()["text"].as_str().unwrap();
        assert!(text.contains("the whole batch, possibly in Polish:\nBałtyk") && text.ends_with("this clip, possibly in Polish:\nwydmy w Łebie"), "{text}");
        assert!(body["system"][0]["cache_control"].is_object() && body["system"][1]["cache_control"].is_null());
    }

    #[tokio::test]
    async fn editorial_leaves_room_for_place_and_date() {
        let editorial = Editorial { dateline: "KRAKOW, POLAND – DECEMBER 23, 2026: ".into() };
        let (file, preview) = clip();
        let body = serde_json::to_value(request(Quality::Fast, &file, &preview, Notes::default(), Some(&editorial), false)).unwrap();
        let system = body["system"].to_string();
        assert!(system.contains("KRAKOW, POLAND – DECEMBER 23, 2026.") && !system.contains("commercial use"), "{system}");

        let api = MockHttpClient::new();
        let long = "People walk past market stalls. ".repeat(6);
        api.push_message(Message::mock(format!(
            r#"{{"title":"Market","description":"{long}","keywords":["market"],"adobe_category":"","shutterstock_categories":[],"brands":[],"person":false}}"#
        )));
        let got = describe(&api.client(), Quality::Fast, &file, &preview, Notes::default(), Some(&editorial), false).await.unwrap();
        let whole = format!("{}{}", editorial.dateline, got.meta.description);
        assert!(whole.chars().count() <= MAX_DESCRIPTION && whole.ends_with('.'), "{whole}");
    }

    #[tokio::test]
    async fn one_long_sentence_is_rewritten_not_cut() {
        let api = MockHttpClient::new();
        let long = format!("An old man sits by the river {}and smiles.", "with a long gray beard ".repeat(9));
        let answer = format!(
            r#"{{"title":"Old man","description":"{long}","keywords":["man"],"adobe_category":"","shutterstock_categories":[],"brands":[],"person":false}}"#
        );
        let (file, preview) = clip();
        api.push_message(Message::mock(answer.clone()));
        api.push_message(Message::mock(r#"{"description":"An old man with a gray beard sits by the river."}"#));
        let got = describe(&api.client(), Quality::Fast, &file, &preview, Notes::default(), None, false).await.unwrap();
        assert_eq!(got.meta.description, "An old man with a gray beard sits by the river.");

        // Still too long: the user gets the whole text rather than a broken one.
        api.push_message(Message::mock(answer));
        api.push_message(Message::mock(format!(r#"{{"description":"{long}"}}"#)));
        let got = describe(&api.client(), Quality::Fast, &file, &preview, Notes::default(), None, false).await.unwrap();
        assert_eq!(got.meta.description, long);
    }

    #[tokio::test]
    async fn a_reached_spending_limit_stops_the_work() {
        let limits = [
            (400, "invalid_request_error", "You have reached your specified workspace API usage limits. You will regain access on 2027-01-01 at 00:00 UTC."),
            (429, "rate_limit_error", "You have reached your API usage limits: your organization has crossed its monthly API usage threshold."),
        ];
        for (status, kind, message) in limits {
            let api = MockHttpClient::new();
            // The answer to a rate limit is repeated for every retry.
            for _ in 0..3 {
                api.push_json(status, serde_json::json!({"type": "error", "error": {"type": kind, "message": message}}));
            }
            let error = check_key(&api.client()).await.unwrap_err();
            assert!(error.fatal && error.message == SPENDING_LIMIT, "{}", error.message);
        }
    }

    #[tokio::test]
    async fn incomplete_answer_is_an_error_for_one_file() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(r#"{"title":"","description":"x","keywords":[],"adobe_category":"","shutterstock_categories":[],"brands":[],"person":false}"#));
        let (file, preview) = clip();
        let error = describe(&api.client(), Quality::Fast, &file, &preview, Notes::default(), None, false).await.unwrap_err();
        assert!(!error.fatal);
    }

    /// Connects to the real API, so it runs only on request (`--ignored`).
    #[tokio::test]
    #[ignore]
    async fn bad_key_is_explained() {
        let error = check_key(&client("sk-ant-not-real").unwrap()).await.unwrap_err();
        assert!(error.fatal);
        assert_eq!(error.message, "The API key is invalid or has been deleted.");
    }
}
