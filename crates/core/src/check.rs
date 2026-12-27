//! Looks for the reasons for which agencies refuse files, and repairs what can be repaired. Everything happens on the
//! computer of the user, without AI.

use crate::adjust::{self, Adjust};
use crate::look;
use crate::preview::{self, Info};
use crate::retouch::Session;
use crate::scan::{Kind, MediaFile};
use crate::shake;
use crate::tools::{Progress, Tools, command, start};
use crate::track::Gray;
use crate::trim;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fault {
    /// `amount`: how far the picture jumps, in percent of its longer side.
    Shaky,
    /// Strength of the noise, in levels of brightness.
    Noisy,
    /// How many times the picture has to be brightened.
    Dark,
    /// Which part of the picture is pure white.
    Burnt,
    /// Degrees, clockwise.
    Tilted,
    /// Jumps of the brightness from frame to frame, in percent.
    Flickering,
    /// Seconds of black.
    BlackStart,
    BlackEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Problem {
    pub fault: Fault,
    pub amount: f64,
}

// The limits come from real clips and photos. Clips from a tripod have up to 0.05, clips held well in the hands up to 0.3.
const SHAKY: f64 = 0.4;
/// Grain in photos that sell reaches 6.
const NOISY: f32 = 8.0;
/// Nothing in the picture is brighter.
const DARK: u8 = 75;
const BURNT: f32 = 0.35;
const TILTED: std::ops::RangeInclusive<f32> = 1.0..=8.0;
/// The line has to go through this part of the width.
const HORIZON: f32 = 0.65;
const FLICKERING: f64 = 1.5;
/// Longer side of the frames in which movements are measured.
const SIDE: f64 = 480.0;
/// No agency takes longer clips.
const LONGEST: f64 = 120.0;

/// `work` is an empty folder for this file only.
pub fn check(tools: &Tools, file: &MediaFile, info: &Info, work: &Path, progress: Progress) -> Result<Vec<Problem>, String> {
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let found = match file.kind {
        Kind::Photo => preview::gray(tools, file, 0.0, work).map(|gray| of_pictures(&[gray])),
        Kind::Video => clip(tools, file, info, work, progress),
    };
    let _ = fs::remove_dir_all(work);
    found
}

fn clip(tools: &Tools, file: &MediaFile, info: &Info, work: &Path, progress: Progress) -> Result<Vec<Problem>, String> {
    let moments = if info.duration > 1.0 { vec![0.15, 0.5, 0.85] } else { vec![0.5] };
    let pictures: Vec<Gray> = moments.iter().filter_map(|at| preview::gray(tools, file, info.duration * at, work).ok()).collect();
    let mut problems = of_frames(tools, file, info, progress)?;
    if !pictures.is_empty() {
        problems.extend(of_pictures(&pictures));
    }
    Ok(problems)
}

/// Problems that every one of the pictures has.
fn of_pictures(pictures: &[Gray]) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut add = |fault, amount: f32| problems.push(Problem { fault, amount: (f64::from(amount) * 100.0).round() / 100.0 });
    let least = |values: Vec<Option<f32>>| values.into_iter().collect::<Option<Vec<f32>>>()?.into_iter().reduce(f32::min);
    if let Some(noise) = least(pictures.iter().map(|p| look::noise(&p.data, p.width)).collect()).filter(|&noise| noise >= NOISY) {
        add(Fault::Noisy, noise);
    }
    let small: Vec<Gray> = pictures.iter().map(smaller).collect();
    let lights: Vec<_> = small.iter().filter_map(|p| look::light(&p.data)).collect();
    let brightest = lights.iter().map(|(levels, _)| levels[2]).max().unwrap_or(255);
    if brightest < DARK {
        // More than this shows the noise hidden in the dark.
        add(Fault::Dark, (215.0 / f32::from(brightest.max(1))).min(4.0));
    }
    // Things cut out on a white background are meant to be like that.
    let burnt = small.iter().zip(&lights).map(|(p, (_, white))| (!look::on_white(&p.data, p.width)).then_some(*white));
    if let Some(white) = least(burnt.collect()).filter(|&white| white >= BURNT) {
        add(Fault::Burnt, white);
    }
    let slopes: Option<Vec<f32>> = small.iter().map(|p| look::tilt(&p.data, p.width, HORIZON)).collect();
    if let Some(slopes) = slopes {
        let mean = slopes.iter().sum::<f32>() / slopes.len() as f32;
        if TILTED.contains(&mean.abs()) && slopes.iter().all(|slope| (slope - mean).abs() < 0.7) {
            add(Fault::Tilted, mean);
        }
    }
    problems
}

