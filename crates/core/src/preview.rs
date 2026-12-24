//! Lightweight previews: a photo scaled down to 1024 px, a clip turned into frames.

use crate::fragments;
use crate::scan::{Kind, MediaFile};
use crate::tools::{Tools, command, run};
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
    let args = ["-j", "-n", "-ImageWidth", "-ImageHeight", "-Duration", "-VideoFrameRate", "-Orientation"];
    let mut args: Vec<String> = args.map(String::from).to_vec();
    args.extend(DATES.map(|tag| format!("-{tag}")));
    args.push(path.to_string_lossy().into_owned());
    let json = tools.exiftool(&args).map_err(|_| unreadable())?;
    let parsed: serde_json::Value = serde_json::from_str(&json).map_err(|_| unreadable())?;
    let tag = |name: &str| parsed[0][name].as_f64().unwrap_or(0.0);
    let info = Info {
        width: tag("ImageWidth") as u64,
        height: tag("ImageHeight") as u64,
        duration: tag("Duration"),
        fps: tag("VideoFrameRate"),
        date: DATES.iter().find_map(|name| day(parsed[0][*name].as_str()?)),
    };
    Ok((info, tag("Orientation") as u64))
}

/// Local camera time comes first; CreateDate in clips is often in UTC.
const DATES: [&str; 3] = ["DateTimeOriginal", "CreationDate", "CreateDate"];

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

fn photo(tools: &Tools, path: &Path, orientation: u64, work: &Path) -> Result<Images, String> {
    let mut ffmpeg = command(&tools.ffmpeg);
    // pattern_type none: a % in the photo's name is not a frame number.
    ffmpeg
        .args(["-v", "error", "-y", "-noautorotate", "-f", "image2", "-pattern_type", "none", "-i"])
        .arg(path);
    let jpeg = render(ffmpeg, rotation(orientation), PHOTO_SIDE, work)?;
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

/// The frame shown at the given second, for choosing where to cut.
pub fn still(tools: &Tools, file: &MediaFile, at: f64, work: &Path) -> Result<Vec<u8>, String> {
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let jpeg = frame(tools, &file.path, at, FRAME_SIDE, work);
    let _ = fs::remove_dir_all(work);
    jpeg
}

fn thumbnail(tools: &Tools, jpeg: &[u8], work: &Path) -> Result<Vec<u8>, String> {
    let input = work.join("in.jpg");
    fs::write(&input, jpeg).map_err(|e| format!("Working folder: {e}"))?;
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-y", "-i"]).arg(&input);
    render(ffmpeg, "", THUMB_SIDE, work)
}

fn render(mut ffmpeg: std::process::Command, rotate: &str, side: u32, work: &Path) -> Result<Vec<u8>, String> {
    let out = work.join("out.jpg");
    let _ = fs::remove_file(&out);
    // map_metadata -1: no GPS or camera data reaches the AI.
    ffmpeg
        .args(["-map", "0:v:0", "-frames:v", "1", "-map_metadata", "-1", "-vf"])
        .arg(format!("{rotate}{},format=yuvj420p", fit(side)))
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
