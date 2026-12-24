//! Fills a marked area with a picture that fits its surroundings, or blurs it. No AI is involved.
//!
//! The area is covered with small patches found elsewhere in the same photo (PatchMatch, Barnes
//! et al. 2009, and the coarse-to-fine scheme of Wexler et al. 2007). It works well on sky, walls,
//! water, grass and other textures. It cannot know what a covered object looked like.

use serde::{Deserialize, Serialize};

const REACH: i32 = 3;
/// Above this many patches, the places found at half the size are only refined.
const FULL_SEARCH: usize = 300_000;

/// Eight-bit RGB, row by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Picture {
    pub fn cut(&self, r: Rect) -> Picture {
        let row = |y: usize| &self.data[((r.y + y) * self.width + r.x) * 3..][..r.width * 3];
        Picture { width: r.width, height: r.height, data: (0..r.height).flat_map(row).copied().collect() }
    }

    pub fn paste(&mut self, part: &Picture, x: usize, y: usize) {
        for (i, row) in part.data.chunks_exact(part.width * 3).enumerate() {
            self.data[((y + i) * self.width + x) * 3..][..row.len()].copy_from_slice(row);
        }
    }
}

/// Which pixels of a picture are marked, in the same order as in the picture.
pub type Mask = Vec<bool>;

pub fn bounds(mask: &[bool], width: usize) -> Option<Rect> {
    let marked = || mask.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| (i % width, i / width));
    let (left, right) = (marked().map(|p| p.0).min()?, marked().map(|p| p.0).max()?);
    let (top, bottom) = (marked().map(|p| p.1).min()?, marked().map(|p| p.1).max()?);
    Some(Rect { x: left, y: top, width: right - left + 1, height: bottom - top + 1 })
}

/// One size of the picture during filling. Colors are floats, so that averaging does not round.
struct Level {
    w: usize,
    h: usize,
    color: Vec<[f32; 3]>,
    hole: Mask,
    /// Centers of patches that touch the hole.
    targets: Vec<usize>,
    /// Centers of patches that lie fully outside it.
    sources: Mask,
    /// A smooth guess of the colors in the hole, used at the smallest size only.
    guess: Option<Vec<[f32; 3]>>,
}

impl Level {
    fn new(w: usize, h: usize, color: Vec<[f32; 3]>, hole: Mask) -> Self {
        let near = grow(&hole, w, h, REACH as usize);
        let inside = |i: usize| {
            let (x, y) = ((i % w) as i32, (i / w) as i32);
            x >= REACH && y >= REACH && x < w as i32 - REACH && y < h as i32 - REACH
        };
        let sources = (0..w * h).map(|i| !near[i] && inside(i)).collect();
        let targets = (0..w * h).filter(|&i| near[i]).collect();
        Self { w, h, color, hole, targets, sources, guess: None }
    }

