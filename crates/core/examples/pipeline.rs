//! The whole path without the window and without AI, to check the bundled tools:
//! `pipeline <tools folder> <source folder> <output folder> [quick]`, where quick leaves out trimming and retouching

use std::path::{Path, PathBuf};
use std::time::Instant;
use kadrigo_core::adjust::{self, Adjust};
use kadrigo_core::fill::Rect;
use kadrigo_core::moving::Clip;
use kadrigo_core::retouch::{Area, Effect, Session};
use kadrigo_core::scan::{self, Kind, MediaFile};
use kadrigo_core::{ai, convert, preview, tools::Tools, trim, write};

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [resources, source, output, rest @ ..] = args.as_slice() else {
        panic!("pipeline <tools> <source> <output> [quick]");
    };
    let quick = !rest.is_empty();
    let tools = Tools::locate(resources);
    tools.check().expect("tools");
    let files = scan::scan(source, Some(output)).expect("scan");
    write::check_output(source, output, files.iter().map(|f| f.size).sum()).expect("output folder");
    let work = std::env::temp_dir().join(format!("kadrigo-pipeline-{}", std::process::id()));
    let mut failed = 0;
    for file in &files {
        let start = Instant::now();
        let result = preview::make(&tools, file, &work).and_then(|p| {
            let bytes: usize = p.frames.iter().map(|f| f.jpeg.len()).sum();
            let seen = start.elapsed().as_secs_f32();
            let (must, may) = (p.info.fix.clone().filter(|fix| fix.must), p.info.fix.clone().filter(|fix| !fix.must));
            write::write(&tools, &file.clone().converted(must), output, &ai::sample(file).meta)?;
            if may.is_some() {
                let folder = std::env::temp_dir().join(format!("kadrigo-converted-{}", std::process::id()));
                let saved = write::write(&tools, &file.clone().converted(may), &folder, &ai::sample(file).meta)?;
                let saved = MediaFile::open(&folder, saved.strip_prefix(&folder).map_err(|e| e.to_string())?.into())?;
                if let Some(fix) = preview::make(&tools, &saved, &work)?.info.fix {
                    return Err(format!("Still to be converted to {}", fix.label));
                }
            }
            let clean = write::clean(&tools, file, &work.join("clean")).map_err(|e| format!("Without metadata: {e}"))?;
            std::fs::remove_file(clean).map_err(|e| e.to_string())?;
            let saved = start.elapsed().as_secs_f32();
            let mut plain = file.clone();
            if scan::is_other_clip(&file.path) {
                plain.path = work.join("plain.mp4");
                plain.rel.set_extension("mp4");
                convert::plain_clip(&tools, file, &plain.path, &work.join("plain"))?;
            }
            let edited = if quick { 0 } else { edit(&tools, &plain, &std::env::temp_dir().join("kadrigo-edits"))? };
            Ok(format!(
                "{}x{} {:.1}s {:.0}fps, {} frames, {} kB of {} kB{}{}, preview {seen:.1}s, save {:.1}s, edit {:.1}s to {} kB",
                p.info.width, p.info.height, p.info.duration, p.info.fps, p.frames.len(), bytes / 1000,
                file.size / 1000, if p.info.damaged { ", DAMAGED" } else { "" }, p.info.fix.map(|fix| format!(", {}", fix.label)).unwrap_or_default(), saved - seen, start.elapsed().as_secs_f32() - saved, edited / 1000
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

/// Trims a clip and retouches the photo or the shorter clip. Returns the size of the last file.
fn edit(tools: &Tools, file: &MediaFile, folder: &Path) -> Result<u64, String> {
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let work = folder.join("work");
    let rel = if file.kind == Kind::Video {
        std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        let steady = adjust::save(tools, file, folder, (0.5, 0.9), &Adjust { steady: true, degrees: 1.5, ..Default::default() }, &work, &|_| true)?;
        trim::slow(tools, file, folder, &steady, 2)?;
        let part = MediaFile::open(folder, trim::cut(tools, file, folder, (0.5, 1.5), &|_| true)?)?;
        let clip = Clip::open(tools, &part.path)?;
        let mark = |effect, x, y| clip.mark(tools, effect, clip.count() / 2, Rect { x, y, width: 300, height: 120 }, &|_| true);
        let marks = [mark(Effect::Remove, clip.width / 3, clip.height / 5)?, mark(Effect::Blur, clip.width / 2, clip.height / 2)?];
        clip.draft(tools, &part.path, &marks, &folder.join("draft.mp4"))?;
        clip.save(tools, &part, folder, &marks, &|_| true)?
    } else {
        let mut session = Session::open(tools, file, &work)?;
        session.apply(Effect::Remove, &Area::Box { x: 1000.0, y: 700.0, width: 300.0, height: 200.0 })?;
        session.apply(Effect::Blur, &Area::Brush { points: vec![(200.0, 200.0), (600.0, 400.0)], radius: 60.0 })?;
        session.save(tools, file, folder, None)?
    };
    let made = MediaFile::open(folder, rel)?;
    preview::make(tools, &made, &work)?;
    Ok(made.size)
}
