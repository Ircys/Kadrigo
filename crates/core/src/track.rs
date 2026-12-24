//! Following a marked place through a clip.
//!
//! The place is treated as a flat surface. In every frame its picture is lined up again with the
//! first one by moving, turning, scaling and skewing it until the difference is the smallest
//! (Lucas and Kanade, on a pyramid of smaller and smaller frames). Pixels that do not fit, such as
//! something passing in front, count less.

/// Brightness of one frame.
#[derive(Clone, Debug)]
pub struct Gray {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// Moves a point from the marked frame to another one: `(a x + b y + c, d x + e y + f)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move(pub [f64; 6]);

impl Move {
    pub const NONE: Self = Self([1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);

    pub fn point(&self, x: f64, y: f64) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.0;
        (a * x + b * y + c, d * x + e * y + f)
    }

    /// First `self`, then `next`.
    pub fn then(&self, next: &Self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let [g, h, i, j, k, l] = next.0;
        Self([g * a + h * d, g * b + h * e, g * c + h * f + i, j * a + k * d, j * b + k * e, j * c + k * f + l])
    }

    pub fn back(&self) -> Self {
        let [a, b, c, d, e, f] = self.0;
        let size = a * e - b * d;
        let [a, b, d, e] = [e / size, -b / size, -d / size, a / size];
        Self([a, b, -(a * c + b * f), d, e, -(d * c + e * f)])
    }

    /// How many times larger things get.
    pub fn zoom(&self) -> f64 {
        let [a, b, _, d, e, _] = self.0;
        (a * e - b * d).abs().sqrt()
    }

    /// The same move when a pixel is `by` times larger.
    pub fn scaled(&self, by: f64) -> Self {
        let [a, b, c, d, e, f] = self.0;
        // Pixel centers are at whole numbers, so scaling happens around (-0.5, -0.5).
        let move_x = c + 0.5 - 0.5 * (a + b);
        let move_y = f + 0.5 - 0.5 * (d + e);
        Self([a, b, move_x * by - 0.5 + 0.5 * (a + b), d, e, move_y * by - 0.5 + 0.5 * (d + e)])
    }
}

const LEVELS: usize = 5;
/// The most points compared on one level.
const POINTS: usize = 12_000;

struct Spot {
    x: f64,
    y: f64,
    value: f64,
    /// How the value changes to the right and down.
    slope: (f64, f64),
}

/// The marked place on one level of the pyramid.
struct Level {
    /// Size of its pixel in pixels of the whole frame.
    pixel: f64,
    spots: Vec<Spot>,
    /// Usual difference from the average value.
    contrast: f64,
}

/// What the place looked like in the frame it is compared with.
struct Pattern {
    levels: Vec<Level>,
    center: (f64, f64),
    half: f64,
}

pub struct Tracker {
    pattern: Pattern,
    /// From the marked frame to the frame of the pattern.
    base: Move,
    /// From the frame of the pattern to the last frame.
    last: Move,
    /// How the place moved between the last two frames.
    speed: Move,
    corners: [(f64, f64); 4],
    size: (usize, usize),
}

/// How well the picture has to fit, from 0 to 1.
const LOST: f64 = 0.6;
/// Below this the pattern is taken again from the newest frame.
const STALE: f64 = 0.9;

impl Tracker {
    /// `place` is left, top, right and bottom, in pixels of the frame.
    pub fn new(frame: &Gray, place: [f64; 4]) -> Option<Self> {
        let [l, t, r, b] = place;
        let corners = [(l, t), (r, t), (r, b), (l, b)];
        Some(Self {
            pattern: Pattern::new(&pyramid(frame), corners)?,
            base: Move::NONE,
            last: Move::NONE,
            speed: Move::NONE,
            corners,
            size: (frame.width, frame.height),
        })
    }