    fn half(&self) -> Self {
        let (w, h) = (self.w.div_ceil(2), self.h.div_ceil(2));
        let mut color = vec![[0.0; 3]; w * h];
        let mut hole = vec![false; w * h];
        for i in 0..w * h {
            let (x, y) = (i % w * 2, i / w * 2);
            let mut known = 0.0;
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let j = (y + dy).min(self.h - 1) * self.w + (x + dx).min(self.w - 1);
                if !self.hole[j] {
                    known += 1.0;
                    (0..3).for_each(|c| color[i][c] += self.color[j][c]);
                }
            }
            hole[i] = known == 0.0;
            (0..3).for_each(|c| color[i][c] /= f32::max(known, 1.0));
        }
        Self::new(w, h, color, hole)
    }

    /// Difference between the patches around two pixels. Stops once it is above `limit`.
    fn distance(&self, a: usize, b: usize, limit: f32) -> f32 {
        let (ax, ay) = ((a % self.w) as i32, (a / self.w) as i32);
        let mut sum = 0.0;
        for dy in -REACH..=REACH {
            let y = ay + dy;
            if y < 0 || y >= self.h as i32 {
                continue;
            }
            let from = (-REACH).max(-ax);
            let to = REACH.min(self.w as i32 - 1 - ax);
            let start = (y * self.w as i32 + ax + from) as usize;
            let other = (b as i32 + dy * self.w as i32 + from) as usize;
            let count = (to - from + 1) as usize;
            for (p, q) in self.color[start..start + count].iter().zip(&self.color[other..other + count]) {
                let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
                sum += d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            }
            if sum > limit {
                return sum;
            }
        }
        // Patches at the edge of the picture have fewer pixels to compare.
        let rows = (ay + REACH).min(self.h as i32 - 1) - (ay - REACH).max(0) + 1;
        let columns = (ax + REACH).min(self.w as i32 - 1) - (ax - REACH).max(0) + 1;
        let mut cost = sum * (SIZE * SIZE) as f32 / (rows * columns) as f32;
        if let Some(guess) = &self.guess {
            // Otherwise a line or a button from nearby could settle on a plain surface.
            let (p, q) = (guess[a], self.color[b]);
            cost += UNLIKELY * (0..3).map(|c| (p[c] - q[c]).powi(2)).sum::<f32>();
        }
        cost
    }

    /// Whether patches in the middle of the hole are still close enough to its edge to fit what is around.
    fn is_small(&self) -> bool {
        let known: Mask = self.hole.iter().map(|on| !on).collect();
        grow(&known, self.w, self.h, REACH as usize + 1).iter().all(|near| *near)
    }
}

const SIZE: i32 = 2 * REACH + 1;
/// How much a color far from the smooth guess counts against a source.
const UNLIKELY: f32 = 7.0;

/// Marks everything up to `by` pixels away, in a square.
fn grow(mask: &[bool], w: usize, h: usize, by: usize) -> Mask {
    let pass = |from: &[bool], step: usize, length: usize, line: &dyn Fn(usize) -> usize, lines: usize| {
        let mut out = vec![false; from.len()];
        for l in 0..lines {
            let start = line(l);
            let mut last = None;
            for i in 0..length + by {
                if i < length && from[start + i * step] {
                    last = Some(i);
                }
                if let Some(at) = i.checked_sub(by).filter(|&at| at < length) {
                    out[start + at * step] = last.is_some_and(|last| last + 2 * by >= i);
                }
            }
        }
        out
    };
    let wide = pass(mask, 1, w, &|l| l * w, h);
    pass(&wide, w, h, &|l| l, w)
}

struct Random(u32);

impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % n.max(1)
    }
}

/// For every target, the source that looks most like it, and how much it differs.
type Matches = Vec<(usize, f32)>;

/// Looks for better sources: next to the ones that neighbors use, and at random.
fn search(level: &Level, matches: &mut Matches, place: &[u32], round: u32, wide: bool) {
    let before = matches.clone();
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8);
    let size = matches.len().div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        for (part, chunk) in matches.chunks_mut(size).enumerate() {
            let before = &before;
            scope.spawn(move || {
                let first = part * size;
                let mut random = Random(0x9e37_79b9 ^ (part as u32 + 1).wrapping_mul(7919) ^ round.wrapping_mul(104_729));
                let backwards = round % 2 == 1;
                for step in 0..chunk.len() {
                    let k = if backwards { chunk.len() - 1 - step } else { step };
                    let target = level.targets[first + k];
                    let mut best = chunk[k];
                    let attempt = |best: &mut (usize, f32), source: Option<usize>| {
                        if let Some(source) = source.filter(|&s| s != best.0 && s < level.sources.len() && level.sources[s]) {
                            let d = level.distance(target, source, best.1);
                            if d < best.1 {
                                *best = (source, d);
                            }
                        }
                    };
                    for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                        let next = target as i64 + dx + dy * level.w as i64;
                        if next < 0 || next >= place.len() as i64 || place[next as usize] == u32::MAX {
                            continue;
                        }
                        let at = place[next as usize] as usize;
                        // Fresh results from this thread, older ones from the others.
                        let (source, _) = if (first..first + chunk.len()).contains(&at) { chunk[at - first] } else { before[at] };
                        attempt(&mut best, usize::try_from(source as i64 - dx - dy * level.w as i64).ok());
                    }
                    let mut radius = if wide { level.w.max(level.h) } else { 4 };
                    while radius >= 1 {
                        let (x, y) = (best.0 % level.w, best.0 / level.w);
                        let nx = (x + random.below(2 * radius + 1)).saturating_sub(radius).min(level.w - 1);
                        let ny = (y + random.below(2 * radius + 1)).saturating_sub(radius).min(level.h - 1);
                        attempt(&mut best, Some(ny * level.w + nx));
                        radius /= 2;
                    }
                    chunk[k] = best;
                }
            });
        }
    });
}