fn of_frames(tools: &Tools, file: &MediaFile, info: &Info, progress: Progress) -> Result<Vec<Problem>, String> {
    let scale = SIDE / info.width.max(info.height).max(1) as f64;
    let side = |length: u64| ((length as f64 * scale / 2.0).round() as usize * 2).max(2);
    let (width, height) = (side(info.width), side(info.height));
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-skip_loop_filter", "all", "-t", &LONGEST.to_string(), "-i"]).arg(&file.path);
    ffmpeg.args(["-map", "0:v:0", "-fps_mode", "passthrough", "-vf", &format!("scale={width}:{height}:flags=area,format=gray")]);
    let mut running = start(ffmpeg.stdin(std::process::Stdio::null()).args(["-f", "rawvideo", "-"]))?;
    let (Some(mut pixels), Some(mut errors)) = (running.stdout.take(), running.stderr.take()) else {
        return Err("FFmpeg: no output".into());
    };
    // A full pipe would stop FFmpeg.
    let complaints = std::thread::spawn(move || std::io::copy(&mut errors, &mut std::io::sink()));
    let expected = (info.duration.min(LONGEST) * info.fps).max(1.0);
    let (mut steps, mut lights) = (Vec::new(), Vec::new());
    let mut last: Option<Gray> = None;
    let mut stopped = false;
    loop {
        let mut data = vec![0; width * height];
        if pixels.read_exact(&mut data).is_err() {
            break;
        }
        lights.push(data.iter().map(|&v| f64::from(v)).sum::<f64>() / data.len() as f64);
        let frame = Gray { width, height, data };
        steps.extend(last.as_ref().map(|last| shake::moved(last, &frame)));
        last = Some(frame);
        if !progress((lights.len() as f64 / expected).min(1.0)) {
            stopped = true;
            let _ = running.kill();
            break;
        }
    }
    drop(pixels);
    let _ = running.wait();
    let _ = complaints.join();
    if stopped {
        return Err("Stopped.".into());
    }
    if lights.is_empty() {
        return Err(preview::unreadable());
    }
    // A clip can come with a wrong number of frames per second.
    let fps = if info.duration > 0.0 && info.duration <= LONGEST { lights.len() as f64 / info.duration } else { info.fps }.max(1.0);
    Ok(of_movement(&steps, &lights, fps, SIDE))
}

/// `steps` lie between the frames, and `lights` are their mean brightness.
fn of_movement(steps: &[Option<(f32, f32)>], lights: &[f64], fps: f64, side: f64) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut add = |fault, amount: f64| problems.push(Problem { fault, amount: (amount * 100.0).round() / 100.0 });
    let known = steps.iter().flatten().count();
    let shaking = f64::from(shake::shaking(steps, fps)) / side * 100.0;
    let shaky = known * 10 >= steps.len() * 7 && shaking >= SHAKY;
    if shaky {
        add(Fault::Shaky, shaking);
    }
    let mut jumps: Vec<f64> = lights.windows(3).map(|l| ((l[0] + l[2]) / 2.0 - l[1]).abs() / l[1].max(8.0) * 100.0).collect();
    jumps.sort_by(f64::total_cmp);
    // Fast movement changes the brightness too.
    if let Some(&jump) = jumps.get(jumps.len() / 2).filter(|&&jump| jump >= FLICKERING && !shaky && lights.len() >= 12) {
        add(Fault::Flickering, jump);
    }
    let black = |light: &&f64| **light < 6.0;
    let (first, last) = (lights.iter().take_while(black).count(), lights.iter().rev().take_while(black).count());
    if first < lights.len() {
        for (fault, count) in [(Fault::BlackStart, first), (Fault::BlackEnd, last)] {
            // One dark frame can be a flash or a mistake of the camera, and it also goes away.
            if count > 0 && count < lights.len() / 2 {
                add(fault, (count as f64 / fps).max(0.01));
            }
        }
    }
    problems
}

/// Up to 640 pixels, which is enough for shapes and light.
fn smaller(picture: &Gray) -> Gray {
    let step = picture.width.max(picture.height).div_ceil(640).max(1);
    let (width, height) = (picture.width / step, picture.height / step);
    let mean = |x: usize, y: usize| {
        let row = |y: usize| picture.data[y * picture.width + x..][..step].iter().map(|&v| u32::from(v)).sum::<u32>();
        ((y..y + step).map(row).sum::<u32>() / (step * step) as u32) as u8
    };
    Gray { width, height, data: (0..width * height).map(|i| mean(i % width * step, i / width * step)).collect() }
}

