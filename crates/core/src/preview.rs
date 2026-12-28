//! Lightweight previews: a photo scaled down to 1024 px, a clip turned into frames.

use crate::check::Problem;
use crate::convert::{self, Fix, Signal};
use crate::fill::Picture;
use crate::focus;
use crate::fragments;
use crate::meta::Metadata;
use crate::scan::{Kind, MediaFile, is_heif, is_other_clip, is_png, is_webp, kind_of};
use crate::tools::{Tools, command, run, run_with_warnings};
use crate::track::Gray;
use crate::trim;
use crate::write::rename;
use base64::{Engine, engine::general_purpose::STANDARD};
use moxcms::ColorProfile;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::fs;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Command;

const PHOTO_SIDE: u32 = 1024;
const FRAME_SIDE: u32 = 768;
const THUMB_SIDE: u32 = 360;
const FRAMES: u32 = 6;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Info {
    pub width: u64,
    pub height: u64,
    pub duration: f64,
    pub fps: f64,
    /// The day it was taken, YYYY-MM-DD, if the file knows it.
    pub date: Option<String>,
    /// Four letters naming the compression of a clip, such as `avc1` or `hvc1`.
    pub codec: String,
    /// Whether a clip has a sound track.
    pub sound: bool,
    /// Color profile of a photo, empty when there is none.
    pub profile: String,
    /// Colors for a printing press.
    pub cmyk: bool,
    /// A PNG with an empty background. Such pictures sell as they are.
    #[serde(default)]
    pub transparent: bool,
    /// Nothing in the picture is sharp.
    pub blurred: bool,
    /// A part of the picture or a moment of the clip cannot be read.
    pub damaged: bool,
    /// What the check before sending found. `None` until the user asks for it.
    #[serde(default)]
    pub problems: Option<Vec<Problem>>,
    /// What agencies need the file converted to.
    pub fix: Option<Fix>,
    /// Texts written into the file earlier, for example in Lightroom.
    pub texts: Option<Metadata>,
}

#[derive(Clone, Debug)]
pub struct Frame {
    /// Second of the clip; zero for a photo.
    pub at: f64,
    pub jpeg: Vec<u8>,
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub info: Info,
    pub frames: Vec<Frame>,
    pub thumb: Vec<u8>,
    /// Set as long as a clip has only its first picture.
    pub left: Option<Left>,
}

/// What `finish` has to know about the picture that is already there.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Left {
    blurred: Option<bool>,
}

/// `work` is an empty working folder used by this file only.
pub fn make(tools: &Tools, file: &MediaFile, work: &Path) -> Result<Preview, String> {
    finish(tools, file, start(tools, file, work)?, work)
}

/// Enough to show the file on the list. For a longer clip it is a single picture, because the others take several times as long.
pub fn start(tools: &Tools, file: &MediaFile, work: &Path) -> Result<Preview, String> {
    let (mut info, before) = read_info(tools, &file.path)?;
    let other = is_other_clip(&file.path);
    if other && let Some(look) = fragments::look(tools, &file.path) {
        // Here an upright clip is still lying on its side.
        if (info.height, info.width) != look.size {
            (info.width, info.height) = look.size;
        }
        (info.codec, info.sound) = (look.codec, look.sound);
    }
    let suspect = other || file.kind == Kind::Video && (info.duration <= 0.0 || fragments::has_fragments(&file.path));
    if suspect && let Some((duration, fps)) = fragments::timing(tools, &file.path) {
        info.duration = duration;
        info.fps = fps;
    }
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    info.transparent = is_png(&file.path) && before.contains(ON_WHITE) && has_empty_background(tools, &file.path);
    info.fix = convert::needed(file, &info);
    let made = match file.kind {
        Kind::Photo => photo(tools, &file.path, &before, work).map(|images| images.with(info)),
        Kind::Video => first(tools, file, info, work),
    };
    let _ = fs::remove_dir_all(work);
    made
}

/// The rest of the pictures that the AI gets.
pub fn finish(tools: &Tools, file: &MediaFile, started: Preview, work: &Path) -> Result<Preview, String> {
    let Preview { info, frames, thumb, left: Some(left) } = started else { return Ok(started) };
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let made = video(tools, file, info, Some((frames, thumb, left.blurred)), work);
    let _ = fs::remove_dir_all(work);
    made
}

