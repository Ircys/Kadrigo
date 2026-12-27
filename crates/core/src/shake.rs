//! Tells how a clip was held, from the brightness of its frames.
//!
//! Each frame is compared with the one before it in many small squares (Lucas and Kanade, from a coarse picture to the
//! full one). The middle result is the movement of the camera, because things that move on their own fill fewer squares.
//! Movements slower than about a second are meant to be there. What is left is shaking.

use crate::track::Gray;

/// Side of the squares that are compared.
const SQUARE: usize = 24;
const LEVELS: usize = 4;
/// Squares with less detail say nothing about the movement.
const LEAST_DETAIL: f32 = 12.0;

/// The movement of the camera in pixels, or `None` when the frames have too little in common.
pub fn moved(from: &Gray, to: &Gray) -> Option<(f32, f32)> {
    let (from, to) = (halves(from), halves(to));
    let mut guess = (0.0, 0.0);
    let mut share = 0.0;
    for (level, (from, to)) in from.iter().zip(&to).enumerate().rev() {
        guess = (guess.0 * 2.0, guess.1 * 2.0);
        for _ in 0..2 {
            let mut across_down = Vec::new();
            let mut detailed = 0;
            for top in (1..from.height.saturating_sub(SQUARE)).step_by(SQUARE) {
                for left in (1..from.width.saturating_sub(SQUARE)).step_by(SQUARE) {
                    match square(from, to, left, top, guess) {
                        Square::Plain => {}
                        Square::Lost => detailed += 1,
                        Square::Moved(x, y) => {
                            detailed += 1;
                            across_down.push((x, y));
                        }
                    }
                }
            }
            if across_down.len() >= 4 {
                guess = (middle(across_down.iter().map(|p| p.0)), middle(across_down.iter().map(|p| p.1)));
            }
            // Somebody moving in front of a camera on a tripod: a part of the squares stays where it was.
            let near = |to: (f32, f32), by: f32| {
                let close = across_down.iter().filter(|(x, y)| (x - to.0).abs().max((y - to.1).abs()) < by).count();
                close as f32 / detailed.max(1) as f32
            };
            let far = guess.0.abs().max(guess.1.abs());
            if level == 0 && far > 0.3 && near((0.0, 0.0), far / 4.0) > 0.2 {
                return Some((0.0, 0.0));
            }
            share = near(guess, 0.5 + far / 4.0);
            if from.width.min(from.height) >= 5 * SQUARE && across_down.len() < 6 {
                return None;
            }
        }
    }
    (share > 0.4).then_some(guess)
}

enum Square {
    Plain,
    Lost,
    Moved(f32, f32),
}

