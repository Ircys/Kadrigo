//! Turns copies into what agencies take: photos into JPEG in sRGB, clips into H.264.

use crate::fragments;
use crate::preview::{self, Info};
use crate::retouch::{self, MAX_BYTES};
use crate::scan::{Kind, MediaFile, is_other_clip, is_png, is_refused};
use crate::tools::{Tools, command, run, spawn};
use crate::trim;
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What the copy of a file is converted to, because agencies refuse the original format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    /// For the user, such as `JPG in sRGB`.
    pub label: String,
    /// No agency takes the original format, so there is no choice.
    pub must: bool,
    /// Frames per second, when the clip is only a little off.
    #[serde(default)]
    rate: Option<(u32, u32)>,
    /// Only the type of the file is wrong, so the picture stays as it is.
    #[serde(default)]
    keep: bool,
}

/// Frame rates that Adobe Stock takes.
const RATES: [(u32, u32); 8] = [(24000, 1001), (24, 1), (25, 1), (30000, 1001), (30, 1), (50, 1), (60000, 1001), (60, 1)];

pub fn needed(file: &MediaFile, info: &Info) -> Option<Fix> {
    // Agencies take a PNG only with an empty background, and then it stays a PNG.
    if info.transparent {
        return None;
    }
    let must = is_refused(&file.rel) || is_png(&file.rel);
    let fix = |label: String, rate| Some(Fix { label, must, rate, keep: false });
    if file.kind == Kind::Photo {
        let wrong_color = !info.profile.is_empty() && !is_srgb(&info.profile);
        // Turning four inks into three colors needs a person to look at the result.
        if info.cmyk {
            return None;
        }
        return match wrong_color {
            true => fix("JPG in sRGB".into(), None),
            false if file.remade.is_some() || file.size > MAX_BYTES => fix("JPG".into(), None),
            false => None,
        };
    }
    let speed = |(top, bottom): (u32, u32)| f64::from(top) / f64::from(bottom);
    let off = |rate: &(u32, u32)| (speed(*rate) - info.fps).abs();
    let near = RATES.into_iter().min_by(|a, b| off(a).total_cmp(&off(b))).filter(|rate| off(rate) < info.fps * 0.005);
    if is_other_clip(&file.rel) {
        if info.codec == "h264" && file.rel.extension().is_some_and(|e| e.eq_ignore_ascii_case("m4v")) && near.is_none_or(|rate| off(&rate) < 0.02) {
            return Some(Fix { label: "MP4".into(), must, rate: None, keep: true });
        }
        // These files often keep times only roughly, so the frames are always spread evenly.
        let own = (info.fps > 0.0).then_some(((info.fps * 1000.0).round() as u32, 1000));
        return fix("MP4 in H.264".into(), near.or(own));
    }
    let rate = near.filter(|rate| off(rate) > 0.02);
    let hevc = ["hvc1", "hev1", "dvh1", "dvhe"].contains(&info.codec.as_str());
    match rate {
        Some(rate) => fix(format!("H.264 at {} fps", (speed(rate) * 100.0).round() / 100.0), Some(rate)),
        None if hevc => fix("H.264".into(), None),
        None => None,
    }
}

/// `DCI-P3 D65 Gamut with sRGB Transfer` of some phones is not sRGB.
fn is_srgb(profile: &str) -> bool {
    let name = profile.to_lowercase();
    name.contains("srgb") && !name.contains("p3")
}

/// Saves the converted file as `target`. `work` is an empty folder for this file only.
pub fn convert(tools: &Tools, file: &MediaFile, fix: &Fix, target: &Path, work: &Path) -> Result<(), String> {
    match file.kind {
        Kind::Photo => photo(tools, file, target, work),
        Kind::Video => clip(tools, file, fix, target, work),
    }
}