    /// Finds the place in the next frame. `None` means that it is gone.
    pub fn follow(&mut self, frame: &Gray) -> Option<Move> {
        let frames = pyramid(frame);
        let guess = self.last.then(&self.speed);
        let expected = self.base.then(&guess);
        let (mut found, mut score) = self.pattern.find(&frames, guess);
        // Halfway out of the frame there is little to compare, and a similar place nearby could win.
        let leaving = self.visible(&expected) < 0.6;
        if score < STALE && !leaving {
            // A sudden jerk: the speed from before misleads.
            for from in [self.last, self.pattern.search(&frames, guess)] {
                let (other, better) = self.pattern.find(&frames, from);
                if better > score + 0.02 {
                    (found, score) = (other, better);
                }
            }
        }
        if leaving && score < STALE {
            self.last = guess;
            return (self.visible(&expected) > 0.0).then_some(expected);
        }
        if score < LOST {
            return None;
        }
        self.speed = self.last.back().then(&found);
        self.last = found;
        let whole = self.base.then(&found);
        if score < STALE || !(0.7..1.4).contains(&found.zoom()) {
            let corners = self.corners.map(|(x, y)| whole.point(x, y));
            if let Some(pattern) = Pattern::new(&frames, corners) {
                (self.pattern, self.base, self.last) = (pattern, whole, Move::NONE);
            }
        }
        (self.visible(&whole) > 0.0).then_some(whole)
    }

    /// How much of the place is inside the frame, from 0 to 1.
    fn visible(&self, now: &Move) -> f64 {
        const SIDE: u32 = 20;
        let ([left, top], [right, bottom]) = ([self.corners[0].0, self.corners[0].1], [self.corners[2].0, self.corners[2].1]);
        let step = |i: u32| f64::from(i) / f64::from(SIDE - 1);
        let inside = (0..SIDE * SIDE).filter(|i| {
            let (x, y) = now.point(left + (right - left) * step(i % SIDE), top + (bottom - top) * step(i / SIDE));
            x >= 0.0 && y >= 0.0 && x < self.size.0 as f64 && y < self.size.1 as f64
        });
        inside.count() as f64 / f64::from(SIDE * SIDE)
    }
}

impl Pattern {
    fn new(frames: &[Gray], corners: [(f64, f64); 4]) -> Option<Self> {
        let pick = |by: fn(f64, f64) -> f64, start: f64, key: fn(&(f64, f64)) -> f64| corners.iter().map(key).fold(start, by);
        let (left, right) = (pick(f64::min, f64::MAX, |p| p.0), pick(f64::max, f64::MIN, |p| p.0));
        let (top, bottom) = (pick(f64::min, f64::MAX, |p| p.1), pick(f64::max, f64::MIN, |p| p.1));
        // Some of the surroundings help to line it up.
        let margin = ((right - left).min(bottom - top) * 0.3).max(8.0);
        let (left, top, right, bottom) = (left - margin, top - margin, right + margin, bottom + margin);
        let center = ((left + right) / 2.0, (top + bottom) / 2.0);
        let mut levels = Vec::new();
        for (i, frame) in frames.iter().enumerate() {
            let pixel = f64::from(1u32 << i);
            let small = |v: f64| (v + 0.5) / pixel - 0.5;
            let columns = small(left).ceil().max(1.0) as usize..(small(right).floor().max(0.0) as usize).min(frame.width.saturating_sub(2));
            let rows = small(top).ceil().max(1.0) as usize..(small(bottom).floor().max(0.0) as usize).min(frame.height.saturating_sub(2));
            if columns.len() < 8 || rows.len() < 8 {
                break;
            }
            let step = ((columns.len() * rows.len()) as f64 / POINTS as f64).sqrt().ceil().max(1.0) as usize;
            let at = |x: usize, y: usize| f64::from(frame.data[y * frame.width + x]);
            let mut spots = Vec::new();
            for y in rows.step_by(step) {
                for x in columns.clone().step_by(step) {
                    spots.push(Spot {
                        x: (x as f64 + 0.5) * pixel - 0.5 - center.0,
                        y: (y as f64 + 0.5) * pixel - 0.5 - center.1,
                        value: at(x, y),
                        slope: ((at(x + 1, y) - at(x - 1, y)) / (2.0 * pixel), (at(x, y + 1) - at(x, y - 1)) / (2.0 * pixel)),
                    });
                }
            }
            let mean = spots.iter().map(|s| s.value).sum::<f64>() / spots.len() as f64;
            let contrast = (spots.iter().map(|s| (s.value - mean).powi(2)).sum::<f64>() / spots.len() as f64).sqrt();
            levels.push(Level { pixel, spots, contrast });
        }
        let half = ((right - left).max(bottom - top) / 2.0).max(1.0);
        (!levels.is_empty()).then_some(Self { levels, center, half })
    }