/// What the patches together say about each pixel near the hole.
fn vote(level: &Level, matches: &Matches, sharp: bool) -> Vec<([f32; 3], f32)> {
    let mut costs: Vec<f32> = matches.iter().map(|m| m.1).collect();
    let index = (costs.len() * 3 / 4).min(costs.len() - 1);
    let typical = *costs.select_nth_unstable_by(index, f32::total_cmp).1;
    let spread = f32::max(typical * if sharp { 0.12 } else { 0.7 }, 30.0);
    let mut sums = vec![([0.0f32; 3], 0.0f32); level.w * level.h];
    for (&target, &(source, cost)) in level.targets.iter().zip(matches) {
        let (tx, ty) = ((target % level.w) as i32, (target / level.w) as i32);
        let weight = f32::max((-cost / spread).exp(), 1e-12);
        for dy in -REACH..=REACH {
            for dx in -REACH..=REACH {
                let (x, y) = (tx + dx, ty + dy);
                if x < 0 || y < 0 || x >= level.w as i32 || y >= level.h as i32 {
                    continue;
                }
                // The middle of a patch fits best.
                let weight = if sharp { weight / (1 + dx * dx + dy * dy).pow(2) as f32 } else { weight };
                let from = level.color[(source as i32 + dy * level.w as i32 + dx) as usize];
                let sum = &mut sums[(y * level.w as i32 + x) as usize];
                (0..3).for_each(|c| sum.0[c] += from[c] * weight);
                sum.1 += weight;
            }
        }
    }
    for (color, weight) in &mut sums {
        if *weight > 0.0 {
            color.iter_mut().for_each(|c| *c /= *weight);
        }
    }
    sums
}

fn costs(level: &Level, matches: &mut Matches) {
    for (&target, found) in level.targets.iter().zip(matches) {
        found.1 = level.distance(target, found.0, f32::MAX);
    }
}

