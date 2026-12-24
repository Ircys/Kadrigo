//! Finds spots left by dust on the camera sensor: small, round, soft and a little darker than the smooth
//! surroundings. No AI is involved. In a busy place nobody would see them, so only smooth ones are searched.

use crate::fill::Picture;
use serde::{Deserialize, Serialize};

/// Longer side of the picture that is searched.
const SIDE: usize = 2000;
/// In pixels of that picture.
const RADII: [usize; 9] = [2, 3, 4, 5, 6, 7, 8, 10, 12];
/// Points around a spot that have to look alike.
const AROUND: usize = 24;
/// How much darker than the surroundings a spot is, out of 255.
const LEAST: f32 = 2.5;
/// Darker things, such as birds, are really there.
const MOST: f32 = 0.35;
/// More than this is a pattern.
const LIMIT: usize = 60;

/// In pixels of the photo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
}

/// Room around the picture for the largest spots.
const EDGE: usize = 4 * RADII[RADII.len() - 1] + 4;

struct Gray {
    width: usize,
    height: usize,
    /// Sums of everything above and to the left, one row and one column larger.
    sums: Vec<f64>,
}

impl Gray {
    fn new(picture: &Picture, step: usize) -> Self {
        let (width, height) = (picture.width / step, picture.height / step);
        let mut data = vec![0.0; width * height];
        for (y, row) in data.chunks_exact_mut(width.max(1)).enumerate() {
            for line in picture.data.chunks_exact(picture.width * 3).skip(y * step).take(step) {
                for (to, pixels) in row.iter_mut().zip(line.chunks_exact(step * 3)) {
                    *to += pixels.chunks_exact(3).map(|p| f32::from(p[0]) * 0.3 + f32::from(p[1]) * 0.59 + f32::from(p[2]) * 0.11).sum::<f32>();
                }
            }
            row.iter_mut().for_each(|v| *v /= (step * step) as f32);
        }
        // The outermost pixels go on past the edges, so that spots close to them are found too.
        let (wide, high) = (width + 2 * EDGE, height + 2 * EDGE);
        let mut sums = vec![0.0; (wide + 1) * (high + 1)];
        for y in 0..high {
            let mut row = 0.0;
            for x in 0..wide {
                let inside = |v: usize, size: usize| v.saturating_sub(EDGE).min(size - 1);
                row += f64::from(data[inside(y, height) * width + inside(x, width)]);
                sums[(y + 1) * (wide + 1) + x + 1] = sums[y * (wide + 1) + x + 1] + row;
            }
        }
        Self { width: wide, height: high, sums }
    }

    /// Average of a square `2 * half + 1` wide. The square has to fit in the picture.
    fn mean(&self, x: usize, y: usize, half: usize) -> f32 {
        let (left, top, side) = (x - half, y - half, 2 * half + 1);
        let at = |x: usize, y: usize| self.sums[y * (self.width + 1) + x];
        ((at(left + side, top + side) - at(left, top + side) - at(left + side, top) + at(left, top)) / (side * side) as f64) as f32
    }

    /// The picture on a circle, averaged a little against noise.
    fn circle(&self, x: usize, y: usize, radius: f32, half: usize) -> [f32; AROUND] {
        std::array::from_fn(|i| {
            let (sin, cos) = (i as f32 / AROUND as f32 * std::f32::consts::TAU).sin_cos();
            self.mean((x as f32 + radius * cos).round() as usize, (y as f32 + radius * sin).round() as usize, half)
        })
    }
}

pub fn find(picture: &Picture) -> Vec<Spot> {
    let step = picture.width.max(picture.height).div_ceil(SIDE).max(1);
    if picture.width.min(picture.height) < step {
        return Vec::new();
    }
    let gray = Gray::new(picture, step);
    let mut found: Vec<(f32, usize, usize, usize)> = Vec::new();
    for radius in RADII {
        let columns = gray.width - 2 * EDGE;
        let darker = |x: usize, y: usize| gray.mean(x, y, radius * 2) - gray.mean(x, y, radius / 2);
        let map: Vec<f32> = (EDGE..gray.height - EDGE).flat_map(|y| (EDGE..gray.width - EDGE).map(move |x| (x, y))).map(|(x, y)| darker(x, y)).collect();
        for (i, &dark) in map.iter().enumerate() {
            if dark < LEAST / 2.0 {
                continue;
            }
            let (column, row) = (i % columns, i / columns);
            let near = |by: isize, size: usize, at: usize| at.checked_add_signed(by).filter(|&v| v < size);
            let rows = map.len() / columns;
            let peak = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy))).all(|(dx, dy)| {
                let Some((c, r)) = near(dx, columns, column).zip(near(dy, rows, row)) else { return true };
                map[r * columns + c] <= dark
            });
            let (x, y) = (column + EDGE, row + EDGE);
            if peak && let Some(strength) = strength(&gray, x, y, radius) {
                found.push((strength, x, y, radius));
            }
        }
    }
    // The same spot shows at a few sizes. The clearest one stays.
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut spots: Vec<(usize, usize, usize)> = Vec::new();
    for (_, x, y, radius) in found {
        if spots.iter().all(|&(a, b, r)| x.abs_diff(a).pow(2) + y.abs_diff(b).pow(2) > (radius + r).pow(2)) {
            spots.push((x, y, radius));
        }
    }
    if spots.len() > LIMIT {
        return Vec::new();
    }
    let full = |v: usize| (v as f64 + 0.5 - EDGE as f64) * step as f64;
    let spot = |(x, y, radius)| Spot { x: full(x), y: full(y), radius: f64::from(half_depth(&gray, x, y, radius)) * step as f64 };
    spots.into_iter().map(spot).collect()
}

