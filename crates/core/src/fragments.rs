//! Fragmented MP4 files (split into pieces, common in downloads).
//!
//! ExifTool reports a zero or too short duration for them and refuses to write.
//! The duration therefore comes from FFmpeg, and the copy gets the same picture
//! and sound repacked into a regular MP4, without compressing it again.

use crate::tools::{Tools, command, run};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Looks for fragments among the top-level boxes, without reading the picture.
pub fn has_fragments(path: &Path) -> bool {
    find_fragment(path).unwrap_or(false)
}

fn find_fragment(path: &Path) -> std::io::Result<bool> {
    let mut file = File::open(path)?;
    let end = file.metadata()?.len();
    let mut at = 0u64;
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 8];
        file.read_exact(&mut head)?;
        if matches!(&head[4..], b"moof" | b"sidx") {
            return Ok(true);
        }
        let size = match u32::from_be_bytes([head[0], head[1], head[2], head[3]]) {
            // Zero: the box reaches the end of the file. One: the size is in the next 8 bytes.
            0 => break,
            1 => {
                let mut long = [0u8; 8];
                file.read_exact(&mut long)?;
                u64::from_be_bytes(long)
            }
            size => u64::from(size),
        };
        if size < 8 {
            break;
        }
        at = at.saturating_add(size);
    }
    Ok(false)
}

/// Duration in seconds and frames per second according to FFmpeg.
pub fn timing(tools: &Tools, path: &Path) -> Option<(f64, f64)> {
    // Without an output file FFmpeg prints the clip details and exits with an error.
    let output = command(&tools.ffmpeg).args(["-hide_banner", "-nostdin", "-i"]).arg(path).output().ok()?;
    parse_timing(&String::from_utf8_lossy(&output.stderr))
}

/// Size, compression and sound of a clip in a file that ExifTool knows little about.
pub struct Look {
    /// The way it is shown: some cameras save narrow pixels, for example 1440x1080 for a picture 1920 wide.
    pub size: (u64, u64),
    pub codec: String,
    pub sound: bool,
}

pub fn look(tools: &Tools, path: &Path) -> Option<Look> {
    let output = command(&tools.ffmpeg).args(["-hide_banner", "-nostdin", "-i"]).arg(path).output().ok()?;
    parse_look(&String::from_utf8_lossy(&output.stderr))
}

fn parse_look(text: &str) -> Option<Look> {
    let video = text.lines().find_map(|l| Some(l.split_once(" Video: ")?.1))?;
    let number = |text: &str| text.parse::<u64>().ok().filter(|&n| n > 0);
    let pair = |text: &str, sign| text.split_once(sign).and_then(|(a, b)| Some((number(a)?, number(b)?)));
    let mut words = video.split([' ', ',', '[', ']']);
    let codec = words.next()?.to_string();
    let (width, height) = words.find_map(|word| pair(word, 'x'))?;
    let (wide, high) = video.split_once("SAR ").and_then(|(_, rest)| pair(rest.split(' ').next()?, ':')).unwrap_or((1, 1));
    Some(Look { size: (width * wide / high, height), codec, sound: text.contains(" Audio: ") })
}

fn parse_timing(text: &str) -> Option<(f64, f64)> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("Duration: "))?;
    let mut duration = 0.0;
    for part in line.split(',').next()?.split(':') {
        duration = duration * 60.0 + part.trim().parse::<f64>().ok()?;
    }
    let video = text.lines().find(|l| l.contains(" Video: ")).unwrap_or("");
    let fps = video.split(',').find_map(|p| p.trim().strip_suffix(" fps")?.parse().ok()).unwrap_or(0.0);
    Some((duration, fps))
}

fn streams(silent: bool) -> &'static [&'static str] {
    if silent { &["-map", "0:v", "-c", "copy"] } else { &["-map", "0:v", "-map", "0:a?", "-c", "copy"] }
}

/// Saves the clip as a regular MP4 or MOV with the same picture, and the same sound or none.
pub fn repack(tools: &Tools, source: &Path, target: &Path, silent: bool) -> Result<(), String> {
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-i"]).arg(source);
    ffmpeg.args(streams(silent)).args(["-map_metadata", "0", "-movflags", "+faststart"]).arg(target);
    run(&mut ffmpeg, None, "FFmpeg").map(|_| ())
}

/// Copies only the picture and the sound. Drones and sports cameras keep the place in a separate track.
pub fn strip(tools: &Tools, source: &Path, target: &Path) -> Result<(), String> {
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-i"]).arg(source);
    ffmpeg.args(streams(false)).args(["-map", "-0:v:disp:attached_pic?", "-map_metadata", "-1", "-map_chapters", "-1", "-fflags", "+bitexact"]);
    ffmpeg.args(without_notes(tools, source));
    match target.extension().and_then(|ext| ext.to_str()).map(str::to_lowercase).as_deref() {
        Some("mp4" | "mov") => ffmpeg.args(["-write_tmcd", "0", "-movflags", "+faststart"]),
        Some("m4v") => ffmpeg.args(["-f", "mp4", "-movflags", "+faststart"]),
        _ => &mut ffmpeg,
    };
    ffmpeg.arg(target);
    run(&mut ffmpeg, None, "FFmpeg").map(|_| ())
}

/// AVCHD cameras keep the date, the place and their name between the frames of the picture.
fn without_notes(tools: &Tools, path: &Path) -> &'static [&'static str] {
    let avchd = path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("mts") || ext.eq_ignore_ascii_case("m2ts"));
    if avchd && look(tools, path).is_some_and(|look| look.codec == "h264") { &["-bsf:v", "filter_units=remove_types=6"] } else { &[] }
}

/// Like `stream_hash`, but the same with and without the notes between the frames.
pub fn bare_hash(tools: &Tools, path: &Path) -> Result<String, String> {
    hash_with(tools, path, false, without_notes(tools, path))
}

/// Checksum of the picture, and of the sound unless `silent`, that does not depend on the packaging.
pub fn stream_hash(tools: &Tools, path: &Path, silent: bool) -> Result<String, String> {
    hash_with(tools, path, silent, &[])
}

fn hash_with(tools: &Tools, path: &Path, silent: bool, filter: &[&str]) -> Result<String, String> {
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-i"]).arg(path);
    ffmpeg.args(streams(silent)).args(filter).args(["-f", "streamhash", "-"]);
    let hash = run(&mut ffmpeg, None, "FFmpeg")?;
    if hash.trim().is_empty() { Err("Could not verify the picture in this file.".into()) } else { Ok(hash) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_ffmpeg_timing() {
        let text = "  Duration: 00:01:04.50, start: 0.000000, bitrate: 1 kb/s\n  \
                    Stream #0:0: Video: h264 (avc1 / 0x31637661), yuv420p, 2160x3840, 60 kb/s, 59.94 fps, 60 tbr";
        assert_eq!(parse_timing(text), Some((64.5, 59.94)));
        let look = parse_look(text).unwrap();
        assert_eq!((look.size, look.codec.as_str(), look.sound), ((2160, 3840), "h264", false));
        let tape = "Stream #0:0[0x1011]: Video: mpeg2video (Main), yuv420p(tv, bt709, top first), 1440x1080 [SAR 4:3 DAR 16:9], 25 fps\n\
                    Stream #0:1: Audio: mp2, 48000 Hz";
        let look = parse_look(tape).unwrap();
        assert_eq!((look.size, look.codec.as_str(), look.sound), ((1920, 1080), "mpeg2video", true));
        assert_eq!(parse_timing("  Duration: N/A, bitrate: N/A"), None);
    }
}