fn photo(tools: &Tools, file: &MediaFile, target: &Path, work: &Path) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("Could not convert the photo: {e}");
    let unknown = |_| "The color profile of this photo cannot be read. Save it in sRGB in a photo editor.".to_string();
    let profile = preview::profile(tools, &file.path)?;
    let srgb = ColorProfile::new_srgb();
    let options = TransformOptions { prefer_fixed_point: false, ..TransformOptions::default() };
    let gray = profile.as_ref().is_some_and(|p| p.color_space == DataColorSpace::Gray);
    let source = if gray { Layout::Gray } else { Layout::Rgb };
    let colors = match &profile {
        Some(profile) => Some(profile.create_transform_16bit(source, &srgb, Layout::Rgb, options).map_err(unknown)?),
        None => None,
    };

    // Sixteen bits until the last step: a wide palette squeezed into eight bits would show bands in the sky.
    let mut ffmpeg = preview::whole(tools, file, "rgb48be", work)?;
    let mut child = spawn(ffmpeg.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null())).map_err(failed)?;
    let mut pixels = BufReader::with_capacity(1 << 20, child.stdout.take().ok_or("No picture.")?);
    let raw = work.join("srgb.raw");
    let mut save = || -> Result<(usize, usize), String> {
        let (width, height) = preview::ppm_size(&mut pixels).ok_or_else(preview::unreadable)?;
        let mut out = BufWriter::with_capacity(1 << 20, File::create(&raw).map_err(failed)?);
        let mut bytes = vec![0u8; width * 6];
        let mut converted = vec![0u16; width * 3];
        for _ in 0..height {
            pixels.read_exact(&mut bytes).map_err(|_| preview::unreadable())?;
            let mut row: Vec<u16> = bytes.chunks_exact(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
            if let Some(colors) = &colors {
                if gray {
                    row = row.into_iter().step_by(3).collect();
                }
                colors.transform(&row, &mut converted).map_err(unknown)?;
            } else {
                converted.copy_from_slice(&row);
            }
            let eight: Vec<u8> = converted.iter().map(|&v| ((u32::from(v) * 255 + 32767) / 65535) as u8).collect();
            out.write_all(&eight).map_err(failed)?;
        }
        out.flush().map_err(failed)?;
        Ok((width, height))
    };
    let size = save();
    drop(pixels);
    let _ = child.wait();
    let size = size?;

    retouch::encode(tools, size, &raw, target)?;
    retouch::copy_tags(tools, &file.path, target, size, Some(srgb_file(work)?.as_path()))?;
    if difference(tools, size, &raw, target)? > 6.0 {
        return Err("The check after converting failed: the picture differs from the original.".into());
    }
    Ok(())
}

/// The sRGB profile as a file for ExifTool.
pub(crate) fn srgb_file(work: &Path) -> Result<PathBuf, String> {
    let icc = work.join("srgb.icc");
    let profile = ColorProfile::new_srgb().encode().map_err(|e| format!("Color profile: {e}"))?;
    fs::write(&icc, profile).map_err(|e| format!("Working folder: {e}"))?;
    Ok(icc)
}

/// How far apart the colors are on average, from 0 to 255.
fn difference(tools: &Tools, (width, height): (usize, usize), raw: &Path, jpeg: &Path) -> Result<f64, String> {
    let failed = |e: std::io::Error| format!("Could not check the photo: {e}");
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-f", "image2", "-pattern_type", "none", "-i"]).arg(jpeg);
    ffmpeg.args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = spawn(&mut ffmpeg).map_err(failed)?;
    let mut saved = BufReader::with_capacity(1 << 20, child.stdout.take().ok_or("No picture.")?);
    let mut wanted = BufReader::with_capacity(1 << 20, File::open(raw).map_err(failed)?);
    let (mut a, mut b) = (vec![0u8; width * 3], vec![0u8; width * 3]);
    let mut sum = 0u64;
    let result = (0..height).try_for_each(|_| {
        saved.read_exact(&mut a).and_then(|()| wanted.read_exact(&mut b)).map_err(failed)?;
        sum += a.iter().zip(&b).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>();
        Ok(())
    });
    drop(saved);
    let _ = child.wait();
    result.map(|()| sum as f64 / (width * height * 3) as f64)
}

/// An ordinary MP4 with the same clip, for the tools that change clips.
pub fn plain_clip(tools: &Tools, file: &MediaFile, target: &Path, work: &Path) -> Result<(), String> {
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let info = preview::make(tools, file, &work.join("preview"))?.info;
    let fix = needed(file, &info).ok_or_else(preview::unreadable)?;
    let made = clip(tools, &file.clone().without_sound(false), &fix, target, work);
    let _ = fs::remove_dir_all(work);
    made
}