/// Also returns the filters, each followed by a comma, that a photo needs to look the way it should.
fn read_info(tools: &Tools, path: &Path) -> Result<(Info, String), String> {
    let args = ["-j", "-api", "StructFormat=JSONQ", "-n", "-ImageWidth", "-ImageHeight", "-Duration", "-VideoFrameRate", "-Orientation", "-CompressorID", "-AudioFormat", "-ICC_Profile:ProfileDescription", "-ICC_Profile:ColorSpaceData", "-InteropIndex", "-Rotation", "-ColorType"];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.extend([&DATES[..], &TITLES, &DESCRIPTIONS, &KEYWORDS].concat().iter().map(|tag| format!("-{tag}")));
    args.push(path.to_string_lossy().into_owned());
    let json = tools.exiftool(&args).map_err(|_| unreadable())?;
    let parsed: serde_json::Value = serde_json::from_str(&json).map_err(|_| unreadable())?;
    let text = |name: &str| parsed[0][name].as_str().unwrap_or_default().trim().to_string();
    let tag = |name: &str| text(name).parse::<f64>().unwrap_or(0.0);
    let first = |names: &[&str]| names.iter().map(|name| text(name)).find(|text| !text.is_empty()).unwrap_or_default();
    let texts = Metadata {
        title: first(&TITLES),
        description: first(&DESCRIPTIONS),
        keywords: KEYWORDS.iter().map(|name| words(&parsed[0][*name])).find(|list| !list.is_empty()).unwrap_or_default(),
    };
    let (mut width, mut height, mut orientation) = (tag("ImageWidth") as u64, tag("ImageHeight") as u64, tag("Orientation") as u64);
    let turned = tag("Rotation") as i64;
    let sideways = match kind_of(path) {
        // FFmpeg turns these photos on its own, in quarters of a circle.
        _ if is_heif(path) => {
            orientation = 1;
            turned % 2 != 0
        }
        // Phones save an upright clip lying on its side, with the angle next to it.
        Some(Kind::Video) => turned % 180 != 0,
        _ => orientation >= 5,
    };
    if sideways {
        (width, height) = (height, width);
    }
    // Cameras set to Adobe RGB leave only this mark.
    let marked = if text("InteropIndex") == "R03" { "Adobe RGB" } else { "" };
    let info = Info {
        width,
        height,
        duration: tag("Duration"),
        fps: tag("VideoFrameRate"),
        date: DATES.iter().find_map(|name| day(parsed[0][*name].as_str()?)),
        codec: text("CompressorID"),
        sound: !parsed[0]["AudioFormat"].is_null(),
        profile: Some(text("ProfileDescription")).filter(|name| !name.is_empty()).unwrap_or(marked.into()),
        cmyk: text("ColorSpaceData") == "CMYK",
        transparent: false,
        blurred: false,
        damaged: false,
        problems: None,
        fix: None,
        // Cameras and drones leave a title or a description of their own, but never keywords.
        texts: Some(texts.cleaned()).filter(|texts| !texts.keywords.is_empty()),
    };
    // Numbers from the PNG format: a list of colors, gray with transparency and RGB with transparency.
    let see_through = is_webp(path) || is_png(path) && [3, 4, 6].contains(&(tag("ColorType") as u64));
    Ok((info, format!("{}{}", if see_through { ON_WHITE } else { "" }, rotation(orientation))))
}

/// Puts a see-through picture on a white background. Without it, whatever was erased would come back.
const ON_WHITE: &str = "format=rgba,split[front][back];[back]drawbox=c=white:t=fill:replace=1[white];[white][front]overlay=format=rgb,";

/// At least 5% of the picture is empty, as Vecteezy wants it. Photos are often saved with a layer of transparency
/// that nothing uses, or with a few soft pixels at the edge.
fn has_empty_background(tools: &Tools, path: &Path) -> bool {
    let mut ffmpeg = open_photo(tools, path);
    ffmpeg.args(["-frames:v", "1", "-vf", "format=rgba,alphaextract,format=gray", "-f", "rawvideo", "-"]);
    let alpha = ffmpeg.output().map(|output| output.stdout).unwrap_or_default();
    alpha.iter().filter(|&&value| value <= 5).count() * 20 >= alpha.len().max(1)
}

