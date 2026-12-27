//! Removing and blurring things in a photo, and straightening it. The result is a new JPEG next to the originals.

use crate::dust::{self, Spot};
use crate::fill::{self, Picture, Rect};
use crate::preview;
use crate::scan::{MediaFile, UNFINISHED, new_name};
use crate::tools::{Tools, command, run, spawn};
use crate::turn::turned;
use crate::write::rename;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Retouched photos land here, inside the folder with originals.
pub const FOLDER: &str = "Retouched";
/// Longer side of the picture on the screen.
const VIEW_SIDE: usize = 3200;
/// Adobe Stock takes photos up to this size.
pub(crate) const MAX_BYTES: u64 = 45_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Remove,
    Blur,
}

/// What the user marked, in pixels of the photo.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "shape", rename_all = "lowercase")]
pub enum Area {
    Brush { points: Vec<(f64, f64)>, radius: f64 },
    Box { x: f64, y: f64, width: f64, height: f64 },
}

/// One photo open for retouching.
pub struct Session {
    picture: Picture,
    /// The changes so far, the newest last.
    undo: Vec<Change>,
    /// One pixel on the screen is a square of this many pixels in the photo.
    step: usize,
}

/// What the photo looked like before a change.
enum Change {
    Places(Vec<(Rect, Picture)>),
    Turn { before: Picture, degrees: f64 },
}

/// The photo after a change.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Shown {
    pub width: usize,
    pub height: usize,
    pub step: usize,
    /// Part of the screen to draw again.
    pub part: Rect,
    /// How many changes can be taken back.
    pub changes: usize,
    /// How many of them turned the photo.
    pub turns: usize,
    /// By how much, if that was the last change.
    pub degrees: f64,
}

impl Session {
    pub fn open(tools: &Tools, file: &MediaFile, work: &Path) -> Result<Self, String> {
        fs::create_dir_all(work).map_err(|e| format!("Working folder: {e}"))?;
        let picture = preview::pixels(tools, file, work);
        let _ = fs::remove_dir_all(work);
        let picture = picture?;
        let step = picture.width.max(picture.height).div_ceil(VIEW_SIDE).max(1);
        Ok(Self { picture, undo: Vec::new(), step })
    }

    /// The whole photo as it is now.
    pub fn shown(&self) -> Shown {
        let Picture { width, height, .. } = self.picture;
        Shown {
            width,
            height,
            step: self.step,
            part: self.on_screen(Rect { x: 0, y: 0, width, height }),
            changes: self.undo.len(),
            turns: self.undo.iter().filter(|change| matches!(change, Change::Turn { .. })).count(),
            degrees: if let Some(Change::Turn { degrees, .. }) = self.undo.last() { *degrees } else { 0.0 },
        }
    }

    /// Part of the photo scaled down for the screen, as RGBA. `part` is in screen pixels, `None` means everything.
    pub fn view(&self, part: Option<Rect>) -> Vec<u8> {
        let Picture { width, height, data } = &self.picture;
        let (wide, high) = (width.div_ceil(self.step), height.div_ceil(self.step));
        let part = part.unwrap_or(Rect { x: 0, y: 0, width: wide, height: high });
        let mut out = Vec::with_capacity(part.width * part.height * 4);
        for y in part.y..(part.y + part.height).min(high) {
            for x in part.x..(part.x + part.width).min(wide) {
                let (rows, columns) = (y * self.step..((y + 1) * self.step).min(*height), x * self.step..((x + 1) * self.step).min(*width));
                let count = (rows.len() * columns.len()) as u32;
                let mut sum = [count / 2; 3];
                for row in rows {
                    for pixel in data[(row * width + columns.start) * 3..(row * width + columns.end) * 3].chunks_exact(3) {
                        (0..3).for_each(|c| sum[c] += u32::from(pixel[c]));
                    }
                }
                out.extend(sum.map(|s| (s / count) as u8));
                out.push(255);
            }
        }
        out
    }

    /// Changes the marked area.
    pub fn apply(&mut self, effect: Effect, area: &Area) -> Result<Shown, String> {
        let place = self.change(effect, area)?;
        Ok(self.changed(vec![place]))
    }