fn clip(tools: &Tools, file: &MediaFile, fix: &Fix, target: &Path, work: &Path) -> Result<(), String> {
    if fix.keep {
        return fragments::repack(tools, &file.path, target, file.silent);
    }
    let other = is_other_clip(&file.path);
    let whole = |path: &Path| std::path::absolute(path).map_err(|e| format!("Could not convert the clip: {e}"));
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-i"]).arg(whole(&file.path)?);
    let filter = match bright(tools, &file.path) {
        Some(signal) => darken(&mut ffmpeg, signal, work)?,
        None => "format=yuv420p",
    };
    // Older cameras save half of the lines at a time, or narrow pixels. Agencies take neither.
    let filter = if other {
        format!("bwdif=mode=send_frame:deint=interlaced,{filter},scale=trunc(iw*sar/2)*2:trunc(ih/2)*2:flags=bicubic,setsar=1")
    } else {
        filter.to_string()
    };
    ffmpeg.args(["-map", "0:v:0", "-vf", &filter, "-c:v", "libx264", "-preset", "fast", "-crf", "16"]);
    match fix.rate {
        Some((top, bottom)) => ffmpeg.args(["-fps_mode", "cfr", "-r", &format!("{top}/{bottom}")]),
        None => ffmpeg.args(["-fps_mode", "passthrough", "-enc_time_base", "demux"]),
    };
    if !file.silent {
        // Sound from other types of files does not always fit in an MP4.
        let sound: &[&str] = if other { &["aac", "-b:a", "256k"] } else { &["copy"] };
        ffmpeg.args(["-map", "0:a:0?", "-c:a"]).args(sound);
    }
    ffmpeg.args(["-map_metadata", "0", "-movflags", "+faststart"]).arg(whole(target)?);
    run(&mut ffmpeg, None, "FFmpeg")?;

    let after = trim::cuts(tools, target)?.frames;
    let length = |frames: &[f64]| frames.last().unwrap_or(&0.0) - frames.first().unwrap_or(&0.0);
    if other {
        // The file says how long it is with the sound, which can go on after the picture ends. Not every file has the times of its frames.
        let whole = fragments::timing(tools, &file.path).map(|(length, _)| length);
        let picture = trim::cuts(tools, &file.path).ok().map(|cuts| length(&cuts.frames));
        let complete = [whole, picture].into_iter().flatten().any(|wanted| (wanted - length(&after)).abs() < 1.0);
        return if complete { Ok(()) } else { Err("The check after converting failed: a part of the clip is missing.".into()) };
    }
    let before = trim::cuts(tools, &file.path)?.frames;
    let same = match fix.rate {
        Some(_) => (length(&before) - length(&after)).abs() < 0.1,
        None => before.len() == after.len(),
    };
    if same { Ok(()) } else { Err("The check after converting failed: some frames are missing.".into()) }
}

/// A filter that turns HDR into ordinary video. FFmpeg reads the table of colors from `work`, so the paths
/// of its other files must be absolute.
pub(crate) fn darken(ffmpeg: &mut Command, signal: Signal, work: &Path) -> Result<&'static str, String> {
    fs::write(work.join("sdr.cube"), lut(signal)).map_err(|e| format!("Working folder: {e}"))?;
    // A name without a folder needs no escaping of the characters that filters treat in a special way.
    ffmpeg.current_dir(work);
    Ok("scale=in_color_matrix=bt2020:in_range=limited,format=gbrp10,lut3d=sdr.cube,\
        scale=out_color_matrix=bt709:out_range=limited,format=yuv420p,\
        setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709")
}

/// The two ways in which HDR clips store brightness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Signal {
    Hlg,
    Pq,
}

/// The start of a filter that reads the colors of a clip the way players do. `scale` options can follow.
pub(crate) fn ordinary_colors(ffmpeg: &mut Command, tools: &Tools, path: &Path, work: &Path) -> Result<String, String> {
    if let Some(signal) = bright(tools, path) {
        return Ok(format!("{},scale=in_color_matrix=bt709", darken(ffmpeg, signal, work)?));
    }
    let video = details(tools, path).unwrap_or_default();
    // FFmpeg takes a clip that does not say for an old standard definition one.
    let known = ["bt709", "smpte170m", "bt470bg", "bt2020"].iter().any(|name| video.contains(name));
    Ok(format!("scale=in_color_matrix={}", if known { "auto" } else { "bt709" }))
}

