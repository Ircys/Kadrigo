//! Lightweight previews: a photo scaled down to 1024 px, a clip turned into frames.

use crate::fill::Picture;
use crate::fragments;
use crate::meta::Metadata;
use crate::scan::{Kind, MediaFile};
use crate::tools::{Tools, command, run};
use crate::write::rename;
use serde::Serialize;
use std::fs;
use std::path::Path;

const PHOTO_SIDE: u32 = 1024;
const FRAME_SIDE: u32 = 768;
const THUMB_SIDE: u32 = 360;
const FRAMES: u32 = 6;

#[derive(Clone, Debug, Default, Serialize)]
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
}

/// `work` is an empty working folder used by this file only.
pub fn make(tools: &Tools, file: &MediaFile, work: &Path) -> Result<Preview, String> {
    let (mut info, orientation) = read_info(tools, &file.path)?;
    let suspect = file.kind == Kind::Video && (info.duration <= 0.0 || fragments::has_fragments(&file.path));
    if suspect && let Some((duration, fps)) = fragments::timing(tools, &file.path) {
        info.duration = duration;
        info.fps = fps;
    }
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let result = match file.kind {
        Kind::Photo => photo(tools, &file.path, orientation, work),
        Kind::Video => video(tools, &file.path, info.duration, work),
    };
    let _ = fs::remove_dir_all(work);
    let (frames, thumb) = result?;
    Ok(Preview { info, frames, thumb })
}

fn read_info(tools: &Tools, path: &Path) -> Result<(Info, u64), String> {
    let args = ["-j", "-n", "-ImageWidth", "-ImageHeight", "-Duration", "-VideoFrameRate", "-Orientation", "-CompressorID", "-AudioFormat", "-ICC_Profile:ProfileDescription"];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.extend([&DATES[..], &TITLES, &DESCRIPTIONS, &KEYWORDS].concat().iter().map(|tag| format!("-{tag}")));
    args.push(path.to_string_lossy().into_owned());
    let json = tools.exiftool(&args).map_err(|_| unreadable())?;
    let parsed: serde_json::Value = serde_json::from_str(&json).map_err(|_| unreadable())?;
    let tag = |name: &str| parsed[0][name].as_f64().unwrap_or(0.0);
    let text = |name: &str| parsed[0][name].as_str().unwrap_or_default().trim().to_string();
    let first = |names: &[&str]| names.iter().map(|name| text(name)).find(|text| !text.is_empty()).unwrap_or_default();
    let texts = Metadata {
        title: first(&TITLES),
        description: first(&DESCRIPTIONS),
        keywords: KEYWORDS.iter().map(|name| words(&parsed[0][*name])).find(|list| !list.is_empty()).unwrap_or_default(),
    };
    let info = Info {
        width: tag("ImageWidth") as u64,
        height: tag("ImageHeight") as u64,
        duration: tag("Duration"),
        fps: tag("VideoFrameRate"),
        date: DATES.iter().find_map(|name| day(parsed[0][*name].as_str()?)),
        codec: text("CompressorID"),
        sound: !parsed[0]["AudioFormat"].is_null(),
        profile: text("ProfileDescription"),
        // Cameras and drones leave a title or a description of their own, but never keywords.
        texts: Some(texts.cleaned()).filter(|texts| !texts.keywords.is_empty()),
    };
    Ok((info, tag("Orientation") as u64))
}

/// Local camera time comes first; CreateDate in clips is often in UTC.
const DATES: [&str; 3] = ["DateTimeOriginal", "CreationDate", "CreateDate"];

/// The newer fields come first: programs that write both keep the older ones only for compatibility.
const TITLES: [&str; 3] = ["Title", "ObjectName", "Headline"];
const DESCRIPTIONS: [&str; 3] = ["Description", "Caption-Abstract", "ImageDescription"];
const KEYWORDS: [&str; 3] = ["Subject", "Keywords", "Keyword"];