impl Fault {
    /// White that lost its details does not come back.
    pub fn can_be_repaired(self) -> bool {
        self != Self::Burnt
    }
}

/// Makes a new file without the given problems, next to the other ones that the app made, and returns its path relative
/// to `source`. `work` is an empty folder for this file only.
pub fn repair(tools: &Tools, file: &MediaFile, source: &Path, problems: &[Problem], work: &Path, progress: Progress) -> Result<PathBuf, String> {
    let amount = |fault| problems.iter().find(|problem| problem.fault == fault).map(|problem| problem.amount);
    let degrees = -amount(Fault::Tilted).unwrap_or(0.0);
    let filters: Vec<String> = [
        amount(Fault::Flickering).map(|_| "deflicker=size=10:mode=pm".to_string()),
        // Compared on noisy copies of real clips, this strength came closest to the originals.
        amount(Fault::Noisy).map(|noise| format!("nlmeans=s={:.1}:p=3:r=5", (noise / 2.0).clamp(3.0, 10.0))),
        // Brightness and colors grow together, like with a longer exposure. In clips black is 16.
        amount(Fault::Dark).filter(|_| file.kind == Kind::Video).map(|times| {
            let color = format!("clip((val-128)*{times:.2}+128,0,255)");
            format!("lutyuv=y='clip((val-16)*{times:.2}+16,0,255)':u='{color}':v='{color}'")
        }),
    ]
    .into_iter()
    .flatten()
    .collect();
    let _ = progress(0.0);
    if file.kind == Kind::Photo {
        let mut photo = Session::open(tools, file, work)?;
        if !filters.is_empty() {
            photo.filter(tools, &filters.join(","))?;
        }
        if let Some(times) = amount(Fault::Dark) {
            photo.brighten(times);
        }
        if degrees != 0.0 {
            photo.straighten(degrees);
        }
        return photo.save(tools, file, source, None);
    }
    let frames = trim::cuts(tools, &file.path)?.frames;
    let (Some(&first), Some(&last)) = (frames.first(), frames.last()) else { return Err(preview::unreadable()) };
    // Half a frame more, because the seconds are rounded.
    let part = (amount(Fault::BlackStart).map_or(first, |black| first + black), amount(Fault::BlackEnd).map_or(last, |black| last - black));
    let start = frames.iter().copied().find(|&time| time >= part.0 - 0.006).unwrap_or(first);
    let end = frames.iter().rev().copied().find(|&time| time <= part.1 + 0.006).unwrap_or(last);
    fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
    let changes = Adjust { steady: amount(Fault::Shaky).is_some(), degrees, filters: filters.join(",") };
    let made = adjust::save(tools, file, source, (start, end), &changes, work, progress);
    let _ = fs::remove_dir_all(work);
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faults(steps: &[Option<(f32, f32)>], lights: &[f64]) -> Vec<Fault> {
        of_movement(steps, lights, 30.0, 480.0).iter().map(|problem| problem.fault).collect()
    }

    #[test]
    fn a_smooth_turn_is_not_shaking() {
        let calm = vec![100.0; 91];
        assert_eq!(faults(&[Some((3.0, 0.0)); 90], &calm), []);
        let shaky: Vec<_> = (0..90).map(|i| Some((3.0 + 3.0 * (i as f32 * 0.6).sin(), 0.0))).collect();
        assert_eq!(faults(&shaky, &calm), [Fault::Shaky]);
        // Most of the frames could not be compared.
        let unknown: Vec<_> = shaky.iter().enumerate().map(|(i, step)| step.filter(|_| i < 40)).collect();
        assert_eq!(faults(&unknown, &calm), []);
    }

    #[test]
    fn finds_black_ends_and_flicker() {
        let still = [Some((0.0, 0.0)); 90];
        let mut lights = vec![100.0; 91];
        lights[..5].fill(0.0);
        lights[90] = 1.0;
        assert_eq!(faults(&still, &lights), [Fault::BlackStart, Fault::BlackEnd]);
        let flicker: Vec<f64> = (0..91).map(|i| 100.0 + 4.0 * (f64::from(i) * 2.1).sin()).collect();
        assert_eq!(faults(&still, &flicker), [Fault::Flickering]);
        // A clip of the night sky, and a slow sunrise.
        assert_eq!(faults(&still, &[3.0; 91]), []);
        assert_eq!(faults(&still, &(0..91).map(|i| 50.0 + f64::from(i)).collect::<Vec<_>>()), []);
    }
}
