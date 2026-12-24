//! Tells whether anything in a picture is sharp, without AI.
//!
//! Around a sharp edge fine details are strong next to coarse ones, and blurring takes the fine ones first.
//! One sharp place is enough: a blurred background is often on purpose.

/// Longer side of the picture that is measured. Agencies look at files in full size, but a very large
/// photo that is only a little soft still sells.
pub const SIDE: u32 = 3000;

/// Side of the squares that are measured one by one.
const TILE: usize = 32;
/// Squares with weaker shapes, such as sky, say nothing.
const LEAST_CONTRAST: f32 = 30.0;
/// Below this, a picture looks out of focus also when it is not enlarged. Sharp files have 0.14 and more.
const LEAST_DETAIL: f32 = 0.06;

/// `None` when the picture has too few shapes to tell.
pub fn is_blurred(gray: &[u8], width: usize) -> Option<bool> {
    detail(gray, width).map(|detail| detail < LEAST_DETAIL)
}

/// Strength of fine details next to coarse ones in the sharpest places.
pub fn detail(gray: &[u8], width: usize) -> Option<f32> {
    let height = gray.len().checked_div(width)?;
    let (across, down) = (width / TILE, height / TILE);
    if across * down == 0 {
        return None;
    }
    let sharp: Vec<f32> = gray.iter().map(|&v| f32::from(v)).collect();
    let fine = blur(&sharp, width, &[1]);
    // Three passes come close to a Gauss curve with a radius of 4 pixels.
    let coarse = blur(&fine, width, &[3, 4, 4]);
    let mean = |a: &[f32], b: &[f32], tile: usize| {
        let (x, y) = (tile % across * TILE, tile / across * TILE);
        let row = |row: usize| (y + row) * width + x..(y + row) * width + x + TILE;
        let sum: f32 = (0..TILE).map(|r| a[row(r)].iter().zip(&b[row(r)]).map(|(a, b)| (a - b) * (a - b)).sum::<f32>()).sum();
        sum / (TILE * TILE) as f32
    };
    let tiles: Vec<(f32, f32)> = (0..across * down).map(|tile| (mean(&sharp, &fine, tile), mean(&fine, &coarse, tile))).collect();
    // The calmest places show how strong the noise is.
    let noise = *sorted(tiles.iter().map(|t| t.0)).get(tiles.len() / 20)?;
    let details = sorted(tiles.iter().filter(|t| t.1 > LEAST_CONTRAST).map(|t| (t.0 - noise).max(0.0) / t.1));
    if details.len() < 20 { None } else { details.get(details.len() * 98 / 100).copied() }
}

fn sorted(values: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut values: Vec<f32> = values.collect();
    values.sort_by(f32::total_cmp);
    values
}

/// Averages over `radius` pixels to every side, once for each radius.
fn blur(picture: &[f32], width: usize, radii: &[usize]) -> Vec<f32> {
    let mut now = picture.to_vec();
    for &radius in radii {
        let mut rows = vec![0.0; now.len()];
        for (from, to) in now.chunks_exact(width).zip(rows.chunks_exact_mut(width)) {
            let share = 1.0 / (2 * radius + 1) as f32;
            let at = |x: isize| from[x.clamp(0, width as isize - 1) as usize];
            let mut sum: f32 = (-(radius as isize)..=radius as isize).map(at).sum();
            for (x, to) in to.iter_mut().enumerate() {
                *to = sum * share;
                sum += at((x + radius + 1) as isize) - at(x as isize - radius as isize);
            }
        }
        // Down the picture whole rows are added at once, which is much faster than going column by column.
        let height = now.len() / width;
        let row = |y: isize| &rows[y.clamp(0, height as isize - 1) as usize * width..][..width];
        let share = 1.0 / (2 * radius + 1) as f32;
        let mut sum = vec![0.0; width];
        for y in -(radius as isize)..=radius as isize {
            sum.iter_mut().zip(row(y)).for_each(|(sum, v)| *sum += v);
        }
        for (y, to) in now.chunks_exact_mut(width).enumerate() {
            to.iter_mut().zip(&sum).for_each(|(to, sum)| *to = sum * share);
            let (add, take) = (row((y + radius + 1) as isize), row(y as isize - radius as isize));
            sum.iter_mut().zip(add.iter().zip(take)).for_each(|(sum, (add, take))| *sum += add - take);
        }
    }
    now
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Boxes with some noise, blurred by `radii`.
    fn picture(radii: &[usize]) -> Vec<u8> {
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as f32 / 65536.0 * 5.0
        };
        let boxes: Vec<f32> = (0..640 * 480).map(|i| if (i % 640 / 50 + i / 640 / 50) % 2 == 0 { 60.0 } else { 180.0 }).collect();
        blur(&boxes, 640, radii).into_iter().map(|v| (v + noise()) as u8).collect()
    }

    #[test]
    fn one_sharp_place_is_enough() {
        assert_eq!(is_blurred(&picture(&[]), 640), Some(false));
        assert_eq!(is_blurred(&picture(&[2, 2, 2]), 640), Some(true));
        let mut mixed = picture(&[2, 2, 2]);
        mixed[..640 * 100].copy_from_slice(&picture(&[])[..640 * 100]);
        assert_eq!(is_blurred(&mixed, 640), Some(false));
        assert_eq!(is_blurred(&vec![120; 640 * 480], 640), None);
        assert_eq!(is_blurred(&[], 0), None);
    }
}
