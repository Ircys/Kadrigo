//! A closer look for brands: more frames and more detail than in `ai::describe`, for a higher price.

use crate::ai::{AiError, Quality, explain};
use crate::preview::Frame;
use crate::scan::Kind;
use anthropic::Client;
use anthropic::types::messages::{
    Base64ImageSourceMediaType, ContentBlockParam, EffortLevel, ImageBlockParam, MessageCreateParams, MessageParam,
    OutputConfig, StopReason,
};
use serde::{Deserialize, Serialize};

/// Agencies do not take shorter clips.
const SHORTEST_CLIP: f64 = 5.0;

/// The outcome that stays with the file. The brands themselves are kept next to its texts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Check {
    /// The longest part of a clip without brands, in seconds.
    pub clean: Option<(f64, f64)>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Checked {
    pub brands: Vec<String>,
    pub check: Check,
    /// Price of the request in dollars.
    pub cost: f64,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct Answer {
    /// Empty when nothing is visible.
    brands: Vec<Mark>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct Mark {
    /// 2 to 8 words: what it is and where.
    what: String,
    /// Numbers of all the pictures where it is visible.
    pictures: Vec<usize>,
}

const RULES: &str = "You check stock photos and clips before they are sold for commercial use. \
Agencies reject files with visible trademarks. Go through every picture from corner to corner, also the background, \
and list each brand name, logo, model name, license plate you can read, sign, banner or label with readable text, and artwork. \
Include small, blurred and partly covered ones when it is clear that they are a logo or a sign, for example a gas station sign \
in the distance. Leave out plain numbers, generic labels such as POWER or EXIT, and flags. \
Leave out signs, plates, posters, papers and stickers on which you can make out neither a logo nor a word: \
an agency reviewer could not read them either, and a false alarm makes the photographer throw away a good shot. \
Do not guess a brand from the shape of a product. \
List at most 8, the most recognizable first. Describe each one once, in English, in 2 to 8 words saying what it is and where. \
Then follow it through the other pictures, forward and back: the camera moves, so it is often there already before it can be read, \
only smaller or at the edge. Give the numbers of all the pictures where any part of it is visible, even when it cannot be read there.";

pub async fn check(
    client: &Client,
    quality: Quality,
    kind: Kind,
    duration: f64,
    pictures: &[Frame],
) -> Result<Checked, AiError> {
    let reply = client.messages().parse::<Answer>(request(quality, kind, pictures)).await.map_err(explain)?;
    let cost = quality.cost(&reply.message.usage);
    let one = |message: &str| AiError { message: message.into(), fatal: false };
    if reply.message.stop_reason != Some(StopReason::EndTurn) {
        return Err(one("The AI did not finish checking this file. Try again."));
    }
    let answer = reply.parsed_output.map_err(|_| one("The AI answered in the wrong format. Try again."))?;
    let marks: Vec<Mark> = answer.brands.into_iter().filter(|mark| !mark.what.trim().is_empty()).collect();
    if kind == Kind::Photo {
        let brands = marks.iter().map(|mark| mark.what.trim().to_string()).collect();
        return Ok(Checked { brands, check: Check::default(), cost });
    }
    let times: Vec<f64> = pictures.iter().map(|picture| picture.at).collect();
    let brands = marks.iter().map(|mark| with_time(mark, &times)).collect();
    Ok(Checked { brands, check: Check { clean: clean_part(&marks, &times, duration) }, cost })
}

fn request(quality: Quality, kind: Kind, pictures: &[Frame]) -> MessageCreateParams {
    let mut content: Vec<ContentBlockParam> = Vec::new();
    for (i, picture) in pictures.iter().enumerate() {
        content.push(ContentBlockParam::text(format!("Picture {}:", i + 1)));
        content.push(ImageBlockParam::from_bytes(picture.jpeg.clone(), Base64ImageSourceMediaType::Jpeg).into());
    }
    content.push(ContentBlockParam::text(match kind {
        Kind::Photo => "These are four overlapping parts of one photo. List what you found.",
        Kind::Video => "These are frames of one clip in chronological order. List what you found.",
    }));
    MessageCreateParams::new(quality.model(), [MessageParam::user(content)], 8000)
        .system(RULES)
        .output_config(OutputConfig::new().effort(EffortLevel::Low))
}

/// `SEA ONE banner on the building (0:02 to 0:36)`
fn with_time(mark: &Mark, times: &[f64]) -> String {
    let clock = |seconds: f64| format!("{}:{:02}", seconds as u64 / 60, seconds as u64 % 60);
    let seen: Vec<f64> = mark.pictures.iter().filter_map(|&number| times.get(number.checked_sub(1)?).copied()).collect();
    let (from, to) = seen.iter().fold((f64::MAX, f64::MIN), |(from, to), &at| (from.min(at), to.max(at)));
    let what = mark.what.trim();
    if seen.is_empty() {
        what.to_string()
    } else if clock(from) == clock(to) {
        format!("{what} ({})", clock(from))
    } else {
        format!("{what} ({} to {})", clock(from), clock(to))
    }
}

/// The longest run of frames without brands. It never reaches past a clean frame,
/// because nobody looked at what happens between that frame and the next one.
fn clean_part(marks: &[Mark], times: &[f64], duration: f64) -> Option<(f64, f64)> {
    // A brand without frame numbers could be anywhere.
    if marks.is_empty() || marks.iter().any(|mark| mark.pictures.is_empty()) {
        return None;
    }
    // What the AI saw in pictures 2 and 5 was most likely there in 3 and 4 as well.
    let covers = |mark: &Mark, number| (mark.pictures.iter().min()..=mark.pictures.iter().max()).contains(&Some(&number));
    let clean = |i: usize| !marks.iter().any(|mark| covers(mark, i + 1));
    let mut best: Option<(f64, f64)> = None;
    let mut from = None;
    for i in 0..=times.len() {
        if i < times.len() && clean(i) {
            from.get_or_insert(i);
        } else if let Some(first) = from.take() {
            let start = if first == 0 { 0.0 } else { times[first] };
            let end = if i == times.len() { duration } else { times[i - 1] };
            if end - start >= SHORTEST_CLIP && best.is_none_or(|(a, b)| end - start > b - a) {
                best = Some((start, end));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use anthropic::transport::mock::MockHttpClient;
    use anthropic::types::messages::Message;

    fn pictures(count: usize, step: f64) -> Vec<Frame> {
        (0..count).map(|i| Frame { at: i as f64 * step, jpeg: vec![0xff, 0xd8, 0xff] }).collect()
    }

    fn mark(pictures: &[usize]) -> Mark {
        Mark { what: "sign".into(), pictures: pictures.to_vec() }
    }

    #[tokio::test]
    async fn suggests_the_part_without_brands() {
        let api = MockHttpClient::new();
        api.push_message(Message::mock(
            r#"{"brands":[{"what":"SEA ONE banner on the building","pictures":[2,3,4]},{"what":"gas station sign","pictures":[1]}]}"#,
        ));
        let got = check(&api.client(), Quality::Precise, Kind::Video, 24.8, &pictures(9, 3.0)).await.unwrap();
        assert_eq!(got.brands, ["SEA ONE banner on the building (0:03 to 0:09)", "gas station sign (0:00)"]);
        assert_eq!(got.check.clean, Some((12.0, 24.8)));
    }

    #[test]
    fn clean_part_is_the_longest_and_long_enough() {
        let times: Vec<f64> = (0..10).map(|i| f64::from(i) * 2.0).collect();
        assert_eq!(clean_part(&[mark(&[5])], &times, 18.1), Some((10.0, 18.1)));
        assert_eq!(clean_part(&[mark(&[9, 10])], &times, 18.1), Some((0.0, 14.0)));
        assert_eq!(clean_part(&[mark(&[3]), mark(&[6]), mark(&[9])], &times, 18.1), None, "too short");
        assert_eq!(clean_part(&[mark(&[8, 2])], &times, 18.1), None, "there the whole time");
        assert_eq!(clean_part(&[], &times, 18.1), None);
        assert_eq!(clean_part(&[mark(&[])], &times, 18.1), None);
    }

    #[test]
    fn pictures_are_numbered() {
        let body = serde_json::to_value(request(Quality::Fast, Kind::Video, &pictures(3, 1.0))).unwrap();
        let content = body["messages"][0]["content"].as_array().unwrap();
        assert_eq!((content.len(), content[4]["text"].as_str()), (7, Some("Picture 3:")));
    }
}