/// Local camera time comes first; CreateDate in clips is often in UTC.
const DATES: [&str; 3] = ["DateTimeOriginal", "CreationDate", "CreateDate"];

/// The newer fields come first: programs that write both keep the older ones only for compatibility.
const TITLES: [&str; 3] = ["Title", "ObjectName", "Headline"];
const DESCRIPTIONS: [&str; 3] = ["Description", "Caption-Abstract", "ImageDescription"];
const KEYWORDS: [&str; 3] = ["Subject", "Keywords", "Keyword"];

/// A list, or one text with commas.
fn words(value: &serde_json::Value) -> Vec<String> {
    match value {
        serde_json::Value::Array(list) => list.iter().flat_map(words).collect(),
        serde_json::Value::String(text) => vec![text.clone()],
        _ => vec![],
    }
}

/// `2026:12:23 18:24:32` -> `2026-12-23`; empty dates `0000:00:00` are dropped.
fn day(value: &str) -> Option<String> {
    let mut parts = value.split_whitespace().next()?.split(':');
    let mut number = || parts.next()?.parse::<u32>().ok();
    let (year, month, day) = (number()?, number()?, number()?);
    let valid = year >= 1900 && (1..=12).contains(&month) && (1..=31).contains(&day);
    valid.then(|| format!("{year:04}-{month:02}-{day:02}"))
}

pub(crate) fn unreadable() -> String {
    "This file cannot be read. It may be damaged.".into()
}

/// JPEG files always store colors in the older way, BT.601.
fn fit(side: u32) -> String {
    format!("scale=w='if(gte(iw,ih),min({side},iw),-2)':h='if(gte(iw,ih),-2,min({side},ih))':out_color_matrix=bt601")
}

/// Rotation from the EXIF tag, because FFmpeg does not apply it to every format.
fn rotation(orientation: u64) -> &'static str {
    match orientation {
        2 => "hflip,",
        3 => "hflip,vflip,",
        4 => "vflip,",
        5 => "transpose=0,",
        6 => "transpose=1,",
        7 => "transpose=3,",
        8 => "transpose=2,",
        _ => "",
    }
}

struct Images {
    frames: Vec<Frame>,
    thumb: Vec<u8>,
    blurred: bool,
    damaged: bool,
}

impl Images {
    fn with(self, info: Info) -> Preview {
        let Self { frames, thumb, blurred, damaged } = self;
        Preview { info: Info { blurred, damaged, ..info }, frames, thumb, left: None }
    }
}

fn open_photo(tools: &Tools, path: &Path) -> Command {
    let mut ffmpeg = command(&tools.ffmpeg);
    // pattern_type none: a % in the photo's name is not a frame number.
    ffmpeg.args(["-v", "error", "-y", "-noautorotate", "-f", "image2", "-pattern_type", "none", "-i"]).arg(path);
    ffmpeg
}

/// A HEIF photo consists of many small pictures. FFmpeg puts them together only when it is not asked
/// for anything else, so everything else is done with the result.
fn unpacked<'a>(tools: &Tools, path: &'a Path, work: &Path) -> Result<Cow<'a, Path>, String> {
    if !is_heif(path) {
        return Ok(path.into());
    }
    let whole = work.join("whole.ppm");
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-i"]).arg(path).args(["-frames:v", "1", "-update", "1"]);
    ffmpeg.args(["-sws_flags", EXACT, "-pix_fmt", "rgb48be"]).arg(&whole);
    run(&mut ffmpeg, None, "FFmpeg").map_err(|_| unreadable())?;
    Ok(whole.into())
}

const EXACT: &str = "accurate_rnd+full_chroma_int+full_chroma_inp+bicubic";