fn square(from: &Gray, to: &Gray, left: usize, top: usize, guess: (f32, f32)) -> Square {
    let at = |x: usize, y: usize| f32::from(from.data[y * from.width + x]);
    let (mut xx, mut xy, mut yy) = (0.0f32, 0.0, 0.0);
    let mut points = [(0.0f32, 0.0f32, 0.0f32); SQUARE * SQUARE];
    for (i, point) in points.iter_mut().enumerate() {
        let (x, y) = (left + i % SQUARE, top + i / SQUARE);
        let (gx, gy) = ((at(x + 1, y) - at(x - 1, y)) / 2.0, (at(x, y + 1) - at(x, y - 1)) / 2.0);
        *point = (at(x, y), gx, gy);
        xx += gx * gx;
        xy += gx * gy;
        yy += gy * gy;
    }
    // The weaker direction counts: along a straight edge a movement cannot be seen.
    let count = (SQUARE * SQUARE) as f32;
    let weaker = (xx + yy) / 2.0 - (((xx - yy) / 2.0).powi(2) + xy * xy).sqrt();
    if weaker / count < LEAST_DETAIL {
        return Square::Plain;
    }
    let size = xx * yy - xy * xy;
    let (mut x, mut y) = guess;
    for _ in 0..4 {
        let (mut a, mut b) = (0.0, 0.0);
        let (l, t) = (left as f32 + x, top as f32 + y);
        if l < 0.0 || t < 0.0 || l + SQUARE as f32 >= to.width as f32 - 1.0 || t + SQUARE as f32 >= to.height as f32 - 1.0 {
            return Square::Plain;
        }
        let (l0, t0) = (l as usize, t as usize);
        let (fx, fy) = (l - l0 as f32, t - t0 as f32);
        for row in 0..SQUARE {
            let upper = &to.data[(t0 + row) * to.width + l0..][..SQUARE + 1];
            let lower = &to.data[(t0 + row + 1) * to.width + l0..][..SQUARE + 1];
            for column in 0..SQUARE {
                let mix = |line: &[u8]| f32::from(line[column]) * (1.0 - fx) + f32::from(line[column + 1]) * fx;
                let (value, gx, gy) = points[row * SQUARE + column];
                let difference = value - (mix(upper) * (1.0 - fy) + mix(lower) * fy);
                a += difference * gx;
                b += difference * gy;
            }
        }
        let step = ((yy * a - xy * b) / size, (xx * b - xy * a) / size);
        x += step.0;
        y += step.1;
        if step.0.abs() + step.1.abs() < 0.02 {
            break;
        }
    }
    if (x - guess.0).abs().max((y - guess.1).abs()) > SQUARE as f32 / 2.0 { Square::Lost } else { Square::Moved(x, y) }
}

/// The picture and smaller and smaller ones.
fn halves(whole: &Gray) -> Vec<Gray> {
    let mut all = vec![whole.clone()];
    while all.len() < LEVELS {
        let last = &all[all.len() - 1];
        let (width, height) = (last.width / 2, last.height / 2);
        if width.min(height) < 3 * SQUARE {
            break;
        }
        let sum = |x: usize, y: usize| {
            let row = |y: usize| u16::from(last.data[y * last.width + x]) + u16::from(last.data[y * last.width + x + 1]);
            ((row(y) + row(y + 1) + 2) / 4) as u8
        };
        let data = (0..width * height).map(|i| sum(i % width * 2, i / width * 2)).collect();
        all.push(Gray { width, height, data });
    }
    all
}

fn middle(values: impl Iterator<Item = f32>) -> f32 {
    let mut values: Vec<f32> = values.collect();
    let half = values.len() / 2;
    *values.select_nth_unstable_by(half, f32::total_cmp).1
}

/// How far the camera strays from a smooth path in the shakiest second, in pixels. `steps` are movements from frame to
/// frame; an unknown one, such as a cut, starts a new path.
pub fn shaking(steps: &[Option<(f32, f32)>], fps: f64) -> f32 {
    let second = (fps.round() as usize).clamp(4, 120);
    let mut worst = 0.0f32;
    for part in steps.split(Option::is_none).filter(|part| part.len() >= second) {
        let mut path = vec![(0.0f64, 0.0f64)];
        for (x, y) in part.iter().flatten() {
            let last = path[path.len() - 1];
            path.push((last.0 + f64::from(*x), last.1 + f64::from(*y)));
        }
        // Away from both ends, where half of the neighbors are missing.
        let half = second / 2;
        let strays: Vec<f64> = (half..path.len().saturating_sub(half))
            .map(|i| {
                let near = &path[i - half..=i + half];
                let share = 1.0 / near.len() as f64;
                let mean = near.iter().fold((0.0, 0.0), |sum, p| (sum.0 + p.0 * share, sum.1 + p.1 * share));
                (path[i].0 - mean.0).powi(2) + (path[i].1 - mean.1).powi(2)
            })
            .collect();
        for window in strays.windows(second.min(strays.len()).max(1)) {
            worst = worst.max((window.iter().sum::<f64>() / window.len() as f64).sqrt() as f32);
        }
    }
    worst
}
