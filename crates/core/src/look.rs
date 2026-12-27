//! Noise, light and a crooked horizon in one picture, without AI.
//!
//! All of them are judged with care: a wrong alarm costs the user more than a missed problem.

/// Strength of the noise in the calm places, in levels of brightness. `None` without calm places.
pub fn noise(gray: &[u8], width: usize) -> Option<f32> {
    const TILE: usize = 16;
    let height = gray.len().checked_div(width)?;
    let mut found = Vec::new();
    for top in (1..height.saturating_sub(TILE)).step_by(TILE) {
        for left in (1..width.saturating_sub(TILE)).step_by(TILE) {
            let mean = (0..TILE).map(|y| gray[(top + y) * width + left..][..TILE].iter().map(|&v| u32::from(v)).sum::<u32>()).sum::<u32>() / (TILE * TILE) as u32;
            // Noise is cut off next to black and white.
            if !(25..=230).contains(&mean) {
                continue;
            }
            // The part of every pixel that its neighbors do not explain, also along edges and slopes (Immerkaer).
            let mut rest = 0;
            for y in top..top + TILE {
                for x in left..left + TILE {
                    let row = |y: usize| {
                        let row = &gray[y * width + x - 1..][..3];
                        (i32::from(row[0]) + i32::from(row[2]), i32::from(row[1]))
                    };
                    let ((a, b), (c, d), (e, f)) = (row(y - 1), row(y), row(y + 1));
                    rest += (a + e - 2 * (b + f + c) + 4 * d).abs();
                }
            }
            found.push(rest as f32 / (TILE * TILE) as f32 / 6.0 * (std::f32::consts::PI / 2.0).sqrt());
        }
    }
    if found.len() < 40 {
        return None;
    }
    let tenth = found.len() / 10;
    Some(*found.select_nth_unstable_by(tenth, f32::total_cmp).1)
}

/// Brightness below which there are 2, 50 and 98 percent of the pixels, and the share of pure white.
pub fn light(gray: &[u8]) -> Option<([u8; 3], f32)> {
    let mut counts = [0usize; 256];
    gray.iter().for_each(|&v| counts[usize::from(v)] += 1);
    let below = |share: f32| {
        let mut left = (gray.len() as f32 * share) as usize;
        counts.iter().position(|&count| if count > left { true } else { left -= count; false }).unwrap_or(255) as u8
    };
    (!gray.is_empty()).then(|| ([below(0.02), below(0.5), below(0.98)], counts[253..].iter().sum::<usize>() as f32 / gray.len() as f32))
}

/// Degrees by which a long, straight and nearly level edge is crooked, clockwise, and which part of the width it takes.
pub fn slope(gray: &[u8], width: usize) -> Option<(f32, f32)> {
    let height = gray.len().checked_div(width).filter(|&height| height > 20 && width > 20)?;
    const STEPS: usize = 121; // from -12 to 12 degrees
    let tangent: Vec<f32> = (0..STEPS).map(|i| ((i as f32 * 0.2 - 12.0).to_radians()).tan()).collect();
    let rows = height * 2;
    // Edges that get darker downwards and those that get brighter are different lines.
    let mut votes = vec![0u16; STEPS * rows * 2];
    let at = |x: usize, y: usize| i32::from(gray[y * width + x]);
    let mut points = Vec::new();
    for y in 2..height - 2 {
        for x in 1..width - 1 {
            let step = |y: usize| at(x, y + 1) - at(x, y - 1);
            let down = (at(x - 1, y + 1) + 2 * at(x, y + 1) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2 * at(x, y - 1) + at(x + 1, y - 1));
            let across = (at(x + 1, y - 1) + 2 * at(x + 1, y) + at(x + 1, y + 1)) - (at(x - 1, y - 1) + 2 * at(x - 1, y) + at(x - 1, y + 1));
            // Only the strongest place across the edge, and only edges that are nearly level.
            let peak = step(y).abs();
            if down.abs() >= 60 && across.abs() * 3 < down.abs() && peak >= step(y - 1).abs() && peak > step(y + 1).abs() {
                points.push((x, y, usize::from(down > 0)));
            }
        }
    }
    for &(x, y, side) in &points {
        for (i, tangent) in tangent.iter().enumerate() {
            // Height of the line in the middle of the picture.
            let middle = y as f32 - (x as f32 - width as f32 / 2.0) * tangent + height as f32 / 2.0;
            votes[(side * STEPS + i) * rows + (middle as usize).min(rows - 1)] += 1;
        }
    }
    let best = (0..votes.len()).max_by_key(|&i| votes[i])?;
    let (side, i, row) = (best / rows / STEPS, best / rows % STEPS, best % rows);
    // How much of the width the line really covers, in twentieths.
    let mut covered = [0usize; 20];
    for &(x, y, s) in &points {
        let middle = y as f32 - (x as f32 - width as f32 / 2.0) * tangent[i] + height as f32 / 2.0;
        if s == side && (middle - row as f32 - 0.5).abs() <= 1.5 {
            covered[x * 20 / width] += 1;
        }
    }
    let full = covered.iter().filter(|&&count| count * 20 >= width / 2).count();
    Some((i as f32 * 0.2 - 12.0, full as f32 / 20.0))
}