    /// Changes the whole photo with FFmpeg filters. The changes from before stay in it for good.
    pub(crate) fn filter(&mut self, tools: &Tools, filters: &str) -> Result<(), String> {
        let Picture { width, height, data } = &mut self.picture;
        let mut ffmpeg = command(&tools.ffmpeg);
        ffmpeg.args(["-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{width}x{height}"), "-i", "-"]);
        ffmpeg.args(["-vf", &format!("scale=flags=accurate_rnd+full_chroma_int:out_range=full,format=yuv444p,{filters},scale=flags=accurate_rnd+full_chroma_int:in_range=full,format=rgb24"), "-f", "rawvideo", "-"]);
        let mut running = spawn(ffmpeg.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())).map_err(|e| format!("Could not start FFmpeg: {e}"))?;
        let mut stdin = running.stdin.take().ok_or("FFmpeg: no input")?;
        let output = std::thread::scope(|threads| {
            threads.spawn(move || stdin.write_all(data));
            running.wait_with_output()
        });
        let changed = output.map_err(|e| format!("FFmpeg: {e}"))?.stdout;
        if changed.len() != self.picture.data.len() {
            return Err("This photo could not be repaired.".into());
        }
        self.picture.data = changed;
        self.undo.clear();
        Ok(())
    }

    /// Like a longer exposure. It stays in the photo for good.
    pub(crate) fn brighten(&mut self, times: f64) {
        let levels: Vec<u8> = (0..256).map(|level| (f64::from(level) * times).round().min(255.0) as u8).collect();
        self.picture.data.iter_mut().for_each(|value| *value = levels[usize::from(*value)]);
        self.undo.clear();
    }

    /// Small dark spots that dust on the sensor could have left.
    pub fn dust(&self) -> Vec<Spot> {
        dust::find(&self.picture)
    }

    /// Removes spots found by `dust`, all as one change.
    pub fn clean(&mut self, spots: &[Spot]) -> Result<Shown, String> {
        // Twice as far, because the edges of such spots are soft.
        let area = |spot: &Spot| Area::Brush { points: vec![(spot.x, spot.y)], radius: spot.radius * 2.0 };
        let mut places = Vec::new();
        for spot in spots {
            match self.change(Effect::Remove, &area(spot)) {
                Ok(place) => places.push(place),
                Err(e) => {
                    self.changed(places);
                    self.undo();
                    return Err(e);
                }
            }
        }
        Ok(if places.is_empty() { self.shown() } else { self.changed(places) })
    }

    /// Changes the marked area and returns what was there before.
    fn change(&mut self, effect: Effect, area: &Area) -> Result<(Rect, Picture), String> {
        let (w, h) = (self.picture.width, self.picture.height);
        let nothing = || "Mark a place in the photo.".to_string();
        let marked = area.bounds(w, h).ok_or_else(nothing)?;
        // Removing needs enough of the surroundings to copy from.
        let margin = match effect {
            Effect::Remove => (marked.width.max(marked.height) * 3 / 2).max(120),
            Effect::Blur => marked.width.min(marked.height).max(20),
        };
        let (x, y) = (marked.x.saturating_sub(margin), marked.y.saturating_sub(margin));
        let around = Rect {
            x,
            y,
            width: (marked.x + marked.width + margin).min(w) - x,
            height: (marked.y + marked.height + margin).min(h) - y,
        };
        let mask: fill::Mask = (0..around.width * around.height)
            .map(|i| area.covers((x + i % around.width) as f64 + 0.5, (y + i / around.width) as f64 + 0.5))
            .collect();
        if !mask.contains(&true) {
            return Err(nothing());
        }
        let before = self.picture.cut(around);
        let mut part = before.clone();
        match effect {
            Effect::Remove => fill::remove(&mut part, &mask)?,
            Effect::Blur => fill::blur(&mut part, &mask),
        }
        self.picture.paste(&part, x, y);
        Ok((around, before))
    }

    /// Remembers a change of some places.
    fn changed(&mut self, places: Vec<(Rect, Picture)>) -> Shown {
        let part = self.around(&places);
        self.undo.push(Change::Places(places));
        Shown { part, ..self.shown() }
    }

    /// Part of the screen with all the places.
    fn around(&self, places: &[(Rect, Picture)]) -> Rect {
        let edge = |side: fn(&Rect) -> usize| places.iter().map(move |(place, _)| side(place));
        let (x, y) = (edge(|r| r.x).min().unwrap_or(0), edge(|r| r.y).min().unwrap_or(0));
        let (right, bottom) = (edge(|r| r.x + r.width).max().unwrap_or(x), edge(|r| r.y + r.height).max().unwrap_or(y));
        self.on_screen(Rect { x, y, width: right - x, height: bottom - y })
    }

    /// Turns the photo clockwise. Right after another turn it starts from the photo before that one, so that trying
    /// different angles does not blur it.
    pub fn straighten(&mut self, degrees: f64) -> Shown {
        if matches!(self.undo.last(), Some(Change::Turn { .. })) {
            self.undo();
        }
        if degrees != 0.0 {
            let picture = turned(&self.picture, degrees);
            let before = std::mem::replace(&mut self.picture, picture);
            self.undo.push(Change::Turn { before, degrees });
        }
        self.shown()
    }

    /// Takes back the last change.
    pub fn undo(&mut self) -> Shown {
        match self.undo.pop() {
            Some(Change::Places(places)) => {
                // Backwards, because they can overlap.
                places.iter().rev().for_each(|(place, before)| self.picture.paste(before, place.x, place.y));
                return Shown { part: self.around(&places), ..self.shown() };
            }
            Some(Change::Turn { before, .. }) => self.picture = before,
            None => {}
        }
        self.shown()
    }

    fn on_screen(&self, r: Rect) -> Rect {
        let (x, y) = (r.x / self.step, r.y / self.step);
        Rect { x, y, width: (r.x + r.width).div_ceil(self.step) - x, height: (r.y + r.height).div_ceil(self.step) - y }
    }

    /// Saves a new photo and returns its path relative to `source`. `crop` is in pixels of the photo.
    pub fn save(&self, tools: &Tools, file: &MediaFile, source: &Path, crop: Option<Rect>) -> Result<PathBuf, String> {
        let folder = source.join(FOLDER);
        fs::create_dir_all(&folder).map_err(|e| format!("Could not create the Retouched folder: {e}"))?;
        let name = new_name(&folder, &file.rel.with_extension("jpg"), "edit");
        let partial = folder.join(format!("{UNFINISHED}{name}"));
        let raw = folder.join(format!("{UNFINISHED}{name}.raw"));
        let (w, h) = (self.picture.width, self.picture.height);
        let crop = crop.filter(|r| r.width > 0 && r.height > 0 && r.x + r.width <= w && r.y + r.height <= h);
        let cropped = crop.map(|r| self.picture.cut(r));
        let picture = cropped.as_ref().unwrap_or(&self.picture);
        let result = fs::write(&raw, &picture.data)
            .map_err(|e| format!("Could not save the photo: {e}"))
            .and_then(|()| encode(tools, (picture.width, picture.height), &raw, &partial))
            .and_then(|()| copy_tags(tools, &file.path, &partial, (picture.width, picture.height), None))
            .and_then(|()| rename(&partial, &folder.join(&name)).map_err(|e| format!("Could not save the photo: {e}")));
        let _ = fs::remove_file(&raw);
        if result.is_err() {
            let _ = fs::remove_file(&partial);
        }
        result.map(|()| Path::new(FOLDER).join(name))
    }
}