    /// Looks all around for the place on the coarsest level.
    fn search(&self, frames: &[Gray], guess: Move) -> Move {
        const FAR: i32 = 14;
        let to_center = Move([1.0, 0.0, self.center.0, 0.0, 1.0, self.center.1]);
        let last = self.levels.len() - 1;
        let level = &self.levels[last];
        let shifted = |i: i32| {
            let (x, y) = (i % (2 * FAR + 1) - FAR, i / (2 * FAR + 1) - FAR);
            guess.then(&Move([1.0, 0.0, f64::from(x) * level.pixel, 0.0, 1.0, f64::from(y) * level.pixel]))
        };
        let score = |i: &i32| level.score(&frames[last], &to_center.then(&shifted(*i)));
        let best = (0..(2 * FAR + 1).pow(2)).max_by(|a, b| score(a).total_cmp(&score(b)));
        best.map_or(guess, shifted)
    }

    /// Lines the pattern up with a frame, from the coarsest level to the finest.
    fn find(&self, frames: &[Gray], guess: Move) -> (Move, f64) {
        let to_center = Move([1.0, 0.0, self.center.0, 0.0, 1.0, self.center.1]);
        let mut now = to_center.then(&guess);
        for (i, level) in self.levels.iter().enumerate().rev() {
            // On small pictures only the place is certain, not the shape.
            let shapes: &[Shape] = if i + 1 == self.levels.len() { &[Shape::Shift] } else { &[Shape::Turn] };
            for &shape in shapes {
                now = level.line_up(&frames[i], now, shape, self.half);
            }
        }
        let finest = &self.levels[0];
        let mut score = finest.score(&frames[0], &now);
        let skewed = finest.line_up(&frames[0], now, Shape::Skew, self.half);
        let better = finest.score(&frames[0], &skewed);
        if better > score {
            (now, score) = (skewed, better);
        }
        (to_center.back().then(&now), score)
    }
}

/// How much the picture may change its shape.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Shift,
    Turn,
    Skew,
}