/// Spreads known values smoothly over the unknown ones: averages at smaller and smaller sizes, then back.
fn spread(w: usize, h: usize, known: Vec<([f32; 3], f32)>) -> Vec<[f32; 3]> {
    if w * h == 1 || known.iter().all(|k| k.1 > 0.0) {
        return known.into_iter().map(|k| k.0).collect();
    }
    let (hw, hh) = (w.div_ceil(2), h.div_ceil(2));
    let mut small = vec![([0.0; 3], 0.0); hw * hh];
    for (i, (color, weight)) in known.iter().enumerate() {
        let to: &mut ([f32; 3], f32) = &mut small[i / w / 2 * hw + i % w / 2];
        (0..3).for_each(|c| to.0[c] += color[c] * weight);
        to.1 += weight;
    }
    for (color, weight) in &mut small {
        if *weight > 0.0 {
            color.iter_mut().for_each(|c| *c /= *weight);
            *weight = 1.0;
        }
    }
    let small = spread(hw, hh, small);
    let mut out: Vec<[f32; 3]> = (0..w * h)
        .map(|i| {
            // Between the four nearest pixels of the smaller size.
            let along = |at: usize, limit: usize| {
                let at = f32::max((at as f32 - 0.5) / 2.0, 0.0);
                (at as usize, (at as usize + 1).min(limit - 1), at.fract())
            };
            let ((x0, x1, fx), (y0, y1, fy)) = (along(i % w, hw), along(i / w, hh));
            std::array::from_fn(|c| {
                let row = |y: usize| small[y * hw + x0][c] * (1.0 - fx) + small[y * hw + x1][c] * fx;
                row(y0) * (1.0 - fy) + row(y1) * fy
            })
        })
        .collect();
    for (value, k) in out.iter_mut().zip(&known) {
        if k.1 > 0.0 {
            *value = k.0;
        }
    }
    // A few rounds of averaging remove the squares left by the smaller sizes.
    for _ in 0..8 {
        let before = out.clone();
        for i in (0..w * h).filter(|&i| known[i].1 == 0.0) {
            let (x, y) = (i % w, i / w);
            let around = [y * w + x.saturating_sub(1), y * w + (x + 1).min(w - 1), y.saturating_sub(1) * w + x, (y + 1).min(h - 1) * w + x];
            out[i] = std::array::from_fn(|c| around.iter().map(|&j| before[j][c]).sum::<f32>() / 4.0);
        }
    }
    out
}

/// Replaces the marked pixels. `Err` when there is too little picture left around them.
pub fn remove(picture: &mut Picture, hole: &[bool]) -> Result<(), String> {
    let (w, h) = (picture.width, picture.height);
    let color = picture.data.chunks_exact(3).map(|p| [p[0].into(), p[1].into(), p[2].into()]).collect();
    let mut levels = vec![Level::new(w, h, color, hole.to_vec())];
    loop {
        let last = levels.last().unwrap();
        if last.is_small() || last.w.min(last.h) < 40 {
            break;
        }
        let next = last.half();
        if next.sources.iter().filter(|on| **on).count() < 60 {
            break;
        }
        levels.push(next);
    }
    let too_large = || "The marked area is too large. Leave more of the picture around it.".to_string();

    let mut matches: Matches = Vec::new();
    let count = levels.len();
    for number in (0..count).rev() {
        let (finer, coarser) = levels.split_at_mut(number + 1);
        let level = &mut finer[number];
        if level.targets.is_empty() {
            continue;
        }
        let sources: Vec<usize> = (0..level.sources.len()).filter(|&i| level.sources[i]).collect();
        if sources.is_empty() {
            return Err(too_large());
        }
        let mut place = vec![u32::MAX; level.w * level.h];
        level.targets.iter().enumerate().for_each(|(k, &i)| place[i] = k as u32);
        let mut random = Random(12345);

        let start = match coarser.first() {
            Some(small) if !matches.is_empty() => {
                let mut found = vec![usize::MAX; small.w * small.h];
                small.targets.iter().zip(&matches).for_each(|(&i, m)| found[i] = m.0);
                let up = |&i: &usize| {
                    let (x, y) = (i % level.w, i / level.w);
                    let from = found[(y / 2) * small.w + x / 2];
                    let source = (from != usize::MAX).then(|| {
                        let (sx, sy) = (from % small.w * 2 + x % 2, from / small.w * 2 + y % 2);
                        sy.min(level.h - 1) * level.w + sx.min(level.w - 1)
                    });
                    source.filter(|&s| level.sources[s])
                };
                level.targets.iter().map(|i| up(i).unwrap_or_else(|| sources[random.below(sources.len())])).collect::<Vec<_>>()
            }
            _ => {
                let known = level.color.iter().zip(&level.hole).map(|(c, on)| (*c, if *on { 0.0 } else { 1.0 })).collect();
                level.color = spread(level.w, level.h, known);
                level.guess = Some(level.color.clone());
                level.targets.iter().map(|_| sources[random.below(sources.len())]).collect()
            }
        };
        let first = matches.is_empty();
        matches = start.into_iter().map(|source| (source, 1.0)).collect();
        if !first {
            fill_in(level, &vote(level, &matches, false));
        }
        let rounds = if first { 14 } else if level.targets.len() > FULL_SEARCH { 1 } else { 4 };
        for round in 0..rounds {
            costs(level, &mut matches);
            for pass in 0..if first { 4 } else { 2 } {
                search(level, &mut matches, &place, round * 4 + pass, first || level.targets.len() <= FULL_SEARCH);
            }
            let votes = vote(level, &matches, number == 0 && round + 1 == rounds);
            if number == 0 && round + 1 == rounds {
                finish(picture, level, votes);
                return Ok(());
            }
            fill_in(level, &votes);
        }
    }
    Ok(())
}