impl Area {
    fn bounds(&self, w: usize, h: usize) -> Option<Rect> {
        let (left, top, right, bottom) = match self {
            Area::Box { x, y, width, height } => (*x, *y, x + width, y + height),
            Area::Brush { points, radius } => points.iter().fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |b, p| {
                (b.0.min(p.0 - radius), b.1.min(p.1 - radius), b.2.max(p.0 + radius), b.3.max(p.1 + radius))
            }),
        };
        let (left, top) = (left.floor().max(0.0), top.floor().max(0.0));
        let (right, bottom) = (right.ceil().min(w as f64), bottom.ceil().min(h as f64));
        (right > left && bottom > top).then_some(Rect {
            x: left as usize,
            y: top as usize,
            width: (right - left) as usize,
            height: (bottom - top) as usize,
        })
    }

    fn covers(&self, x: f64, y: f64) -> bool {
        match self {
            Area::Box { x: left, y: top, width, height } => {
                (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
            }
            Area::Brush { points, radius } => {
                let near = |a: (f64, f64), b: (f64, f64)| {
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let along = ((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(f64::EPSILON);
                    let along = along.clamp(0.0, 1.0);
                    (x - a.0 - dx * along).powi(2) + (y - a.1 - dy * along).powi(2) <= radius * radius
                };
                points.first().is_some_and(|&p| near(p, p)) || points.windows(2).any(|pair| near(pair[0], pair[1]))
            }
        }
    }
}

/// The best JPEG quality that fits the size limit.
pub(crate) fn encode(tools: &Tools, (width, height): (usize, usize), raw: &Path, target: &Path) -> Result<(), String> {
    // FFmpeg cannot write more than about 170 MP with full color detail.
    let pixels = if width * height > 150_000_000 { "yuvj422p" } else { "yuvj444p" };
    for quality in 1..=5 {
        let mut ffmpeg = command(&tools.ffmpeg);
        ffmpeg.args(["-v", "error", "-nostdin", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s"]);
        ffmpeg.arg(format!("{width}x{height}")).arg("-i").arg(raw);
        ffmpeg.args(["-vf", &format!("scale=flags=accurate_rnd+full_chroma_int:out_range=full,format={pixels}"), "-c:v", "mjpeg"]);
        ffmpeg.args(["-flags:v", "+bitexact", "-fflags", "+bitexact", "-huffman", "optimal", "-qmin", "1", "-q:v", &quality.to_string()]);
        ffmpeg.args(["-f", "image2", "-update", "1", "-frames:v", "1"]).arg(target);
        run(&mut ffmpeg, None, "FFmpeg")?;
        if fs::metadata(target).map_err(|e| format!("Could not save the photo: {e}"))?.len() <= MAX_BYTES {
            break;
        }
    }
    Ok(())
}

/// Date, camera, place and color profile come from the original. Its small built-in previews do not,
/// because they still show what was removed. `srgb` is a file with another color profile.
pub(crate) fn copy_tags(
    tools: &Tools,
    original: &Path,
    target: &Path,
    (width, height): (usize, usize),
    srgb: Option<&Path>,
) -> Result<(), String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut args = ["-overwrite_original", "-m", "-tagsfromfile"].map(String::from).to_vec();
    args.push(path(original));
    args.extend(["-all:all", "--IFD1:all", "--MPF:all", "--Preview:all", "--PhotoshopThumbnail"].map(String::from));
    args.extend(["--ThumbnailImage", "--PreviewImage", "--JpgFromRaw", "--XMP-xmp:Thumbnails", "--Orientation"].map(String::from));
    match srgb {
        Some(profile) => {
            args.push("--ExifIFD:ColorSpace".into());
            args.push("--InteropIFD:all".into());
            args.push(format!("-icc_profile<={}", path(profile)));
            args.push("-ExifIFD:ColorSpace#=1".into());
        }
        None => args.push("-icc_profile".into()),
    }
    args.push(format!("-ExifIFD:ExifImageWidth={width}"));
    args.push(format!("-ExifIFD:ExifImageHeight={height}"));
    args.push("-IFD0:Orientation#=1".into());
    args.push(path(target));
    tools.exiftool(&args).map(|_| ())
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn a_photo_from_a_200_mp_phone_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let (raw, target) = (dir.path().join("raw"), dir.path().join("a.jpg"));
        fs::File::create(&raw).unwrap().set_len(16320 * 12240 * 3).unwrap();
        encode(&Tools::locate(Path::new(".")), (16320, 12240), &raw, &target).unwrap();
        assert!(fs::metadata(&target).unwrap().len() > 100_000);
    }
}