impl Level {
    fn line_up(&self, frame: &Gray, mut now: Move, shape: Shape, half: f64) -> Move {
        let mut spread = 20.0;
        for _ in 0..20 {
            // Unknowns: the change of the move, then contrast and brightness.
            let count = match shape {
                Shape::Shift => 2,
                Shape::Turn => 4,
                Shape::Skew => 6,
            };
            let all = count + 2;
            let mut left = [[0.0; 8]; 8];
            let mut right = [0.0; 8];
            let (mut misses, mut weights) = (0.0, 0.0);
            let (gain, offset) = self.light(frame, &now, spread, 0.3);
            for spot in &self.spots {
                let Some(value) = self.sample(frame, &now, spot) else { continue };
                let miss = value - (gain * spot.value + offset);
                let weight = (1.0 + (miss / (2.0 * spread)).powi(2)).powi(-2);
                misses += weight * miss.abs();
                weights += weight;
                let (sx, sy) = (gain * spot.slope.0, gain * spot.slope.1);
                let (x, y) = (spot.x / half, spot.y / half);
                let mut row = [0.0; 8];
                row[..2].copy_from_slice(&[sx, sy]);
                match shape {
                    Shape::Shift => {}
                    Shape::Turn => row[2..4].copy_from_slice(&[sx * x + sy * y, sy * x - sx * y]),
                    Shape::Skew => row[2..6].copy_from_slice(&[sx * x, sx * y, sy * x, sy * y]),
                }
                row[count] = spot.value / 128.0;
                row[count + 1] = 1.0;
                for (i, (line, sum)) in left.iter_mut().zip(&mut right).enumerate().take(all) {
                    for (cell, other) in line.iter_mut().zip(&row).take(all).skip(i) {
                        *cell += weight * row[i] * other;
                    }
                    *sum += weight * row[i] * miss;
                }
            }
            if weights < 30.0 {
                break;
            }
            spread = (misses / weights * 1.25).clamp(1.0, 40.0);
            let upper = left;
            for (i, line) in left.iter_mut().enumerate().take(all) {
                line.iter_mut().zip(&upper).take(i).for_each(|(cell, other)| *cell = other[i]);
                line[i] = line[i] * (1.0 + 1e-6) + 1e-6;
            }
            let Some(d) = solve(left, right, all) else { break };
            let change = match shape {
                Shape::Shift => [1.0, 0.0, d[0], 0.0, 1.0, d[1]],
                Shape::Turn => [1.0 + d[2] / half, -d[3] / half, d[0], d[3] / half, 1.0 + d[2] / half, d[1]],
                Shape::Skew => [1.0 + d[2] / half, d[3] / half, d[0], d[4] / half, 1.0 + d[5] / half, d[1]],
            };
            // The pattern would have to change this way, so the move changes the other way round.
            now = Move(change).back().then(&now);
            let largest = d[..count].iter().fold(0.0, |most: f64, v| most.max(v.abs()));
            if !largest.is_finite() || largest > half * 4.0 {
                break;
            }
            if largest < 0.01 * self.pixel {
                break;
            }
        }
        now
    }

    /// Contrast and brightness of the frame compared with the pattern.
    fn light(&self, frame: &Gray, now: &Move, spread: f64, least: f64) -> (f64, f64) {
        let mut fit = (1.0, 0.0);
        for round in 0..3 {
            let (mut n, mut a, mut b, mut aa, mut ab) = (0.0, 0.0, 0.0, 0.0, 0.0);
            for spot in &self.spots {
                let Some(value) = self.sample(frame, now, spot) else { continue };
                let miss = value - (fit.0 * spot.value + fit.1);
                let weight = if round == 0 { 1.0 } else { (1.0 + (miss / (2.0 * spread)).powi(2)).powi(-2) };
                n += weight;
                a += weight * spot.value;
                b += weight * value;
                aa += weight * spot.value * spot.value;
                ab += weight * spot.value * value;
            }
            let varied = aa * n - a * a;
            if varied < n * n {
                return (1.0, if n > 0.0 { (b - a) / n } else { 0.0 });
            }
            let gain = ((ab * n - a * b) / varied).clamp(least, 3.0);
            fit = (gain, (b - gain * a) / n);
        }
        fit
    }

    /// Similarity from 0 to 1, no matter how light or dark the frame is. The middle one of all the
    /// differences decides, so something that covers less than half of the place changes little.
    fn score(&self, frame: &Gray, now: &Move) -> f64 {
        let (gain, offset) = self.light(frame, now, self.contrast * 0.3, 0.0);
        let miss = |spot: &Spot| self.sample(frame, now, spot).map(|value| (value - gain * spot.value - offset).abs());
        let mut misses: Vec<f64> = self.spots.iter().filter_map(miss).collect();
        if misses.len() < self.spots.len() / 4 || misses.is_empty() {
            return 0.0;
        }
        let half = misses.len() / 2;
        // In random noise, half of the differences are smaller than 0.6745 of the usual one.
        let noise = *misses.select_nth_unstable_by(half, f64::total_cmp).1 / 0.6745;
        let signal = gain * self.contrast;
        if signal > 0.0 { signal / signal.hypot(noise) } else { 0.0 }
    }