/// A list, or one text with commas. A keyword made of digits comes as a number.
fn words(value: &serde_json::Value) -> Vec<String> {
    match value {
        serde_json::Value::Array(list) => list.iter().flat_map(words).collect(),
        serde_json::Value::String(text) => vec![text.clone()],
        serde_json::Value::Number(number) => vec![number.to_string()],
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

fn unreadable() -> String {
    "This file cannot be read. It may be damaged.".into()
}

fn fit(side: u32) -> String {
    format!("scale=w='if(gte(iw,ih),min({side},iw),-2)':h='if(gte(iw,ih),-2,min({side},ih))'")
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

type Images = (Vec<Frame>, Vec<u8>);

fn open_photo(tools: &Tools, path: &Path) -> std::process::Command {
    let mut ffmpeg = command(&tools.ffmpeg);
    // pattern_type none: a % in the photo's name is not a frame number.
    ffmpeg.args(["-v", "error", "-y", "-noautorotate", "-f", "image2", "-pattern_type", "none", "-i"]).arg(path);
    ffmpeg
}

fn photo(tools: &Tools, path: &Path, orientation: u64, work: &Path) -> Result<Images, String> {
    let jpeg = render(open_photo(tools, path), rotation(orientation), PHOTO_SIDE, work)?;
    let thumb = thumbnail(tools, &jpeg, work)?;
    Ok((vec![Frame { at: 0.0, jpeg }], thumb))
}

fn video(tools: &Tools, path: &Path, duration: f64, work: &Path) -> Result<Images, String> {
    let count = if duration > 1.0 { FRAMES } else { 1 };
    let mut frames = Vec::new();
    for i in 0..count {
        // Middles of equal parts, which avoids the very start and end of the clip.
        let at = duration * (f64::from(i) + 0.5) / f64::from(count);
        if let Ok(jpeg) = frame(tools, path, at, FRAME_SIDE, work) {
            frames.push(Frame { at, jpeg });
        }
    }
    let middle = frames.get(frames.len() / 2).ok_or_else(unreadable)?;
    let thumb = thumbnail(tools, &middle.jpeg, work)?;
    Ok((frames, thumb))
}

/// One frame of a clip as a JPEG, with the longer side of up to `side` pixels.
fn frame(tools: &Tools, path: &Path, at: f64, side: u32, work: &Path) -> Result<Vec<u8>, String> {
    let mut ffmpeg = command(&tools.ffmpeg);
    // -ss before -i jumps straight there without decoding everything.
    ffmpeg.args(["-v", "error", "-y", "-ss", &format!("{at:.3}"), "-i"]).arg(path);
    render(ffmpeg, "", side, work)
}

/// A small copy of a clip for the trim window: every format plays there, and with many
/// key frames it jumps to any moment at once. The frames keep their times.
pub fn playable(tools: &Tools, file: &MediaFile, copy: &Path) -> Result<(), String> {
    let partial = copy.with_extension("part.mp4");
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-skip_loop_filter", "all", "-i"]).arg(&file.path);
    ffmpeg
        .args(["-map", "0:v:0", "-map", "0:a:0?", "-map_metadata", "-1", "-c:a", "aac", "-ac", "2", "-b:a", "96k"])
        .args(["-fps_mode", "passthrough", "-enc_time_base", "demux", "-vf"])
        .arg(format!("{}:flags=fast_bilinear,format=yuv420p", fit(PLAYABLE_SIDE)))
        .args(PLAYABLE)
        .args(["-movflags", "+faststart"])
        .arg(&partial);
    run(&mut ffmpeg, None, "FFmpeg")
        .map_err(|_| unreadable())
        .and_then(|_| rename(&partial, copy).map_err(|e| format!("Working folder: {e}")))
}

const PLAYABLE_SIDE: u32 = 960;
pub(crate) const PLAYABLE: &[&str] = &["-c:v", "libx264", "-preset", "ultrafast", "-crf", "26", "-g", "10"];

/// All pixels of a photo, turned the right way up.
pub fn pixels(tools: &Tools, file: &MediaFile, work: &Path) -> Result<Picture, String> {
    let (info, orientation) = read_info(tools, &file.path)?;
    let out = work.join("pixels.raw");
    let mut ffmpeg = open_photo(tools, &file.path);
    ffmpeg.args(["-map", "0:v:0", "-frames:v", "1", "-vf"]);
    ffmpeg.arg(format!("{}scale=flags=accurate_rnd+full_chroma_int+full_chroma_inp+bicubic,format=rgb24", rotation(orientation)));
    ffmpeg.args(["-f", "rawvideo"]).arg(&out);
    run(&mut ffmpeg, None, "FFmpeg").map_err(|_| unreadable())?;
    let data = fs::read(&out).map_err(|_| unreadable())?;
    let (mut width, mut height) = (info.width as usize, info.height as usize);
    if orientation >= 5 {
        (width, height) = (height, width);
    }
    if data.is_empty() || data.len() != width * height * 3 { Err(unreadable()) } else { Ok(Picture { width, height, data }) }
}

/// Longer side of the pictures in which the AI looks for brands.
const DETAIL_SIDE: u32 = 1920;
/// The API allows larger sizes only in requests with up to 20 pictures.
const DETAIL_FRAMES: u32 = 20;

/// Pictures for a closer look: frames about every two seconds, or a photo in four overlapping parts.
/// `src/text.ts` estimates the price from the same numbers.
pub fn details(tools: &Tools, file: &MediaFile, work: &Path) -> Result<(f64, Vec<Frame>), String> {
    let (info, orientation) = read_info(tools, &file.path)?;
    let duration = if file.kind == Kind::Video && fragments::has_fragments(&file.path) {
        fragments::timing(tools, &file.path).map_or(info.duration, |(duration, _)| duration)
    } else {
        info.duration
    };
    let one = |index: u32, count: u32| -> Result<Frame, String> {
        let work = work.join(index.to_string());
        fs::create_dir_all(&work).map_err(|e| format!("Working folder: {e}"))?;
        if file.kind == Kind::Photo {
            let (x, y) = (index % 2, index / 2);
            let part = format!("{}crop=iw*0.55:ih*0.55:iw*0.45*{x}:ih*0.45*{y},", rotation(orientation));
            return Ok(Frame { at: 0.0, jpeg: render(open_photo(tools, &file.path), &part, DETAIL_SIDE, &work)? });
        }
        // From the very first frame almost to the very last one.
        let at = (duration - 0.2).max(0.0) * f64::from(index) / f64::from(count - 1);
        Ok(Frame { at, jpeg: frame(tools, &file.path, at, DETAIL_SIDE, &work)? })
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

fn thumbnail(tools: &Tools, jpeg: &[u8], work: &Path) -> Result<Vec<u8>, String> {
    let input = work.join("in.jpg");
    fs::write(&input, jpeg).map_err(|e| format!("Working folder: {e}"))?;
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-y", "-i"]).arg(&input);
    render(ffmpeg, "", THUMB_SIDE, work)
}

/// `before` holds filters to run before scaling, each followed by a comma.
fn render(mut ffmpeg: std::process::Command, before: &str, side: u32, work: &Path) -> Result<Vec<u8>, String> {
    let out = work.join("out.jpg");
    let _ = fs::remove_file(&out);
    // map_metadata -1: no GPS or camera data reaches the AI.
    ffmpeg
        .args(["-map", "0:v:0", "-frames:v", "1", "-map_metadata", "-1", "-vf"])
        .arg(format!("{before}{},format=yuvj420p", fit(side)))
        .args(["-q:v", "4", "-update", "1"])
        .arg(&out);
    run(&mut ffmpeg, None, "FFmpeg").map_err(|_| unreadable())?;
    let bytes = fs::read(&out).map_err(|_| unreadable())?;
    if bytes.is_empty() { Err(unreadable()) } else { Ok(bytes) }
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