/// A command that prints the whole photo in full size, turned the right way up.
pub(crate) fn whole(tools: &Tools, file: &MediaFile, format: &str, work: &Path) -> Result<Command, String> {
    let (_, before) = read_info(tools, &file.path)?;
    let mut ffmpeg = open_photo(tools, &unpacked(tools, &file.path, work)?);
    ffmpeg.args(["-map", "0:v:0", "-frames:v", "1", "-vf"]);
    ffmpeg.arg(format!("{before}scale=flags={EXACT},format={format}"));
    ffmpeg.args(["-f", "image2pipe", "-c:v", "ppm", "-"]);
    Ok(ffmpeg)
}

/// Reads the first lines of a picture from FFmpeg: `P6` or `P5`, the width and height, and the brightest value.
pub(crate) fn ppm_size(picture: &mut impl BufRead) -> Option<(usize, usize)> {
    let mut line = || {
        let mut text = String::new();
        picture.read_line(&mut text).ok().map(|_| text)
    };
    line().filter(|kind| ["P5", "P6"].contains(&kind.trim()))?;
    let size = line()?;
    line()?;
    let (width, height) = size.trim().split_once(' ')?;
    Some((width.parse().ok()?, height.parse().ok()?)).filter(|(width, height)| width * height > 0)
}

/// Color profile of a photo. `None` means ordinary sRGB.
pub(crate) fn profile(tools: &Tools, path: &Path) -> Result<Option<ColorProfile>, String> {
    let args = ["-j", "-b", "-n", "-ICC_Profile", "-InteropIndex", "-ColorPrimaries", "-TransferCharacteristics"];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.push(path.to_string_lossy().into_owned());
    let parsed: serde_json::Value = serde_json::from_str(&tools.exiftool(&args)?).map_err(|_| unreadable())?;
    let tags = &parsed[0];
    if let Some(data) = tags["ICC_Profile"].as_str() {
        let bytes = STANDARD.decode(data.trim_start_matches("base64:")).unwrap_or_default();
        let found = ColorProfile::new_from_slice(&bytes);
        return found.map(Some).map_err(|_| "The color profile of this photo cannot be read. Save it in sRGB in a photo editor.".into());
    }
    if is_heif(path) && [16, 18].map(Some).contains(&tags["TransferCharacteristics"].as_u64()) {
        return Err("HDR photos cannot be converted. Save it as a JPG in a photo editor.".into());
    }
    Ok(match (tags["InteropIndex"].as_str(), tags["ColorPrimaries"].as_u64()) {
        (Some("R03"), _) => Some(ColorProfile::new_adobe_rgb()),
        (_, Some(12)) if is_heif(path) => Some(ColorProfile::new_display_p3()),
        _ => None,
    })
}

fn photo(tools: &Tools, path: &Path, before: &str, work: &Path) -> Result<Images, String> {
    let shown = render(open_photo(tools, &unpacked(tools, path, work)?), before, PHOTO_SIDE, work, true)?;
    let thumb = thumbnail(tools, &shown.jpeg, work)?;
    let frames = vec![Frame { at: 0.0, jpeg: shown.jpeg }];
    Ok(Images { frames, thumb, blurred: shown.blurred == Some(true), damaged: shown.damaged })
}

fn count(duration: f64) -> u32 {
    if duration > 1.0 { FRAMES } else { 1 }
}

/// Middles of equal parts, which avoids the very start and end of the clip.
fn moment(duration: f64, i: u32) -> f64 {
    duration * (f64::from(i) + 0.5) / f64::from(count(duration))
}

/// The picture from the middle, which is also the thumbnail. A clip without one there needs a closer look at once.
fn first(tools: &Tools, file: &MediaFile, info: Info, work: &Path) -> Result<Preview, String> {
    let count = count(info.duration);
    let at = moment(info.duration, count / 2);
    let shown = if count > 1 { frame(tools, &file.path, convert::bright(tools, &file.path), at, FRAME_SIDE, work, true).ok() } else { None };
    let Some(shown) = shown else { return video(tools, file, info, None, work) };
    let thumb = thumbnail(tools, &shown.jpeg, work)?;
    Ok(Preview { info, frames: vec![Frame { at, jpeg: shown.jpeg }], thumb, left: Some(Left { blurred: shown.blurred }) })
}

/// The picture from the middle with its thumbnail, and whether it is blurred.
type Middle = (Vec<Frame>, Vec<u8>, Option<bool>);

