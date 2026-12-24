//! Turns a picture by a few degrees, to straighten a crooked horizon.

use crate::fill::Picture;

/// Turns the picture clockwise and cuts off the empty corners. The proportions stay the same, and nothing is enlarged.
pub fn turned(from: &Picture, degrees: f64) -> Picture {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (w, h) = (from.width as f64, from.height as f64);
    let fits = (w / (w * cos + h * sin.abs())).min(h / (w * sin.abs() + h * cos));
    let (width, height) = ((w * fits) as usize, (h * fits) as usize);
    let mut data = vec![0; width * height * 3];
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8);
    let rows = height.div_ceil(threads);
    std::thread::scope(|scope| {
        for (part, lines) in data.chunks_mut(rows * width * 3).enumerate() {
            scope.spawn(move || {
                for (i, pixel) in lines.chunks_exact_mut(3).enumerate() {
                    // From the middle of the new picture to the middle of the old one.
                    let x = (i % width) as f64 + 0.5 - width as f64 / 2.0;
                    let y = (part * rows + i / width) as f64 + 0.5 - height as f64 / 2.0;
                    pixel.copy_from_slice(&sample(from, x * cos + y * sin + w / 2.0 - 0.5, y * cos - x * sin + h / 2.0 - 0.5));
                }
            });
        }
    });
    Picture { width, height, data }
}

/// The same for clips, as an FFmpeg filter. It enlarges the picture back to its size.
pub fn filter(degrees: f64) -> String {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let fits = format!("min(W/(W*{cos}+H*{0}),H/(W*{0}+H*{cos}))", sin.abs());
    // Which places of the old picture go to the corners of the new one.
    let corner = |(i, (x, y)): (usize, (f64, f64))| {
        format!("x{i}='W/2+{fits}*(W*{}+H*{})':y{i}='H/2+{fits}*(H*{}-W*{})'", x * cos, y * sin, y * cos, x * sin)
    };
    let corners: Vec<String> = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)].into_iter().enumerate().map(corner).collect();
    format!("perspective={}:interpolation=cubic", corners.join(":"))
}

/// The color between pixels, taken from 16 of them (Catmull-Rom), which keeps details sharp.
fn sample(from: &Picture, x: f64, y: f64) -> [u8; 3] {
    let (left, top) = (x.floor(), y.floor());
    let (across, down) = (weights((x - left) as f32), weights((y - top) as f32));
    let mut sum = [0.0; 3];
    for (j, down) in down.iter().enumerate() {
        let row = (top as isize + j as isize - 1).clamp(0, from.height as isize - 1) as usize * from.width;
        for (i, across) in across.iter().enumerate() {
            let at = row + (left as isize + i as isize - 1).clamp(0, from.width as isize - 1) as usize;
            (0..3).for_each(|c| sum[c] += down * across * f32::from(from.data[at * 3 + c]));
        }
    }
    sum.map(|s| s.round() as u8)
}

fn weights(t: f32) -> [f32; 4] {
    [
        ((2.0 - t) * t - 1.0) * t / 2.0,
        ((3.0 * t - 5.0) * t * t + 2.0) / 2.0,
        ((4.0 - 3.0 * t) * t + 1.0) * t / 2.0,
        (t - 1.0) * t * t / 2.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A smooth picture whose bright stripe is `degrees` off level.
    fn striped(width: usize, height: usize, degrees: f64) -> Picture {
        let slope = degrees.to_radians().tan();
        let shade = |i: usize| {
            let (x, y) = ((i % width) as f64 - width as f64 / 2.0, (i / width) as f64 - height as f64 / 2.0);
            [(255.0 * (-((y - x * slope) / 6.0).powi(2)).exp()) as u8; 3]
        };
        Picture { width, height, data: (0..width * height).flat_map(shade).collect() }
    }

    #[test]
    fn crooked_line_becomes_level() {
        for degrees in [-7.0, 0.4, 3.0, 15.0] {
            let picture = turned(&striped(600, 400, degrees), -degrees);
            let brightest = |x: usize| (0..picture.height).max_by_key(|y| picture.data[(y * picture.width + x) * 3]).unwrap();
            let (left, right) = (brightest(5), brightest(picture.width - 6));
            assert!(left.abs_diff(right) <= 1, "{degrees}: {left} {right}");
            assert!((picture.width as f64 / picture.height as f64 - 1.5).abs() < 0.01);
        }
    }

    #[test]
    fn no_empty_corners_and_nothing_is_wasted() {
        for (width, height) in [(300, 200), (200, 300), (250, 250)] {
            let white = Picture { width, height, data: vec![255; width * height * 3] };
            for degrees in [-15.0, 5.0] {
                let picture = turned(&white, degrees);
                assert!(picture.data.iter().all(|&v| v == 255));
                assert!(picture.width * 10 > width * 7, "{}", picture.width);
            }
        }
    }
}