fn fill_in(level: &mut Level, votes: &[([f32; 3], f32)]) {
    for (i, (color, weight)) in votes.iter().enumerate() {
        if level.hole[i] && *weight > 0.0 {
            level.color[i] = *color;
        }
    }
}

/// Evens out the brightness: where the patches reach past the hole, the difference from the real
/// picture is known, and it spreads smoothly into the hole.
fn finish(picture: &mut Picture, level: &Level, votes: Vec<([f32; 3], f32)>) {
    let ring = grow(&level.hole, level.w, level.h, 2);
    let known = (0..votes.len())
        .map(|i| {
            if level.hole[i] || (ring[i] && votes[i].1 == 0.0) {
                ([0.0; 3], 0.0)
            } else if ring[i] {
                let miss: [f32; 3] = std::array::from_fn(|c| level.color[i][c] - votes[i].0[c]);
                // A large difference is another thing, not another light.
                (miss, if miss.iter().all(|m| m.abs() < 16.0) { 1.0 } else { 0.0 })
            } else {
                // Farther away nothing is needed, and it must not weigh in.
                ([0.0; 3], 0.0)
            }
        })
        .collect::<Vec<_>>();
    let light = spread(level.w, level.h, known);
    for i in (0..votes.len()).filter(|&i| level.hole[i]) {
        for (c, value) in picture.data[i * 3..i * 3 + 3].iter_mut().enumerate() {
            *value = (votes[i].0[c] + light[i][c]).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Blurs the marked pixels so much that no text or logo can be read, with a soft edge.
pub fn blur(picture: &mut Picture, mask: &[bool]) {
    let (w, h) = (picture.width, picture.height);
    let Some(area) = bounds(mask, w) else { return };
    let radius = (area.width.min(area.height) / 5).clamp(4, 200);
    let mut soft: Vec<[f32; 3]> = picture.data.chunks_exact(3).map(|p| [p[0].into(), p[1].into(), p[2].into()]).collect();
    let mut edge: Vec<[f32; 3]> = mask.iter().map(|on| [f32::from(u8::from(*on)); 3]).collect();
    for _ in 0..3 {
        soft = average(&soft, w, h, radius);
        edge = average(&edge, w, h, (radius / 6).max(1));
    }
    for i in (0..mask.len()).filter(|&i| mask[i]) {
        // The mix reaches full strength well inside and never leaves the marked area.
        let strength = ((edge[i][0] - 0.45) * 4.0).clamp(0.0, 1.0);
        for (c, value) in picture.data[i * 3..i * 3 + 3].iter_mut().enumerate() {
            let old = f32::from(*value);
            *value = (old + (soft[i][c] - old) * strength).round() as u8;
        }
    }
}

/// Mean of a square around each pixel.
fn average(from: &[[f32; 3]], w: usize, h: usize, radius: usize) -> Vec<[f32; 3]> {
    let pass = |from: &[[f32; 3]], step: usize, length: usize, other: usize, lines: usize| {
        let mut out = vec![[0.0; 3]; from.len()];
        for line in 0..lines {
            let at = |i: usize| from[line * other + i.min(length - 1) * step];
            let mut sum: [f64; 3] = std::array::from_fn(|c| {
                f64::from(at(0)[c]) * (radius + 1) as f64 + (1..=radius).map(|i| f64::from(at(i)[c])).sum::<f64>()
            });
            for i in 0..length {
                out[line * other + i * step] = std::array::from_fn(|c| (sum[c] / (2 * radius + 1) as f64) as f32);
                let (new, old) = (at(i + radius + 1), at(i.saturating_sub(radius)));
                (0..3).for_each(|c| sum[c] += f64::from(new[c]) - f64::from(old[c]));
            }
        }
        out
    };
    let wide = pass(from, 1, w, w, h);
    pass(&wide, w, h, 1, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: usize, h: usize, color: impl Fn(usize, usize) -> [u8; 3]) -> Picture {
        Picture { width: w, height: h, data: (0..w * h).flat_map(|i| color(i % w, i / w)).collect() }
    }
    fn square(w: usize, h: usize, r: Rect) -> Mask {
        (0..w * h).map(|i| (r.x..r.x + r.width).contains(&(i % w)) && (r.y..r.y + r.height).contains(&(i / w))).collect()
    }
    /// The largest difference inside and outside the mask.
    fn difference(a: &Picture, b: &Picture, mask: &[bool]) -> (u8, u8) {
        let worst = |inside: bool| {
            let pixels = (0..mask.len()).filter(|&i| mask[i] == inside);
            pixels.flat_map(|i| (0..3).map(move |c| i * 3 + c)).map(|j| a.data[j].abs_diff(b.data[j])).max().unwrap_or(0)
        };
        (worst(true), worst(false))
    }

    #[test]
    fn a_mark_disappears_from_a_smooth_wall_and_from_stripes() {
        let mask = square(200, 150, Rect { x: 80, y: 50, width: 50, height: 30 });
        let wall = picture(200, 150, |x, y| [(60 + x / 2) as u8, (80 + y / 2) as u8, 120]);
        let stripes = picture(200, 150, |x, _| if x / 8 % 2 == 0 { [200, 60, 40] } else { [30, 40, 90] });
        for (clean, allowed) in [(wall, 10), (stripes, 12)] {
            let mut marked = clean.clone();
            (0..mask.len()).filter(|&i| mask[i]).for_each(|i| marked.data[i * 3..][..3].copy_from_slice(&[255, 255, 0]));
            remove(&mut marked, &mask).unwrap();
            let (inside, outside) = difference(&marked, &clean, &mask);
            assert!(inside <= allowed && outside == 0, "{inside} {outside}");
        }
    }

    #[test]
    fn nothing_to_copy_from_is_an_error() {
        let mut flat = picture(40, 40, |_, _| [9, 9, 9]);
        let mask = square(40, 40, Rect { x: 2, y: 2, width: 36, height: 36 });
        assert!(remove(&mut flat, &mask).is_err());
    }

    #[test]
    fn blur_hides_the_text_and_keeps_the_rest() {
        let text = picture(200, 100, |x, y| if (x / 4 + y / 9) % 2 == 0 { [255; 3] } else { [0; 3] });
        let mask = square(200, 100, Rect { x: 50, y: 20, width: 100, height: 60 });
        let mut blurred = text.clone();
        blur(&mut blurred, &mask);
        assert_eq!(difference(&blurred, &text, &mask).1, 0);
        let middle = blurred.cut(Rect { x: 75, y: 40, width: 50, height: 20 }).data;
        assert!(middle.iter().max().unwrap() - middle.iter().min().unwrap() < 25);
    }

    #[test]
    fn grows_and_measures() {
        let mask = square(20, 10, Rect { x: 5, y: 4, width: 2, height: 1 });
        assert_eq!(bounds(&grow(&mask, 20, 10, 2), 20), Some(Rect { x: 3, y: 2, width: 6, height: 5 }));
        assert_eq!(bounds(&grow(&mask, 20, 10, 9), 20), Some(Rect { x: 0, y: 0, width: 16, height: 10 }));
        assert_eq!(bounds(&[false; 9], 3), None);
    }
}