fn video(tools: &Tools, file: &MediaFile, mut info: Info, middle: Option<Middle>, work: &Path) -> Result<Preview, String> {
    let made = images(tools, &file.path, info.duration, middle, work)?;
    // The sound can go on after the picture ends, for example in a recording of the screen.
    if made.damaged
        && is_other_clip(&file.path)
        && let Some(end) = trim::cuts(tools, &file.path).ok().and_then(|cuts| cuts.frames.last().copied())
        && end > 0.0
        && end < info.duration - 0.5
    {
        info.duration = end;
        return Ok(images(tools, &file.path, end, None, work)?.with(info));
    }
    Ok(made.with(info))
}

fn images(tools: &Tools, path: &Path, duration: f64, middle: Option<Middle>, work: &Path) -> Result<Images, String> {
    let count = count(duration);
    let hdr = convert::bright(tools, path);
    let known = middle.is_some().then_some(count / 2);
    let (mut frames, thumb, mut blurred) = middle.unwrap_or_default();
    for i in (0..count).filter(|&i| Some(i) != known) {
        // One sharp frame is enough, so the next ones are not measured.
        let measured = blurred != Some(false);
        let at = moment(duration, i);
        if let Ok(shown) = frame(tools, path, hdr, at, FRAME_SIDE, work, measured) {
            frames.push(Frame { at, jpeg: shown.jpeg });
            blurred = shown.blurred.or(blurred);
        }
    }
    frames.sort_by(|a, b| a.at.total_cmp(&b.at));
    // A clip of a few frames can end before the moment that its length points to.
    if frames.is_empty() && let Ok(shown) = frame(tools, path, hdr, 0.0, FRAME_SIDE, work, true) {
        frames.push(Frame { at: 0.0, jpeg: shown.jpeg });
        blurred = shown.blurred;
    }
    let middle = frames.get(frames.len() / 2).ok_or_else(unreadable)?;
    let thumb = if known.is_some() { thumb } else { thumbnail(tools, &middle.jpeg, work)? };
    let damaged = frames.len() < count as usize;
    Ok(Images { frames, thumb, blurred: blurred == Some(true), damaged })
}

/// One frame of a clip as a JPEG, with the longer side of up to `side` pixels.
fn frame(
    tools: &Tools,
    path: &Path,
    hdr: Option<Signal>,
    at: f64,
    side: u32,
    work: &Path,
    measured: bool,
) -> Result<Shown, String> {
    // -ss before -i jumps straight there without decoding everything.
    let from = |jump: f64| {
        let mut ffmpeg = command(&tools.ffmpeg);
        ffmpeg.args(["-v", "error", "-y", "-ss", &format!("{jump:.3}"), "-i"]).arg(absolute(path)?);
        if jump < at {
            ffmpeg.args(["-ss", &format!("{:.3}", at - jump)]);
        }
        let colors = match hdr {
            Some(signal) => format!("{},", convert::darken(&mut ffmpeg, signal, work)?),
            None => String::new(),
        };
        render(ffmpeg, &colors, side, work, measured)
    };
    match from(at) {
        // Files from camcorders have no list of key frames, so the jump can miss the last one before this moment.
        Err(_) if is_other_clip(path) => from((at - 10.0).max(0.0)),
        done => done,
    }
}

/// A copy of a clip for the windows: every format plays there, and with many key frames it jumps to any moment at once.
/// The frames keep their times. `duration` is in seconds.
pub fn playable(tools: &Tools, file: &MediaFile, duration: f64, copy: &Path) -> Result<(), String> {
    let partial = copy.with_extension("part.mp4");
    // The whole copy goes into the memory of the window. Agencies do not take longer clips.
    let side = if duration <= 120.0 { 1920 } else { 960 };
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-i"]).arg(&file.path);
    ffmpeg
        .args(["-map", "0:v:0", "-map", "0:a:0?", "-map_metadata", "-1", "-c:a", "aac", "-ac", "2", "-b:a", "96k"])
        .args(["-fps_mode", "passthrough", "-enc_time_base", "demux", "-vf"])
        .arg(format!("{}:flags=bilinear,format=yuv420p", fit(side)))
        .args(PLAYABLE)
        .args(["-movflags", "+faststart"])
        .arg(&partial);
    run(&mut ffmpeg, None, "FFmpeg")
        .map_err(|_| unreadable())
        .and_then(|_| rename(&partial, copy).map_err(|e| format!("Working folder: {e}")))
}