/// What FFmpeg says about the picture: `Video: h264 (High), yuv420p(tv, bt709, progressive), 3840x2160`.
fn details(tools: &Tools, path: &Path) -> Option<String> {
    // Without an output file FFmpeg prints the clip details and exits with an error.
    let output = command(&tools.ffmpeg).args(["-hide_banner", "-nostdin", "-i"]).arg(path).output().ok()?;
    let text = String::from_utf8_lossy(&output.stderr);
    text.lines().find(|line| line.contains(" Video: ")).map(String::from)
}

pub(crate) fn bright(tools: &Tools, path: &Path) -> Option<Signal> {
    let video = details(tools, path)?;
    [("arib-std-b67", Signal::Hlg), ("smpte2084", Signal::Pq)].into_iter().find(|(name, _)| video.contains(name)).map(|(_, s)| s)
}

/// A table of colors that turns HDR into ordinary video.
fn lut(signal: Signal) -> String {
    const SIDE: usize = 33;
    let level = |i: usize| i as f64 / (SIDE - 1) as f64;
    let mut table = format!("LUT_3D_SIZE {SIDE}\n");
    for i in 0..SIDE * SIDE * SIDE {
        let [r, g, b] = ordinary(signal, [level(i % SIDE), level(i / SIDE % SIDE), level(i / SIDE / SIDE)]);
        table.push_str(&format!("{r:.6} {g:.6} {b:.6}\n"));
    }
    table
}

/// White paper in HDR has 203 nits (ITU-R BT.2408). Up to 0.6 of it the brightness stays,
/// and everything brighter is squeezed into the rest of the range, up to 1000 nits.
fn ordinary(signal: Signal, color: [f64; 3]) -> [f64; 3] {
    const PEAK: f64 = 1000.0;
    const WHITE: f64 = 203.0;
    const KNEE: f64 = 0.6;
    let weigh = |c: [f64; 3]| 0.2627 * c[0] + 0.678 * c[1] + 0.0593 * c[2];
    let nits = match signal {
        Signal::Hlg => {
            let scene = color.map(|v| if v <= 0.5 { v * v / 3.0 } else { (((v - 0.559_910_73) / 0.178_832_77).exp() + 0.284_668_92) / 12.0 });
            let gain = PEAK * weigh(scene).powf(0.2);
            scene.map(|v| v * gain)
        }
        Signal::Pq => color.map(|v| {
            let v = v.powf(1.0 / 78.84375);
            10_000.0 * ((v - 0.835_937_5).max(0.0) / (18.851_562_5 - 18.6875 * v)).powf(1.0 / 0.159_301_757_812_5)
        }),
    };
    let light = nits.map(|v| v / WHITE);
    let top = light.into_iter().fold(0.0, f64::max);
    let above = (top - KNEE) / (1.0 - KNEE);
    let most = (PEAK / WHITE - KNEE) / (1.0 - KNEE);
    let squeezed = if above > 0.0 { KNEE + (1.0 - KNEE) * above * (1.0 + above / (most * most)) / (1.0 + above) } else { top };
    let [r, g, b] = light.map(|v| if top > 0.0 { v * squeezed / top } else { 0.0 });
    // From the wide palette of BT.2020 to BT.709.
    let narrow = [
        1.660_491 * r - 0.587_641 * g - 0.072_850 * b,
        -0.124_550 * r + 1.132_900 * g - 0.008_349 * b,
        -0.018_151 * r - 0.100_579 * g + 1.118_730 * b,
    ];
    narrow.map(|v| v.clamp(0.0, 1.0).powf(1.0 / 2.4))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_preview_remembers_the_whole_fix() {
        let fix = Fix { label: "H.264 at 25 fps".into(), must: false, rate: Some((25, 1)), keep: false };
        assert_eq!(serde_json::from_str::<Fix>(&serde_json::to_string(&fix).unwrap()).unwrap(), fix);
    }
}