/// Where the spot is half as dark as in the middle.
fn half_depth(gray: &Gray, x: usize, y: usize, radius: usize) -> f32 {
    let mean = |far: f32| gray.circle(x, y, far, 0).iter().sum::<f32>() / AROUND as f32;
    let half = f32::midpoint(mean(0.5), mean(radius as f32 * 2.2));
    (2..radius * 4).map(|i| i as f32 / 2.0).find(|&far| mean(far) > half).unwrap_or(radius as f32)
}

/// How clearly a spot stands out, or `None` when it is something else.
fn strength(gray: &Gray, x: usize, y: usize, radius: usize) -> Option<f32> {
    let size = radius as f32;
    let half = radius / 4;
    let rings = [2.2, 3.0, 4.0].map(|far| gray.circle(x, y, size * far, half));
    // Opposite points together cancel an even change of brightness, as in the sky.
    let pairs = || rings.iter().flat_map(|ring| (0..AROUND / 2).map(|i| f32::midpoint(ring[i], ring[i + AROUND / 2])));
    let mut sorted: Vec<f32> = pairs().collect();
    sorted.sort_by(f32::total_cmp);
    let level = sorted[sorted.len() / 2];
    let middle = gray.mean(x, y, half);
    let depth = level - middle;
    if depth < LEAST || depth > level * MOST {
        return None;
    }
    // All around it is even, also from one side to the other.
    let uneven = (pairs().map(|v| (v - level).powi(2)).sum::<f32>() / sorted.len() as f32).sqrt();
    let tilt = rings.iter().flat_map(|ring| (0..AROUND / 2).map(|i| (ring[i] - ring[i + AROUND / 2]).abs())).fold(0.0, f32::max);
    if uneven > depth * 0.12 || tilt > depth * 1.6 {
        return None;
    }
    // Round: dark on every side, and gone on every side.
    let inside = gray.circle(x, y, size * 0.5, half);
    let edge = gray.circle(x, y, size * 1.7, half);
    if inside.iter().any(|v| level - v < depth * 0.35) || edge.iter().any(|v| (level - v).abs() > depth * 0.45) {
        return None;
    }
    Some(depth / (uneven + 0.3))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sky that gets darker towards one corner, with a little noise and round spots: x, y, radius and depth.
    fn sky(width: usize, height: usize, spots: &[(f64, f64, f64, f64)]) -> Picture {
        let mut seed = 1u32;
        let mut data = Vec::with_capacity(width * height * 3);
        for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y as f64, x as f64))) {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = f64::from(seed >> 16) / 65536.0 * 6.0 - 3.0;
            let dark = |&(a, b, radius, depth): &(f64, f64, f64, f64)| 1.0 - depth / (1.0 + ((x - a).hypot(y - b) / radius).powi(6));
            let light: f64 = (150.0 + x / 50.0 + y / 40.0) * spots.iter().map(dark).product::<f64>();
            data.extend([0.8, 1.0, 1.2].map(|color| (light * color + noise) as u8));
        }
        Picture { width, height, data }
    }

    #[test]
    fn dust_is_found_and_other_things_are_not() {
        let dust = [(500.0, 300.0, 12.0, 0.1), (2900.0, 60.0, 20.0, 0.06), (1500.0, 1100.0, 7.0, 0.15)];
        // A bird, a hill at the bottom and a long wire.
        let mut picture = sky(3000, 2000, &[&dust[..], &[(1000.0, 600.0, 10.0, 0.8)]].concat());
        for (i, pixel) in picture.data.chunks_exact_mut(3).enumerate() {
            let (x, y) = (i % 3000, i / 3000);
            if y > 1700 || y.abs_diff(800 + x / 20) < 5 {
                pixel.fill(90);
            }
        }
        let mut found = find(&picture);
        assert_eq!(found.len(), 3, "{found:?}");
        for (x, y, radius, _) in dust {
            let place = found.iter().position(|s| (s.x - x).hypot(s.y - y) < 4.0).unwrap();
            let spot = found.swap_remove(place);
            assert!((0.6..1.5).contains(&(spot.radius / radius)), "{spot:?} instead of {radius}");
        }
    }

    #[test]
    fn a_pattern_is_not_dust() {
        let dots: Vec<_> = (0..100).map(|i| (60.0 + f64::from(i % 10) * 90.0, 60.0 + f64::from(i / 10) * 90.0, 8.0, 0.1)).collect();
        assert_eq!(find(&sky(960, 960, &dots)), []);
        assert_eq!(find(&Picture { width: 1, height: 3000, data: vec![0; 9000] }), []);
        assert_eq!(find(&Picture { width: 0, height: 0, data: vec![] }), []);
    }
}