    fn sample(&self, frame: &Gray, now: &Move, spot: &Spot) -> Option<f64> {
        let (x, y) = now.point(spot.x, spot.y);
        let (x, y) = ((x + 0.5) / self.pixel - 0.5, (y + 0.5) / self.pixel - 0.5);
        if !(x >= 0.0 && y >= 0.0 && x < (frame.width - 1) as f64 && y < (frame.height - 1) as f64) {
            return None;
        }
        let (left, top) = (x as usize, y as usize);
        let (dx, dy) = (x - left as f64, y - top as f64);
        let i = top * frame.width + left;
        let at = |i: usize| f64::from(frame.data[i]);
        let upper = at(i) + (at(i + 1) - at(i)) * dx;
        let lower = at(i + frame.width) + (at(i + frame.width + 1) - at(i + frame.width)) * dx;
        Some(upper + (lower - upper) * dy)
    }
}

/// Every next frame is half the size.
fn pyramid(frame: &Gray) -> Vec<Gray> {
    let mut frames = vec![frame.clone()];
    while frames.len() < LEVELS {
        let big = &frames[frames.len() - 1];
        let (width, height) = (big.width / 2, big.height / 2);
        if width.min(height) < 16 {
            break;
        }
        let mut data = Vec::with_capacity(width * height);
        for y in 0..height {
            let (upper, lower) = (&big.data[2 * y * big.width..], &big.data[(2 * y + 1) * big.width..]);
            data.extend((0..width).map(|x| {
                let sum = [upper[2 * x], upper[2 * x + 1], lower[2 * x], lower[2 * x + 1]].map(u16::from);
                (sum.iter().sum::<u16>().div_ceil(4)) as u8
            }));
        }
        frames.push(Gray { width, height, data });
    }
    frames
}