pub(crate) const PLAYABLE: &[&str] = &["-c:v", "libx264", "-preset", "ultrafast", "-crf", "20", "-g", "10"];

/// All pixels of a photo, turned the right way up.
pub fn pixels(tools: &Tools, file: &MediaFile, work: &Path) -> Result<Picture, String> {
    let output = whole(tools, file, "rgb24", work)?.output().map_err(|e| format!("Could not start FFmpeg: {e}"))?;
    let mut rest = output.stdout.as_slice();
    let (width, height) = ppm_size(&mut rest).ok_or_else(unreadable)?;
    if rest.len() == width * height * 3 { Ok(Picture { width, height, data: rest.to_vec() }) } else { Err(unreadable()) }
}

/// Longer side of the pictures in which the AI looks for brands.
const DETAIL_SIDE: u32 = 1920;
/// The API allows larger sizes only in requests with up to 20 pictures.
const DETAIL_FRAMES: u32 = 20;

/// Pictures for a closer look: frames about every two seconds, or a photo in four overlapping parts.
/// `src/text.ts` estimates the price from the same numbers.
pub fn details(tools: &Tools, file: &MediaFile, work: &Path) -> Result<(f64, Vec<Frame>), String> {
    let (info, before) = read_info(tools, &file.path)?;
    let suspect = is_other_clip(&file.path) || file.kind == Kind::Video && fragments::has_fragments(&file.path);
    let duration = if suspect {
        fragments::timing(tools, &file.path).map_or(info.duration, |(duration, _)| duration)
    } else {
        info.duration
    };
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let source = unpacked(tools, &file.path, work)?;
    let hdr = if file.kind == Kind::Video { convert::bright(tools, &file.path) } else { None };
    let one = |index: u32, count: u32| -> Result<Frame, String> {
        let work = work.join(index.to_string());
        fs::create_dir_all(&work).map_err(|e| format!("Working folder: {e}"))?;
        if file.kind == Kind::Photo {
            let (x, y) = (index % 2, index / 2);
            let part = format!("{}crop=iw*0.55:ih*0.55:iw*0.45*{x}:ih*0.45*{y},", before);
            return Ok(Frame { at: 0.0, jpeg: render(open_photo(tools, &source), &part, DETAIL_SIDE, &work, false)?.jpeg });
        }
        // From the very first frame almost to the very last one.
        let at = (duration - 0.2).max(0.0) * f64::from(index) / f64::from(count - 1);
        Ok(Frame { at, jpeg: frame(tools, &file.path, hdr, at, DETAIL_SIDE, &work, false)?.jpeg })
    };
    let count = if file.kind == Kind::Photo { 4 } else { ((duration / 2.0).ceil() as u32 + 1).clamp(2, DETAIL_FRAMES) };
    // Four at a time: jumping around a 4K clip is slow, but every FFmpeg needs a lot of memory.
    let made = std::thread::scope(|scope| {
        let one = &one;
        let workers: Vec<_> = (0..4)
            .map(|worker| scope.spawn(move || (worker..count).step_by(4).map(|i| one(i, count)).collect::<Vec<_>>()))
            .collect();
        workers.into_iter().flat_map(|worker| worker.join().unwrap_or_default()).collect::<Vec<_>>()
    });
    let _ = fs::remove_dir_all(work);
    let mut frames = made.into_iter().collect::<Result<Vec<_>, _>>()?;
    frames.sort_by(|a, b| a.at.total_cmp(&b.at));
    if frames.len() == count as usize { Ok((duration, frames)) } else { Err(unreadable()) }
}

/// Longer side of the pictures that the user compares.
const CLOSEUP_SIDE: u32 = 2560;

