use kadrigo_core::{adjust::{self, Adjust}, scan::MediaFile, tools::Tools, trim};
use std::path::Path;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = Path::new(&a[1]);
    let tools = Tools::locate(Path::new(""));
    let file = MediaFile::open(dir, a[2].clone().into()).unwrap();
    let f = trim::cuts(&tools, &file.path).unwrap().frames;
    let end = f.iter().copied().filter(|t| *t <= 6.0).last().unwrap();
    let work = std::env::temp_dir().join("zs");
    std::fs::create_dir_all(&work).unwrap();
    let t = std::time::Instant::now();
    println!("{:?} {:?}", adjust::save(&tools, &file, dir, (f[0], end), Adjust { steady: true, degrees: 0.0 }, &work, &|_| true), t.elapsed());
}
