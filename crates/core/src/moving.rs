//! Removing and blurring a place that moves through a clip.
//!
//! The place is followed from frame to frame. To remove it, one frame is filled in like a photo,
//! and that piece is laid over all the others, moved and lit to fit. This way it does not flicker.
//!
//! Dust on the sensor stays in one place while everything behind it moves, so there is no such piece. But dust
//! only takes some light away: many frames together show how much, and each frame gets that light back.

use crate::dust::{self, Spot};
use crate::fill::{self, Picture, Rect};
use crate::preview;
use crate::retouch::{Effect, FOLDER};
use crate::scan::{MediaFile, UNFINISHED, new_name};
use crate::tools::{self, PROGRESS, Progress, Tools, command, run_with_warnings};
use crate::track::{Gray, Move, Tracker};
use crate::trim;
use crate::write::rename;
use std::fs;
use std::io::{Read, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Frames are followed at up to this many pixels on the longer side.
const FOLLOW_SIDE: usize = 2048;
/// Going backwards, frames are read in groups of this size.
const GROUP: usize = 40;
/// This many frames from the whole clip show where dust is.
const SAMPLES: usize = 40;
/// A spot of dust with its soft edge is this many times larger than where it is half as dark as in the middle.
const ROOM: f64 = 2.0;

/// A clip open for retouching.
#[derive(Clone, Debug)]
pub struct Clip {
    path: PathBuf,
    pub width: usize,
    pub height: usize,
    /// When each frame appears, and at the end when the last one disappears.
    pub times: Vec<f64>,
    full_range: bool,
    /// More than 8 bits for a color.
    deep: bool,
    /// How much color it stores: 420, 422 or 444.
    chroma: &'static str,
    /// How it stores colors and their range, as FFmpeg calls them.
    colors: [String; 2],
    /// Frames that can be decoded without any others.
    keys: usize,
}

/// Where the marked place is in each frame, starting with the frame number `first`.
#[derive(Clone, Debug)]
pub struct Track {
    pub first: usize,
    pub moves: Vec<Move>,
}

/// A marked place with what happens to it.
#[derive(Clone, Debug)]
pub struct Mark {
    pub place: Rect,
    pub track: Track,
    pub cover: Cover,
}

#[derive(Clone, Debug)]
pub enum Cover {
    Blur,
    /// The piece without the thing that was there.
    Patch(Patch),
    /// The light that dust takes away.
    Shade(Shade),
}

#[derive(Clone, Debug)]
pub struct Patch {
    /// From the marked frame to the frame that the piece comes from.
    from: Move,
    x: f64,
    y: f64,
    /// Every next one is half the size. Colors are brightness and two differences, not RGB.
    sizes: Vec<Picture>,
}

/// How much light gets through dust in each pixel of the place, 1 being all of it.
#[derive(Clone, Debug)]
pub struct Shade {
    width: usize,
    height: usize,
    data: Vec<f32>,
}

/// A part of the frame to decode. One pixel of the result is a square of `step` pixels.
#[derive(Clone, Copy, Debug)]
struct Part {
    area: Rect,
    step: usize,
}

impl Part {
    fn size(&self) -> (usize, usize) {
        (self.area.width / self.step, self.area.height / self.step)
    }
}

/// Frames coming out of FFmpeg. Parts lie one under another.
struct Frames {
    child: Child,
    out: ChildStdout,
    data: Vec<u8>,
}

impl Frames {
    fn next(&mut self) -> Option<&[u8]> {
        self.out.read_exact(&mut self.data).ok().map(|()| self.data.as_slice())
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn unreadable() -> String {
    "This clip cannot be read. It may be damaged.".into()
}

impl Clip {
    pub fn open(tools: &Tools, path: &Path) -> Result<Self, String> {
        let cuts = trim::cuts(tools, path)?;
        let mut ffmpeg = command(&tools.ffmpeg);
        ffmpeg.args(["-hide_banner", "-nostats", "-nostdin", "-i"]).arg(path);
        // The first line of this format says almost everything about the picture, after turning it upright.
        // The filter says the rest.
        ffmpeg.args(["-map", "0:v:0", "-vf", "showinfo", "-frames:v", "1", "-strict", "-1", "-f", "yuv4mpegpipe", "-"]);
        let (text, notes) = run_with_warnings(&mut ffmpeg, None, "FFmpeg").map_err(|_| unreadable())?;
        let head = text.lines().next().unwrap_or_default();
        let find = |key: &str| head.split(' ').find_map(|part| part.strip_prefix(key));
        let number = |key: &str| find(key).and_then(|v| v.parse::<usize>().ok()).filter(|&v| v >= 16);
        let (width, height) = number("W").zip(number("H")).ok_or_else(unreadable)?;
        let colors = find("C").unwrap_or_default();
        let note = |key: &str| notes.split_whitespace().find_map(|part| part.strip_prefix(key)).unwrap_or("unknown").to_string();
        Ok(Self {
            path: path.to_path_buf(),
            width,
            height,
            times: cuts.frames,
            keys: cuts.starts.len(),
            full_range: find("XCOLORRANGE=") == Some("FULL") || colors.contains("jpeg") && !head.contains("XCOLORRANGE=LIMITED"),
            deep: colors.contains("p1"),
            chroma: ["422", "444"].into_iter().find(|kind| colors.starts_with(kind)).unwrap_or("420"),
            colors: ["color_space:", "color_range:"].map(note),
        })
    }

    pub fn count(&self) -> usize {
        self.times.len().saturating_sub(1)
    }

    /// Number of the frame on the screen at `time`.
    pub fn frame_at(&self, time: f64) -> usize {
        self.times.partition_point(|&t| t <= time + 0.0005).saturating_sub(1).min(self.count().saturating_sub(1))
    }

    /// Decodes some frames. One pixel of the result is a square of `step` pixels.
    fn read(&self, tools: &Tools, frames: Range<usize>, step: usize, format: &str) -> Result<Frames, String> {
        self.read_parts(tools, frames, &[self.whole(step)], format)
    }

    fn whole(&self, step: usize) -> Part {
        Part { area: Rect { x: 0, y: 0, width: self.width / step * step, height: self.height / step * step }, step }
    }

    fn read_parts(&self, tools: &Tools, frames: Range<usize>, parts: &[Part], format: &str) -> Result<Frames, String> {
        let mut ffmpeg = command(&tools.ffmpeg);
        if frames.start > 0 {
            let before = (self.times[frames.start - 1] + self.times[frames.start]) / 2.0;
            ffmpeg.args(["-ss", &format!("{before:.6}")]);
        }
        self.decode(ffmpeg, "", frames.len(), parts, format)
    }

    /// Calls `see` with up to `SAMPLES` frames from the whole clip.
    fn sample(&self, tools: &Tools, parts: &[Part], format: &str, progress: Progress, mut see: impl FnMut(&[u8])) -> Result<(), String> {
        let mut ffmpeg = command(&tools.ffmpeg);
        let few = self.keys < SAMPLES / 2;
        if !few {
            ffmpeg.args(["-skip_frame", "nokey"]);
        }
        let all = if few { self.count() } else { self.keys };
        let every = all.div_ceil(SAMPLES).max(1);
        let count = all.div_ceil(every);
        let mut frames = self.decode(ffmpeg, &format!("select='not(mod(n,{every}))',"), count, parts, format)?;
        for i in 0..count {
            let Some(data) = frames.next() else {
                return if i == 0 { Err(unreadable()) } else { Ok(()) };
            };
            see(data);
            if !progress((i + 1) as f64 / count as f64) {
                return Err("Stopped.".into());
            }
        }
        Ok(())
    }

    fn decode(&self, mut ffmpeg: Command, select: &str, count: usize, parts: &[Part], format: &str) -> Result<Frames, String> {
        let range = if self.full_range { "full" } else { "limited" };
        let width = parts.iter().map(|part| part.size().0).max().unwrap_or(0);
        let height: usize = parts.iter().map(|part| part.size().1).sum();
        let name = |start: &str| -> String { (0..parts.len()).map(|i| format!("[{start}{i}]")).collect() };
        let mut filter = format!("[0:v:0]{select}split={}{}", parts.len(), name("in"));
        for (i, part) in parts.iter().enumerate() {
            let (Rect { x, y, width: from, height: down }, (w, h)) = (part.area, part.size());
            filter += &format!(
                ";[in{i}]crop={from}:{down}:{x}:{y},scale={w}:{h}:flags=area+accurate_rnd+full_chroma_inp:in_range={range}:out_range={range},\
                 format={format},pad={width}:{h}[out{i}]"
            );
        }
        if parts.len() > 1 {
            filter += &format!(";{}vstack=inputs={}[out0]", name("out"), parts.len());
        }
        ffmpeg.args(["-v", "error", "-nostdin", "-i"]).arg(&self.path);
        ffmpeg.args(["-filter_complex", &filter, "-map", "[out0]", "-fps_mode", "passthrough"]);
        ffmpeg.args(["-frames:v", &count.to_string(), "-f", "rawvideo", "-"]);
        let pixel = match format {
            "gray" => 1,
            "yuv444p" => 3,
            _ => 6,
        };
        let mut child = tools::spawn(ffmpeg.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()))
            .map_err(|e| format!("Could not start FFmpeg: {e}"))?;
        let out = child.stdout.take().ok_or_else(unreadable)?;
        Ok(Frames { child, out, data: vec![0; width * height * pixel] })
    }

    /// The value of black, out of 255.
    fn black(&self) -> f32 {
        if self.full_range { 0.0 } else { 16.0 }
    }

    /// Finds spots left by dust on the sensor. They are in the same place in every frame, so in an average of
    /// many frames they stay, and what moves behind them blends together.
    pub fn dust(&self, tools: &Tools, progress: Progress) -> Result<Vec<Spot>, String> {
        let part = self.whole(self.width.max(self.height).div_ceil(FOLLOW_SIDE).max(1));
        let (width, height) = part.size();
        let (mut sums, mut count) = (vec![0u32; width * height], 0);
        self.sample(tools, &[part], "gray", progress, |data| {
            sums.iter_mut().zip(data).for_each(|(sum, value)| *sum += u32::from(*value));
            count += 1;
        })?;
        let picture = Picture { width, height, data: sums.iter().flat_map(|sum| [((sum + count / 2) / count) as u8; 3]).collect() };
        let step = part.step as f64;
        Ok(dust::find(&picture).into_iter().map(|s| Spot { x: s.x * step, y: s.y * step, radius: s.radius * step }).collect())
    }

    /// Finds out how much light each spot takes away, to give it back in the whole clip.
    pub fn clean(&self, tools: &Tools, spots: &[Spot], progress: Progress) -> Result<Vec<Mark>, String> {
        let spots: Vec<(&Spot, Rect)> = spots.iter().filter_map(|spot| Some((spot, self.around_spot(spot)?))).collect();
        if spots.is_empty() {
            return Err("Mark a place in the clip.".into());
        }
        // How far each pixel is from the middle of the spot, 1 being where it surely ends.
        let far = |spot: &Spot, x: usize, y: usize| ((x as f64 + 0.5 - spot.x).hypot(y as f64 + 0.5 - spot.y) / (ROOM * spot.radius)) as f32;
        let distances: Vec<Vec<f32>> = spots.iter().map(|(spot, place)| {
            (0..place.width * place.height).map(|i| {
                let (x, y) = (place.x + i % place.width, place.y + i / place.width);
                let own = far(spot, x, y);
                // Another spot takes care of what is closer to it.
                if spots.iter().any(|(other, _)| far(other, x, y) < own) { f32::INFINITY } else { own }
            }).collect()
        }).collect();
        let parts: Vec<Part> = spots.iter().map(|(_, place)| self.closeup(*place, Light::reach(*place) + 2.0)).collect();
        let mut sums: Vec<_> = distances.iter().map(|list| (vec![0.0f32; list.len()], 0.0f32)).collect();
        let black = self.black();
        self.sample(tools, &parts, "yuv444p10le", progress, |data| {
            for (i, view) in Now::all(&parts, data).iter().enumerate() {
                let (place, distances, (sum, total)) = (spots[i].1, &distances[i], &mut sums[i]);
                let light = Light::new(place, &Move::NONE, None, view);
                let missing: Vec<f32> = (0..sum.len()).map(|i| {
                    let (x, y) = (i % place.width, i / place.width);
                    let seen = view.at((place.x + x) as f64, (place.y + y) as f64).map_or(0.0, |color| color[0]);
                    let (u, v) = ((x as f32 + 0.5) / place.width as f32, (y as f32 + 0.5) / place.height as f32);
                    ((seen - black).max(1.0) / (light.at(u, v)[0] - black).max(1.0)).ln()
                }).collect();
                // Where there is no dust, nothing should be missing. A frame with something else there tells little.
                let clear = missing.iter().zip(distances).filter(|(_, far)| (0.8..f32::MAX).contains(*far));
                let (wrong, count) = clear.fold((0.0, 0.0), |(sum, count), (v, _)| (sum + v * v, count + 1.0));
                let weight = 1.0 / (wrong / f32::max(count, 1.0) + 1e-5);
                sum.iter_mut().zip(&missing).for_each(|(sum, v)| *sum += weight * v);
                *total += weight;
            }
        })?;
        let shades = spots.iter().zip(&distances).zip(sums).map(|((&(_, place), distances), (mut sum, total))| {
            sum.iter_mut().for_each(|v| *v /= total);
            let cover = Cover::Shade(Shade::new(place, &sum, distances));
            Mark { place, track: Track { first: 0, moves: vec![Move::NONE; self.count()] }, cover }
        });
        Ok(shades.collect())
    }

    /// A square with enough room for the soft edge of a spot.
    fn around_spot(&self, spot: &Spot) -> Option<Rect> {
        let half = (spot.radius * ROOM).min(200.0);
        let side = |center: f64, size: usize| {
            let low = (center - half).max(0.0) as usize / 2 * 2;
            (low, ((center + half).max(0.0) as usize).next_multiple_of(2).min(size / 2 * 2).saturating_sub(low))
        };
        let ((x, width), (y, height)) = (side(spot.x, self.width), side(spot.y, self.height));
        (width >= 4 && height >= 4).then_some(Rect { x, y, width, height })
    }

    /// A place with some room around it, in full size.
    fn closeup(&self, place: Rect, margin: f64) -> Part {
        let margin = margin.ceil() as usize;
        let side = |start: usize, length: usize, size: usize| {
            let low = start.saturating_sub(margin) / 2 * 2;
            (low, (start + length + margin).next_multiple_of(2).min(size / 2 * 2) - low)
        };
        let ((x, width), (y, height)) = (side(place.x, place.width, self.width), side(place.y, place.height, self.height));
        Part { area: Rect { x, y, width, height }, step: 1 }
    }

    /// Follows the place marked in one frame and prepares what will cover it.
    pub fn mark(&self, tools: &Tools, effect: Effect, frame: usize, place: Rect, progress: Progress) -> Result<Mark, String> {
        let track = self.follow(tools, frame.min(self.count().saturating_sub(1)), place, progress)?;
        let cover = match effect {
            Effect::Blur => Cover::Blur,
            Effect::Remove => Cover::Patch(self.patch(tools, place, &track)?),
        };
        Ok(Mark { place, track, cover })
    }

    /// Follows the place marked in frame `marked` in both directions, until it leaves the frame or
    /// can no longer be recognized.
    fn follow(&self, tools: &Tools, marked: usize, place: Rect, progress: Progress) -> Result<Track, String> {
        let step = self.width.max(self.height).div_ceil(FOLLOW_SIDE).max(place.width.max(place.height) / 400).max(1);
        let (width, height) = (self.width / step, self.height / step);
        let small = |v: usize| (v as f64) / step as f64 - 0.5;
        let corners = [small(place.x), small(place.y), small(place.x + place.width), small(place.y + place.height)];
        let gray = |data: &[u8]| Gray { width, height, data: data.to_vec() };
        let first = self.read(tools, marked..marked + 1, step, "gray")?.next().map(gray).ok_or_else(unreadable)?;
        let start = || Tracker::new(&first, corners).ok_or("This place is too small to follow. Mark a larger one.");
        let done = AtomicUsize::new(0);
        let go_on = || progress(done.fetch_add(1, Ordering::Relaxed) as f64 / self.count().max(1) as f64);

        let (before, after) = std::thread::scope(|scope| {
            let before = scope.spawn(|| -> Result<Vec<Move>, String> {
                let (mut tracker, mut moves) = (start()?, Vec::new());
                let mut end = marked;
                while end > 0 {
                    let group = end.saturating_sub(GROUP)..end;
                    end = group.start;
                    let mut frames = self.read(tools, group, step, "gray")?;
                    let mut list = Vec::new();
                    while let Some(data) = frames.next() {
                        list.push(gray(data));
                    }
                    for frame in list.iter().rev() {
                        let Some(found) = tracker.follow(frame).filter(|_| go_on()) else { return Ok(moves) };
                        moves.push(found.scaled(step as f64));
                    }
                }
                Ok(moves)
            });
            let after = (|| -> Result<Vec<Move>, String> {
                let (mut tracker, mut moves) = (start()?, Vec::new());
                if marked + 1 < self.count() {
                    let mut frames = self.read(tools, marked + 1..self.count(), step, "gray")?;
                    while let Some(data) = frames.next() {
                        let Some(found) = tracker.follow(&gray(data)).filter(|_| go_on()) else { break };
                        moves.push(found.scaled(step as f64));
                    }
                }
                Ok(moves)
            })();
            (before.join().unwrap_or_else(|_| Err(unreadable())), after)
        });
        let mut moves = before?;
        let first = marked - moves.len();
        moves.reverse();
        moves.push(Move::NONE);
        moves.extend(after?);
        Ok(Track { first, moves })
    }

    /// Fills the place in, in the frame where it is the largest.
    fn patch(&self, tools: &Tools, place: Rect, track: &Track) -> Result<Patch, String> {
        let (w, h) = (self.width as f64, self.height as f64);
        let inside = |m: &Move| corners(place, 0.0).iter().all(|&(x, y)| {
            let (x, y) = m.point(x, y);
            x >= 0.0 && y >= 0.0 && x < w && y < h
        });
        let best = track.moves.iter().enumerate().filter(|(_, m)| inside(m)).max_by(|a, b| a.1.zoom().total_cmp(&b.1.zoom()));
        // A little larger is not worth it: the user picked the marked frame because it looks good.
        let marked = track.moves.iter().position(|m| *m == Move::NONE).unwrap_or(0);
        let (index, from) = best.filter(|(_, m)| m.zoom() > 1.2).unwrap_or((marked, &Move::NONE));

        let number = track.first + index;
        let mut frames = self.read(tools, number..number + 1, 1, "yuv444p")?;
        let planes = frames.next().ok_or_else(unreadable)?;
        let size = self.width * self.height;
        let marked = around(place, from, 0.0, self.width, self.height).ok_or("Mark a place in the clip.")?;
        let margin = (marked.width.max(marked.height) * 3 / 2).max(120);
        let (x, y) = (marked.x.saturating_sub(margin), marked.y.saturating_sub(margin));
        let width = (marked.x + marked.width + margin).min(self.width) - x;
        let height = (marked.y + marked.height + margin).min(self.height) - y;
        let mut picture = Picture { width, height, data: Vec::with_capacity(width * height * 3) };
        let mut mask = Vec::with_capacity(width * height);
        let back = from.back();
        for row in y..y + height {
            for column in x..x + width {
                let i = row * self.width + column;
                picture.data.extend([planes[i], planes[size + i], planes[2 * size + i]]);
                let (u, v) = back.point(column as f64, row as f64);
                mask.push(outside(place, u, v) <= 0.0);
            }
        }
        fill::remove(&mut picture, &mask)?;
        let mut sizes = vec![picture];
        while sizes.len() < 5 && sizes[sizes.len() - 1].width.min(sizes[sizes.len() - 1].height) >= 16 {
            sizes.push(half(&sizes[sizes.len() - 1]));
        }
        Ok(Patch { from: *from, x: x as f64, y: y as f64, sizes })
    }

    /// Saves a new clip with the marks covered and returns its path relative to `source`.
    pub fn save(&self, tools: &Tools, file: &MediaFile, source: &Path, marks: &[Mark], progress: Progress) -> Result<PathBuf, String> {
        let folder = source.join(FOLDER);
        fs::create_dir_all(&folder).map_err(|e| format!("Could not create the Retouched folder: {e}"))?;
        let name = new_name(&folder, &file.rel, "edit");
        let partial = folder.join(format!("{UNFINISHED}{name}"));
        let result = self.lay_over(tools, marks, trim::encoder(tools, &self.path)?, &partial, progress).and_then(|()| {
            if trim::cuts(tools, &partial)?.frames.len() != self.times.len() {
                return Err("The check after saving failed: some frames are missing.".into());
            }
            rename(&partial, &folder.join(&name)).map_err(|e| format!("Could not save the clip: {e}"))
        });
        if result.is_err() {
            let _ = fs::remove_file(&partial);
        }
        result.map(|()| Path::new(FOLDER).join(name))
    }

    /// Shows the marks on `copy`, which is a smaller copy of this clip.
    pub fn draft(&self, tools: &Tools, copy: &Path, marks: &[Mark], target: &Path) -> Result<(), String> {
        let small = Self::open(tools, copy)?;
        let by = small.width as f64 / self.width as f64;
        let marks: Vec<Mark> = marks.iter().map(|mark| mark.resized(by)).collect();
        small.lay_over(tools, &marks, preview::PLAYABLE, target, &|_| true)
    }

    fn lay_over(&self, tools: &Tools, marks: &[Mark], encoder: &[&str], target: &Path, progress: Progress) -> Result<(), String> {
        // One layer, large enough for all the places in all the frames.
        let edge = |mark: &Mark| feather(mark.place);
        let areas = marks.iter().flat_map(|mark| {
            mark.track.moves.iter().filter_map(move |m| around(mark.place, m, edge(mark) * m.zoom() + 1.0, self.width, self.height))
        });
        let area = areas
            .reduce(|a, b| {
                let (x, y) = (a.x.min(b.x), a.y.min(b.y));
                Rect { x, y, width: (a.x + a.width).max(b.x + b.width) - x, height: (a.y + a.height).max(b.y + b.height) - y }
            })
            .ok_or("Mark a place in the clip.")?;
        let (x, y) = (area.x / 2 * 2, area.y / 2 * 2);
        let area = Rect {
            x,
            y,
            width: (area.x + area.width - x).next_multiple_of(2),
            height: (area.y + area.height - y).next_multiple_of(2),
        };

        let count = self.count();
        let (start, end) = (self.times[0], self.times[count - 1]);
        // The layer has even spacing in time, so that no two frames of the clip share one of its pictures.
        let even = (end - start) / (count.max(2) - 1) as f64;
        let steady = (0..count).all(|i| (self.times[i] - start - i as f64 * even).abs() < even * 0.4);
        let least = self.times[..count].windows(2).map(|pair| pair[1] - pair[0]).fold(f64::MAX, f64::min);
        let gap = if count < 2 { 1.0 } else if steady { even } else { least.max(0.002) };

        // Both pictures have to store colors the same way. Otherwise the whole clip would be converted.
        let [space, range] = &self.colors;
        let mut ffmpeg = command(&tools.ffmpeg);
        ffmpeg.args(PROGRESS).args(["-v", "error", "-y", "-i"]).arg(&self.path);
        ffmpeg.args(["-f", "rawvideo", "-pix_fmt", if self.deep { "yuva420p10le" } else { "yuva420p" }]);
        ffmpeg.args(["-color_range", range, "-colorspace", space]);
        ffmpeg.args(["-s", &format!("{}x{}", area.width, area.height), "-framerate", "25", "-i", "pipe:0", "-filter_complex"]);
        // Half a gap early, so that rounding never picks the neighbor.
        let (chroma, deep) = (self.chroma, if self.deep { "p10" } else { "" });
        ffmpeg.arg(format!(
            "[1:v]settb=1/1000000,setpts='({start:.7}+(N-0.5)*{gap:.9})*1000000'[layer];\
             [0:v:0][layer]overlay=x={}:y={}:format=yuv{chroma}{deep}:eof_action=pass:repeatlast=0,format={}[out]",
            area.x,
            area.y,
            // Otherwise it could keep the transparency, and encoders do not take that.
            if self.deep { format!("yuv{chroma}p10le") } else { format!("yuv{chroma}p") }
        ));
        // Only the first sound track: the second one of new iPhones is in a format that FFmpeg does not know.
        ffmpeg.args(["-map", "[out]", "-map", "0:a:0?", "-c:a", "copy", "-map_metadata", "0", "-movflags", "+faststart"]);
        ffmpeg.args(["-fps_mode", "passthrough", "-enc_time_base", "1:120000"]);
        ffmpeg.args(encoder).arg(target);
        let mut child = tools::start(ffmpeg.stdin(Stdio::piped()))?;
        let mut pipe = child.stdin.take().ok_or_else(unreadable)?;

        let first = marks.iter().map(|m| m.track.first).min().unwrap_or(0);
        let last = marks.iter().map(|m| m.track.first + m.track.moves.len()).max().unwrap_or(0).min(count);
        // Every frame at half the size, and dust in full size.
        let dusty = marks.iter().filter(|mark| matches!(mark.cover, Cover::Shade(_)));
        let parts: Vec<Part> = [self.whole(2)].into_iter().chain(dusty.map(|mark| self.closeup(mark.place, feather(mark.place) + 2.0))).collect();
        let draw = move || -> Result<(), String> {
            let mut layer = Layer::new(area, self.deep, self.black());
            let mut frames = None;
            let mut shown = usize::MAX;
            for slot in 0.. {
                let time = start + (slot as f64 - 0.5) * gap;
                let index = self.times[..count].partition_point(|&t| t < time);
                if index >= last {
                    break;
                }
                if index != shown {
                    shown = index;
                    layer.clear();
                    if index >= first {
                        if frames.is_none() {
                            frames = Some(self.read_parts(tools, first..last, &parts, "yuv444p10le")?);
                        }
                        let data = frames.as_mut().and_then(Frames::next).ok_or_else(unreadable)?;
                        let views = Now::all(&parts, data);
                        let mut close = views[1..].iter();
                        for mark in marks {
                            let view = if let Cover::Shade(_) = mark.cover { close.next() } else { None };
                            if let Some(at) = index.checked_sub(mark.track.first).and_then(|i| mark.track.moves.get(i)) {
                                layer.cover(mark, at, &views[0], view, self.width, self.height);
                            }
                        }
                    }
                }
                // It ends early when FFmpeg fails or is stopped.
                if pipe.write_all(&layer.data).is_err() {
                    return Ok(());
                }
            }
            // A picture is shown only until the next one, so the last one needs an empty one after it.
            layer.clear();
            let _ = pipe.write_all(&layer.data);
            Ok(())
        };
        std::thread::scope(|threads| {
            let drawing = threads.spawn(draw);
            let saved = tools::watch(child, count, progress);
            drawing.join().map_err(|_| unreadable())?.and(saved)
        })
    }
}

impl Mark {
    /// The same mark on a copy of the clip that is `by` times larger.
    fn resized(&self, by: f64) -> Self {
        let side = |start: usize, length: usize| {
            let [low, high] = [start, start + length].map(|v| (v as f64 * by).round() as usize);
            (low, (high - low).max(1))
        };
        let (x, width) = side(self.place.x, self.place.width);
        let (y, height) = side(self.place.y, self.place.height);
        let moves = self.track.moves.iter().map(|m| m.scaled(by)).collect();
        let cover = match &self.cover {
            Cover::Blur => Cover::Blur,
            Cover::Shade(shade) => Cover::Shade(shade.clone()),
            Cover::Patch(patch) => {
                let larger = Move([1.0 / by, 0.0, 0.5 / by - 0.5, 0.0, 1.0 / by, 0.5 / by - 0.5]);
                Cover::Patch(Patch { from: larger.then(&patch.from), ..patch.clone() })
            }
        };
        Self { place: Rect { x, y, width, height }, track: Track { first: self.track.first, moves }, cover }
    }
}

/// Distance from the place, zero on its edge and negative inside.
fn outside(place: Rect, x: f64, y: f64) -> f64 {
    let (half_w, half_h) = (place.width as f64 / 2.0, place.height as f64 / 2.0);
    let dx = (x + 0.5 - place.x as f64 - half_w).abs() - half_w;
    let dy = (y + 0.5 - place.y as f64 - half_h).abs() - half_h;
    if dx > 0.0 && dy > 0.0 { dx.hypot(dy) } else { dx.max(dy) }
}

/// Width of the soft edge.
fn feather(place: Rect) -> f64 {
    (place.width.min(place.height) as f64 * 0.05).clamp(2.0, 8.0)
}

fn corners(place: Rect, by: f64) -> [(f64, f64); 4] {
    let (l, t) = (place.x as f64 - 0.5 - by, place.y as f64 - 0.5 - by);
    let (r, b) = (l + place.width as f64 + 2.0 * by, t + place.height as f64 + 2.0 * by);
    [(l, t), (r, t), (r, b), (l, b)]
}

/// The pixels of a frame that the moved place takes up.
fn around(place: Rect, at: &Move, margin: f64, width: usize, height: usize) -> Option<Rect> {
    let points = corners(place, 0.0).map(|(x, y)| at.point(x, y));
    let side = |values: [f64; 4], limit: usize| {
        let low = values.iter().fold(f64::MAX, |a, &b| a.min(b)) - margin;
        let high = values.iter().fold(f64::MIN, |a, &b| a.max(b)) + margin;
        (low.floor().max(0.0) as usize, (high.ceil().max(-1.0) + 1.0).min(limit as f64) as usize)
    };
    let (left, right) = side(points.map(|p| p.0), width);
    let (top, bottom) = side(points.map(|p| p.1), height);
    (right > left && bottom > top).then(|| Rect { x: left, y: top, width: right - left, height: bottom - top })
}

fn half(big: &Picture) -> Picture {
    let (width, height) = (big.width / 2, big.height / 2);
    let mut data = Vec::with_capacity(width * height * 3);
    for y in 0..height {
        for x in 0..width {
            for c in 0..3 {
                let at = |dx: usize, dy: usize| u16::from(big.data[((2 * y + dy) * big.width + 2 * x + dx) * 3 + c]);
                data.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
            }
        }
    }
    Picture { width, height, data }
}

/// A decoded part of the current frame.
struct Now<'a> {
    part: Part,
    width: usize,
    height: usize,
    /// Pixels in a row, rows of all the parts, and the first row of this one.
    stride: usize,
    rows: usize,
    top: usize,
    data: &'a [u8],
}

impl<'a> Now<'a> {
    fn all(parts: &[Part], data: &'a [u8]) -> Vec<Self> {
        let stride = parts.iter().map(|part| part.size().0).max().unwrap_or(0);
        let rows = parts.iter().map(|part| part.size().1).sum();
        let mut next = 0;
        parts.iter().map(|&part| {
            let ((width, height), top) = (part.size(), next);
            next += height;
            Self { part, width, height, stride, rows, top, data }
        }).collect()
    }

    /// Color at a place given in pixels of the whole frame.
    fn at(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        let Part { area, step } = self.part;
        let side = |v: f64, start: usize| (v - start as f64 + 0.5) / step as f64 - 0.5;
        let (x, y) = (side(x, area.x), side(y, area.y));
        if !(x >= -0.5 && y >= -0.5 && x <= self.width as f64 - 0.5 && y <= self.height as f64 - 0.5) {
            return None;
        }
        let (x, y) = (x.clamp(0.0, self.width as f64 - 1.001), y.clamp(0.0, self.height as f64 - 1.001));
        let (left, top) = (x as usize, y as usize);
        let (dx, dy) = ((x - left as f64) as f32, (y - top as f64) as f32);
        Some([0, 1, 2].map(|plane| {
            let value = |x: usize, y: usize| {
                let i = ((plane * self.rows + self.top + y) * self.stride + x) * 2;
                f32::from(u16::from_le_bytes([self.data[i], self.data[i + 1]])) / 4.0
            };
            let upper = value(left, top) * (1.0 - dx) + value(left + 1, top) * dx;
            let lower = value(left, top + 1) * (1.0 - dx) + value(left + 1, top + 1) * dx;
            upper * (1.0 - dy) + lower * dy
        }))
    }
}

impl Shade {
    /// `missing` is the logarithm of light that gets through, `distances` how far from the middle of the spot it is.
    fn new(place: Rect, missing: &[f32], distances: &[f32]) -> Self {
        let Rect { width, height, .. } = place;
        // Dust is soft. Smaller details come from noise and from what was behind it.
        let near = width.min(height) / 40;
        let smooth = |i: usize| {
            let (x, y) = (i % width, i / width);
            let (mut sum, mut count) = (0.0, 0.0);
            for row in y.saturating_sub(near)..(y + near + 1).min(height) {
                for column in x.saturating_sub(near)..(x + near + 1).min(width) {
                    sum += missing[row * width + column];
                    count += 1.0;
                }
            }
            // It fades out towards the edge.
            let fade = ((1.0 - distances[i]) / 0.25).clamp(0.0, 1.0);
            (sum / count * fade).exp().clamp(0.05, 1.0)
        };
        Self { width, height, data: (0..width * height).map(smooth).collect() }
    }

    /// The value at a point of the place, from 0 to 1 across and down.
    fn at(&self, u: f64, v: f64) -> f32 {
        let side = |at: f64, size: usize| (at * size as f64 - 0.5).clamp(0.0, size as f64 - 1.001);
        let (x, y) = (side(u, self.width), side(v, self.height));
        let (left, top) = (x as usize, y as usize);
        let (dx, dy) = ((x - left as f64) as f32, (y - top as f64) as f32);
        let value = |x: usize, y: usize| self.data[y * self.width + x];
        let upper = value(left, top) * (1.0 - dx) + value(left + 1, top) * dx;
        let lower = value(left, top + 1) * (1.0 - dx) + value(left + 1, top + 1) * dx;
        upper * (1.0 - dy) + lower * dy
    }
}

impl Patch {
    /// Color for a point of the marked frame, when one pixel there takes up `zoom` pixels on the screen.
    fn at(&self, x: f64, y: f64, zoom: f64) -> [f32; 3] {
        let (x, y) = self.from.point(x, y);
        let shrunk = (self.from.zoom() / zoom).max(1.0);
        let level = (shrunk.log2().round() as usize).min(self.sizes.len() - 1);
        let pixel = f64::from(1u32 << level);
        let picture = &self.sizes[level];
        sharp(picture, (x - self.x + 0.5) / pixel - 0.5, (y - self.y + 0.5) / pixel - 0.5)
    }
}

/// Color between pixels, keeping the details (Catmull and Rom).
fn sharp(picture: &Picture, x: f64, y: f64) -> [f32; 3] {
    let (x, y) = (x.clamp(0.0, picture.width as f64 - 1.0), y.clamp(0.0, picture.height as f64 - 1.0));
    let (left, top) = (x.floor(), y.floor());
    let weights = |t: f32| {
        let (t2, t3) = (t * t, t * t * t);
        [-0.5 * t + t2 - 0.5 * t3, 1.0 - 2.5 * t2 + 1.5 * t3, 0.5 * t + 2.0 * t2 - 1.5 * t3, -0.5 * t2 + 0.5 * t3]
    };
    let (across, down) = (weights((x - left) as f32), weights((y - top) as f32));
    let mut color = [0.0; 3];
    for (j, wy) in down.iter().enumerate() {
        let row = (top as isize + j as isize - 1).clamp(0, picture.height as isize - 1) as usize;
        for (i, wx) in across.iter().enumerate() {
            let column = (left as isize + i as isize - 1).clamp(0, picture.width as isize - 1) as usize;
            let at = (row * picture.width + column) * 3;
            for (sum, value) in color.iter_mut().zip(&picture.data[at..at + 3]) {
                *sum += wy * wx * f32::from(*value);
            }
        }
    }
    color
}

/// Samples of light along each side of the place.
const SIDE: usize = 16;

/// How much lighter the frame is than the patch, or than nothing, all around the place, starting in the top left corner.
struct Light(Vec<[f32; 3]>);

impl Light {
    /// How far around the place it looks.
    fn reach(place: Rect) -> f64 {
        (place.width.min(place.height) as f64 * 0.1).clamp(4.0, 40.0)
    }

    fn new(place: Rect, at: &Move, patch: Option<&Patch>, now: &Now) -> Self {
        const DEPTH: usize = 5;
        let (left, top, w, h) = (place.x as f64 - 0.5, place.y as f64 - 0.5, place.width as f64, place.height as f64);
        let reach = Self::reach(place);
        let mut seen = Vec::with_capacity(4 * SIDE);
        for i in 0..4 * SIDE {
            let mut sum = ([0.0; 3], 0.0);
            for j in 0..4 {
                let along = ((i % SIDE) as f64 + (f64::from(j) + 0.5) / 4.0) / SIDE as f64;
                for k in 0..DEPTH {
                    let out = reach * (k as f64 + 1.0) / DEPTH as f64;
                    let (x, y) = match i / SIDE {
                        0 => (left + along * w, top - out),
                        1 => (left + w + out, top + along * h),
                        2 => (left + (1.0 - along) * w, top + h + out),
                        _ => (left - out, top + (1.0 - along) * h),
                    };
                    let (sx, sy) = at.point(x, y);
                    let Some(real) = now.at(sx, sy) else { continue };
                    let (miss, weight) = patch.map_or((real, 1.0), |patch| {
                        let drawn = patch.at(x, y, at.zoom() / 2.0);
                        let miss = [0, 1, 2].map(|c| real[c] - drawn[c]);
                        // Something in front of the place is not a change of light.
                        (miss, 1.0 / (1.0 + (miss[0].abs().max(miss[1].abs()).max(miss[2].abs()) / 10.0).powi(4)))
                    });
                    (0..3).for_each(|c| sum.0[c] += weight * miss[c]);
                    sum.1 += weight;
                }
            }
            seen.push(sum);
        }
        // Light changes slowly along the edge.
        let smooth = |i: usize| {
            let mut sum = ([0.0; 3], 0.001);
            for (j, (color, weight)) in seen.iter().enumerate() {
                let far = i.abs_diff(j).min(4 * SIDE - i.abs_diff(j)) as f32;
                let near = (-far * far / 18.0).exp();
                (0..3).for_each(|c| sum.0[c] += near * color[c]);
                sum.1 += near * weight;
            }
            sum.0.map(|v| v / sum.1)
        };
        Self((0..4 * SIDE).map(smooth).collect())
    }

    /// Light at a point inside, from 0 to 1 across and down.
    fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let (u, v) = (u.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        let edge = |side: usize, along: f32| {
            let at = (side * SIDE) as f32 + along * SIDE as f32 - 0.5;
            let low = at.floor();
            let pick = |i: f32| self.0[(i as isize).rem_euclid(4 * SIDE as isize) as usize];
            let (a, b, t) = (pick(low), pick(low + 1.0), at - low);
            [0, 1, 2].map(|c| a[c] + (b[c] - a[c]) * t)
        };
        let (up, right, down, left) = (edge(0, u), edge(1, v), edge(2, 1.0 - u), edge(3, 1.0 - v));
        let (tl, tr, br, bl) = (edge(0, 0.0), edge(1, 0.0), edge(2, 0.0), edge(3, 0.0));
        [0, 1, 2].map(|c| {
            (1.0 - v) * up[c] + v * down[c] + (1.0 - u) * left[c] + u * right[c]
                - ((1.0 - u) * (1.0 - v) * tl[c] + u * (1.0 - v) * tr[c] + u * v * br[c] + (1.0 - u) * v * bl[c])
        })
    }
}

/// A few large soft spots of color instead of the place.
struct Blurred {
    columns: usize,
    rows: usize,
    colors: Vec<[f32; 3]>,
}

impl Blurred {
    fn new(place: Rect, at: &Move, now: &Now) -> Self {
        const SAMPLES: usize = 10;
        let (w, h) = (place.width as f64, place.height as f64);
        let cell = w.min(h) / 2.0;
        let (columns, rows) = ((w / cell).round() as usize + 1, (h / cell).round() as usize + 1);
        let mut colors = Vec::with_capacity(columns * rows);
        for i in 0..columns * rows {
            let node = |i: usize, count: usize, size: f64| size * i as f64 / (count - 1) as f64;
            let (x, y) = (node(i % columns, columns, w), node(i / columns, rows, h));
            let mut sum = ([0.0; 3], 0.0);
            for j in 0..SAMPLES * SAMPLES {
                let shift = |j: usize| (j as f64 + 0.5) / SAMPLES as f64 * 2.0 - 1.0;
                let (dx, dy) = (shift(j % SAMPLES), shift(j / SAMPLES));
                let (px, py) = ((x + dx * cell).clamp(0.0, w), (y + dy * cell).clamp(0.0, h));
                let (sx, sy) = at.point(place.x as f64 - 0.5 + px, place.y as f64 - 0.5 + py);
                let Some(color) = now.at(sx, sy) else { continue };
                let weight = (-2.0 * (dx * dx + dy * dy)).exp() as f32;
                (0..3).for_each(|c| sum.0[c] += weight * color[c]);
                sum.1 += weight;
            }
            colors.push((sum.0.map(|v| v / f32::max(sum.1, 1e-6)), sum.1));
        }
        // Parts outside the frame take the color of the rest.
        let known: Vec<[f32; 3]> = colors.iter().filter(|c| c.1 > 0.0).map(|c| c.0).collect();
        let mean = [0, 1, 2].map(|c| known.iter().map(|k| k[c]).sum::<f32>() / known.len().max(1) as f32);
        Self { columns, rows, colors: colors.into_iter().map(|(color, weight)| if weight > 0.0 { color } else { mean }).collect() }
    }

    fn at(&self, u: f32, v: f32) -> [f32; 3] {
        let place = |t: f32, count: usize| {
            let at = t.clamp(0.0, 1.0) * (count - 1) as f32;
            let low = (at as usize).min(count - 2);
            let t = at - low as f32;
            (low, t * t * (3.0 - 2.0 * t))
        };
        let ((x, dx), (y, dy)) = (place(u, self.columns), place(v, self.rows));
        let color = |x: usize, y: usize| self.colors[y * self.columns + x];
        let (a, b, c, d) = (color(x, y), color(x + 1, y), color(x, y + 1), color(x + 1, y + 1));
        [0, 1, 2].map(|i| (a[i] * (1.0 - dx) + b[i] * dx) * (1.0 - dy) + (c[i] * (1.0 - dx) + d[i] * dx) * dy)
    }
}

/// What is laid over the clip: colors and how much they cover.
struct Layer {
    area: Rect,
    deep: bool,
    black: f32,
    /// Planes as FFmpeg wants them: brightness, two differences at half the size, cover.
    data: Vec<u8>,
    /// Drawn since the last clearing.
    drawn: Vec<Rect>,
}

impl Layer {
    fn new(area: Rect, deep: bool, black: f32) -> Self {
        let pixels = area.width * area.height * 5 / 2;
        Self { area, deep, black, data: vec![0; if deep { pixels * 2 } else { pixels }], drawn: Vec::new() }
    }

    fn put(&mut self, at: usize, value: f32) {
        if self.deep {
            let value = (value * 4.0).round().clamp(0.0, 1023.0) as u16;
            self.data[2 * at..2 * at + 2].copy_from_slice(&value.to_le_bytes());
        } else {
            self.data[at] = value.round().clamp(0.0, 255.0) as u8;
        }
    }

    fn clear(&mut self) {
        let size = self.area.width * self.area.height;
        let byte = if self.deep { 2 } else { 1 };
        for place in std::mem::take(&mut self.drawn) {
            for y in place.y..place.y + place.height {
                let start = (size * 3 / 2 + y * self.area.width + place.x) * byte;
                self.data[start..start + place.width * byte].fill(0);
            }
        }
    }

    /// `close` is the place in full size, needed for dust.
    fn cover(&mut self, mark: &Mark, at: &Move, now: &Now, close: Option<&Now>, width: usize, height: usize) {
        let (place, soft, zoom) = (mark.place, feather(mark.place), at.zoom());
        let Some(part) = around(place, at, soft * zoom + 1.0, width, height) else { return };
        // Whole pairs of pixels, because the color planes are half the size.
        let left = (part.x.max(self.area.x) - self.area.x) / 2 * 2;
        let top = (part.y.max(self.area.y) - self.area.y) / 2 * 2;
        let right = (part.x + part.width - self.area.x).next_multiple_of(2).min(self.area.width);
        let bottom = (part.y + part.height - self.area.y).next_multiple_of(2).min(self.area.height);
        let (w, h) = (right - left, bottom - top);
        let back = at.back();
        let patch = if let Cover::Patch(patch) = &mark.cover { Some(patch) } else { None };
        let blurred = if let Cover::Blur = mark.cover { Some(Blurred::new(place, at, now)) } else { None };
        let light = Light::new(place, at, patch, now);
        let shade = if let Cover::Shade(shade) = &mark.cover { Some(shade).zip(close) } else { None };
        let (area, black) = (self.area, self.black);
        let pixel = |x: usize, y: usize| -> ([f32; 3], f32) {
            let (u, v) = back.point((area.x + left + x) as f64, (area.y + top + y) as f64);
            let out = outside(place, u, v);
            if out >= soft {
                return ([0.0; 3], 0.0);
            }
            let (across, down) = ((u + 0.5 - place.x as f64) / place.width as f64, (v + 0.5 - place.y as f64) / place.height as f64);
            let through = shade.map_or(1.0, |(shade, _)| shade.at(across, down));
            if shade.is_some() && (through - 1.0).abs() < 0.003 {
                return ([0.0; 3], 0.0);
            }
            let color = if let Some(blurred) = &blurred {
                blurred.at(across as f32, down as f32)
            } else {
                let (color, more) = (patch.map_or([0.0; 3], |patch| patch.at(u, v, zoom)), light.at(across as f32, down as f32));
                let color = [0, 1, 2].map(|c| color[c] + more[c]);
                match shade.and_then(|(_, close)| close.at(u, v)) {
                    Some(seen) => {
                        let lit = [0, 1, 2].map(|c| {
                            let zero = if c == 0 { black } else { 128.0 };
                            zero + (seen[c] - zero) / through
                        });
                        // Too little light gets through to see what is behind.
                        let trust = ((through - 0.3) / 0.2).clamp(0.0, 1.0);
                        [0, 1, 2].map(|c| color[c] + (lit[c] - color[c]) * trust)
                    }
                    None => color,
                }
            };
            (color, (1.0 - out.max(0.0) / soft) as f32)
        };
        let threads = std::thread::available_parallelism().map_or(2, usize::from).min(8);
        let rows = h.div_ceil(threads).max(1);
        let draw = |from: usize| -> Vec<([f32; 3], f32)> {
            (from * w..(from + rows).min(h) * w).map(|i| pixel(i % w, i / w)).collect()
        };
        let pixels: Vec<_> = std::thread::scope(|scope| {
            let parts: Vec<_> = (0..h).step_by(rows).map(|from| scope.spawn({ let draw = &draw; move || draw(from) })).collect();
            parts.into_iter().map(|part| part.join().unwrap_or_default()).collect()
        });
        let pixels = pixels.concat();
        if pixels.len() != w * h {
            return;
        }
        let size = area.width * area.height;
        for y in 0..h {
            for x in 0..w {
                let (color, cover) = pixels[y * w + x];
                if cover > 0.0 {
                    let i = (top + y) * area.width + left + x;
                    self.put(i, color[0]);
                    self.put(size * 3 / 2 + i, cover * if self.deep { 255.75 } else { 255.0 });
                }
            }
        }
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| pixels[(y + dy) * w + x + dx]);
                let covered = four.iter().filter(|p| p.1 > 0.0).count() as f32;
                if covered > 0.0 {
                    let i = (top + y) / 2 * (area.width / 2) + (left + x) / 2;
                    for c in 1..3 {
                        let mean = four.iter().filter(|p| p.1 > 0.0).map(|p| p.0[c]).sum::<f32>() / covered;
                        self.put(size + (c - 1) * size / 4 + i, mean);
                    }
                }
            }
        }
        self.drawn.push(Rect { x: left, y: top, width: w, height: h });
    }
}