/// Solves `count` linear equations.
fn solve(mut left: [[f64; 8]; 8], mut right: [f64; 8], count: usize) -> Option<[f64; 8]> {
    for i in 0..count {
        let best = (i..count).max_by(|&a, &b| left[a][i].abs().total_cmp(&left[b][i].abs()))?;
        if left[best][i].abs() < 1e-12 {
            return None;
        }
        left.swap(i, best);
        right.swap(i, best);
        for row in i + 1..count {
            let by = left[row][i] / left[i][i];
            let upper = left[i];
            left[row].iter_mut().zip(upper).for_each(|(cell, above)| *cell -= by * above);
            right[row] -= by * right[i];
        }
    }
    let mut out = [0.0; 8];
    for i in (0..count).rev() {
        let known: f64 = (i + 1..count).map(|j| left[i][j] * out[j]).sum();
        out[i] = (right[i] - known) / left[i][i];
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (usize, usize) = (480, 320);
    const PLACE: [f64; 4] = [180.0, 120.0, 260.0, 170.0];

    /// The same uneven surface, moved and lit differently.
    fn frame(at: &Move, light: f64) -> Gray {
        let back = at.back();
        let data = (0..SIZE.0 * SIZE.1).map(|i| {
            let (x, y) = back.point((i % SIZE.0) as f64, (i / SIZE.0) as f64);
            let waves = 45.0 * (0.21 * x + 0.05 * y).sin() + 35.0 * (0.07 * x - 0.19 * y).sin() + 25.0 * (0.4 * x).sin() * (0.33 * y).cos();
            ((120.0 + waves) * light).round().clamp(0.0, 255.0) as u8
        });
        Gray { width: SIZE.0, height: SIZE.1, data: data.collect() }
    }

    /// How far the corners are from where they should be.
    fn miss(found: &Move, real: &Move) -> f64 {
        let [l, t, r, b] = PLACE;
        let far = |(x, y): (f64, f64)| {
            let ((a, b), (c, d)) = (found.point(x, y), real.point(x, y));
            (a - c).hypot(b - d)
        };
        [(l, t), (r, t), (r, b), (l, b)].map(far).into_iter().fold(0.0, f64::max)
    }

    /// Turned by `angle`, `zoom` times larger and moved.
    fn moved(angle: f64, zoom: f64, x: f64, y: f64) -> Move {
        let (sin, cos) = (angle.sin() * zoom, angle.cos() * zoom);
        Move([1.0, 0.0, -220.0, 0.0, 1.0, -145.0]).then(&Move([cos, -sin, 220.0 + x, sin, cos, 145.0 + y]))
    }

    #[test]
    fn moves_add_up_and_go_back() {
        let (a, b) = (moved(0.3, 1.2, 5.0, -7.0), moved(-0.1, 0.8, 1.5, 2.0));
        let (x, y) = a.point(10.0, 20.0);
        let ((x, y), (u, v)) = (b.point(x, y), a.then(&b).point(10.0, 20.0));
        assert!((x - u).hypot(y - v) < 1e-9);
        let (x, y) = a.then(&a.back()).point(10.0, 20.0);
        assert!((x - 10.0).hypot(y - 20.0) < 1e-9);
        // On a frame twice as large, the pixel 10 covers the pixels 20 and 21.
        let ((x, y), (u, v)) = (a.point(10.0, 20.0), a.scaled(2.0).point(20.5, 40.5));
        assert!((2.0 * x + 0.5 - u).hypot(2.0 * y + 0.5 - v) < 1e-9);
    }

    #[test]
    fn follows_turning_growing_and_changing_light() {
        let mut tracker = Tracker::new(&frame(&Move::NONE, 1.0), PLACE).unwrap();
        for i in 1..=40 {
            let t = f64::from(i);
            let real = moved(0.01 * t, 1.0 + 0.012 * t, 2.5 * t, -1.2 * t);
            let found = tracker.follow(&frame(&real, 1.0 - 0.008 * t)).expect("lost");
            assert!(miss(&found, &real) < 0.6, "frame {i}: {}", miss(&found, &real));
        }
    }

    #[test]
    fn something_in_front_does_not_drag_it_along() {
        let mut tracker = Tracker::new(&frame(&Move::NONE, 1.0), PLACE).unwrap();
        for i in 1..=20 {
            let real = moved(0.0, 1.0, f64::from(i), 0.0);
            let mut picture = frame(&real, 1.0);
            // A dark pole passes from the left to the right.
            let pole = 120 + 9 * i as usize;
            picture.data.chunks_exact_mut(SIZE.0).for_each(|row| row[pole..pole + 14].fill(20));
            let found = tracker.follow(&picture).expect("lost");
            assert!(miss(&found, &real) < 1.0, "frame {i}: {}", miss(&found, &real));
        }
    }

    #[test]
    fn stops_when_the_place_is_gone() {
        let mut tracker = Tracker::new(&frame(&Move::NONE, 1.0), PLACE).unwrap();
        let far = |i: i32| moved(0.0, 1.0, 12.0 * f64::from(i), 0.0);
        let seen = (1..60).take_while(|&i| tracker.follow(&frame(&far(i), 1.0)).is_some()).count();
        // Its left side is 300 pixels from the edge of the frame.
        assert!((23..=26).contains(&seen), "{seen}");
        let mut tracker = Tracker::new(&frame(&Move::NONE, 1.0), PLACE).unwrap();
        let plain = Gray { width: SIZE.0, height: SIZE.1, data: vec![90; SIZE.0 * SIZE.1] };
        assert!(tracker.follow(&plain).is_none(), "a cut to another scene");
    }
}
