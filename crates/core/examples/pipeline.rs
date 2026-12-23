//! The whole path without the window and without AI, to check the bundled tools:
//! `pipeline <tools folder> <source folder> <output folder>`

use std::path::PathBuf;
use std::time::Instant;
use kadrigo_core::{ai, preview, scan, tools::Tools, write};

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [resources, source, output] = args.as_slice() else {
        panic!("pipeline <tools> <source> <output>");
    };
    let tools = Tools::locate(resources);
    tools.check().expect("tools");
    let files = scan::scan(source, Some(output)).expect("scan");
    write::check_output(source, output, files.iter().map(|f| f.size).sum()).expect("output folder");
    let work = std::env::temp_dir().join("kadrigo-pipeline");
    let mut failed = 0;
    for file in &files {
        let start = Instant::now();
        let result = preview::make(&tools, file, &work).and_then(|p| {
            let bytes: usize = p.frames.iter().map(|f| f.jpeg.len()).sum();
            let seen = start.elapsed().as_secs_f32();
            write::write(&tools, file, output, &ai::sample(file).meta)?;
            Ok(format!(
                "{}x{} {:.1}s {:.0}fps, {} frames, {} kB of {} kB, preview {seen:.1}s, save {:.1}s",
                p.info.width, p.info.height, p.info.duration, p.info.fps, p.frames.len(), bytes / 1000,
                file.size / 1000, start.elapsed().as_secs_f32() - seen
            ))
        });
        match result {
            Ok(line) => println!("OK   {}: {line}", file.rel.display()),
            Err(e) => {
                failed += 1;
                println!("FAIL {}: {e}", file.rel.display());
            }
        }
    }
    println!("{} files, {failed} failed", files.len());
}