/// How much the horizon is crooked, or `None` without a long line. Straight walls next to a crooked line mean that it is
/// only seen at an angle, like a roof or a road.
pub fn tilt(gray: &[u8], width: usize, least: f32) -> Option<f32> {
    let (level, cover) = slope(gray, width)?;
    if cover < least {
        return None;
    }
    let height = gray.len() / width;
    let sideways: Vec<u8> = (0..gray.len()).map(|i| gray[(i % height) * width + i / height]).collect();
    match slope(&sideways, height) {
        Some((upright, cover)) if cover >= 0.4 && (upright + level).abs() > 1.0 => None,
        _ => Some(level),
    }
}

/// Whether nearly everything along the edges of the picture is white.
pub fn on_white(gray: &[u8], width: usize) -> bool {
    let height = gray.len().checked_div(width).unwrap_or(0);
    let edge = (0..gray.len()).filter(|i| i % width == 0 || i % width == width - 1 || i / width == 0 || i / width + 1 == height);
    let (white, all) = edge.fold((0, 0), |(white, all), i| (white + usize::from(gray[i] >= 245), all + 1));
    white * 10 > all * 8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bright sky over a dark sea, with noise of the given strength.
    fn sea(degrees: f32, noise: i32) -> Vec<u8> {
        let mut seed = 7u32;
        (0..640 * 400)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let (x, y) = ((i % 640) as f32 - 320.0, (i / 640) as f32 - 180.0);
                let value = if y > x * degrees.to_radians().tan() { 70 } else { 190 };
                (value + (seed >> 16) as i32 % (2 * noise + 1) - noise) as u8
            })
            .collect()
    }

    #[test]
    fn measures_the_horizon() {
        for degrees in [-4.0, 0.0, 2.0] {
            assert!((tilt(&sea(degrees, 3), 640, 0.65).unwrap() - degrees).abs() < 0.3);
        }
        assert_eq!(tilt(&vec![90; 640 * 400], 640, 0.65), None);
    }

    #[test]
    fn walls_that_stand_straight_mean_that_the_line_is_not_a_horizon() {
        let mut street = sea(4.0, 0);
        for y in 0..400 {
            street[y * 640 + 200..][..40].fill(20);
        }
        assert_eq!(tilt(&street, 640, 0.65), None);
    }

    #[test]
    fn measures_noise_and_light() {
        assert!(noise(&sea(0.0, 0), 640).unwrap() < 0.5);
        assert!((noise(&sea(0.0, 15), 640).unwrap() - 9.0).abs() < 1.5);
        assert_eq!(noise(&vec![0; 640 * 400], 640), None);
        assert_eq!(light(&sea(0.0, 0)), Some(([70, 70, 190], 0.0)));
        assert_eq!(light(&[]), None);
        assert!(on_white(&vec![255; 640 * 400], 640) && !on_white(&sea(0.0, 0), 640));
    }
}