/// A photo, or the middle of a clip, large enough to judge the focus.
pub fn closeup(tools: &Tools, file: &MediaFile, duration: f64, work: &Path) -> Result<Vec<u8>, String> {
    let (_, before) = read_info(tools, &file.path)?;
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let shown = if file.kind == Kind::Photo {
        unpacked(tools, &file.path, work).and_then(|source| render(open_photo(tools, &source), &before, CLOSEUP_SIDE, work, false))
    } else {
        frame(tools, &file.path, convert::bright(tools, &file.path), duration / 2.0, CLOSEUP_SIDE, work, false)
    };
    let _ = fs::remove_dir_all(work);
    Ok(shown?.jpeg)
}

fn thumbnail(tools: &Tools, jpeg: &[u8], work: &Path) -> Result<Vec<u8>, String> {
    let input = work.join("in.jpg");
    fs::write(&input, jpeg).map_err(|e| format!("Working folder: {e}"))?;
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-y", "-i"]).arg(&input);
    render(ffmpeg, "", THUMB_SIDE, work, false).map(|shown| shown.jpeg)
}

/// `before` holds filters to run before scaling, each followed by a comma.
fn absolute(path: &Path) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|_| unreadable())
}

struct Shown {
    jpeg: Vec<u8>,
    /// `None` when it was not measured or there is too little to see.
    blurred: Option<bool>,
    damaged: bool,
}

/// The brightness of a photo, or of the frame of a clip at `at` seconds. `work` is a folder for this file only.
pub(crate) fn gray(tools: &Tools, file: &MediaFile, at: f64, work: &Path) -> Result<Gray, String> {
    let _ = fs::remove_file(work.join("gray.pgm"));
    if file.kind == Kind::Photo {
        let (_, before) = read_info(tools, &file.path)?;
        render(open_photo(tools, &unpacked(tools, &file.path, work)?), &before, THUMB_SIDE, work, true)?;
    } else {
        frame(tools, &file.path, convert::bright(tools, &file.path), at, THUMB_SIDE, work, true)?;
    }
    let bytes = fs::read(work.join("gray.pgm")).map_err(|_| unreadable())?;
    let mut pixels = bytes.as_slice();
    let (width, height) = ppm_size(&mut pixels).ok_or_else(unreadable)?;
    if pixels.len() == width * height { Ok(Gray { width, height, data: pixels.to_vec() }) } else { Err(unreadable()) }
}

fn render(mut ffmpeg: Command, before: &str, side: u32, work: &Path, measured: bool) -> Result<Shown, String> {
    let work = absolute(work)?;
    let (out, gray) = (work.join("out.jpg"), work.join("gray.pgm"));
    let _ = fs::remove_file(&out);
    // map_metadata -1: no GPS or camera data reaches the AI.
    ffmpeg
        .args(["-map", "0:v:0", "-frames:v", "1", "-map_metadata", "-1", "-vf"])
        .arg(format!("{before}{},format=yuvj420p", fit(side)))
        .args(["-q:v", "4", "-update", "1"])
        .arg(&out);
    if measured {
        ffmpeg.args(["-map", "0:v:0", "-frames:v", "1", "-vf"]).arg(format!("{before}{}:flags=area,format=gray", fit(focus::SIDE)));
        ffmpeg.args(["-c:v", "pgm", "-update", "1"]).arg(&gray);
    }
    let (_, warnings) = run_with_warnings(&mut ffmpeg, None, "FFmpeg").map_err(|_| unreadable())?;
    let jpeg = fs::read(&out).ok().filter(|bytes| !bytes.is_empty()).ok_or_else(unreadable)?;
    let blurred = || {
        let file = fs::read(&gray).ok()?;
        let mut pixels = file.as_slice();
        let (width, _) = ppm_size(&mut pixels)?;
        focus::is_blurred(pixels, width)
    };
    // FFmpeg reads a broken JPEG to the end and fills the gaps with gray.
    let damaged = warnings.contains("overread") || warnings.contains("error count");
    Ok(Shown { jpeg, blurred: if measured { blurred() } else { None }, damaged })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_day() {
        assert_eq!(day("2026:12:23 18:24:32+01:00").as_deref(), Some("2026-12-23"));
        assert_eq!(day("0000:00:00 00:00:00"), None);
        assert_eq!(day(""), None);
    }
}
