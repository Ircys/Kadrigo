//! Straightens a crooked clip. The picture gets a little larger, which crops the edges.

use crate::convert;
use crate::scan::{MediaFile, UNFINISHED, new_name};
use crate::tools::{PROGRESS, Progress, Tools, command, run_long};
use crate::trim::{self, H264};
use crate::turn;
use crate::write::rename;
use std::fs;
use std::path::{Path, PathBuf};

/// Saves the part between two times from `trim::cuts` as a new clip, turned clockwise by `degrees`, and returns its path
/// relative to `source`. `work` is an empty folder for this clip only.
pub fn save(
    tools: &Tools,
    file: &MediaFile,
    source: &Path,
    (start, end): (f64, f64),
    degrees: f64,
    work: &Path,
    progress: Progress,
) -> Result<PathBuf, String> {
    let failed = |e: std::io::Error| format!("Could not save the clip: {e}");
    let inside = |time: &&f64| (start - 0.001..end - 0.001).contains(*time);
    let count = trim::cuts(tools, &file.path)?.frames.iter().filter(inside).count();
    if count == 0 {
        return Err("This part of the clip is empty. Pick another start or end.".into());
    }
    let folder = std::path::absolute(source.join(trim::FOLDER)).map_err(failed)?;
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create the Trimmed folder: {e}"))?;
    let name = new_name(&folder, &file.rel, "straight");
    let partial = folder.join(format!("{UNFINISHED}{name}"));

    // The filters work with eight bits, so H.265 and HDR gain nothing here. Copies become H.264 anyway.
    let original = trim::encoder(tools, &file.path)?;
    let (format, encoder) = if original.contains(&"prores_ks") { ("yuv422p", original) } else { ("yuv420p", H264) };
    let clip = std::path::absolute(&file.path).map_err(failed)?;
    let hdr = convert::bright(tools, &file.path);
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(PROGRESS).args(["-v", "error", "-nostdin", "-y", "-ss", &format!("{:.6}", (start - 0.0005).max(0.0)), "-i"]).arg(&clip);
    let colors = match hdr {
        Some(signal) => convert::darken(&mut ffmpeg, signal, work)?.to_string(),
        None => format!("format={format}"),
    };
    ffmpeg.current_dir(work).args(["-map", "0:v:0", "-vf", &format!("{colors},{},format={format}", turn::filter(degrees))]);
    ffmpeg.args(["-copypriorss", "0", "-fps_mode", "passthrough", "-enc_time_base", "demux"]);
    ffmpeg.args(["-frames:v", &count.to_string(), "-t", &format!("{:.6}", end - start)]);
    // Only the first sound track: the second one of new iPhones is in a format that FFmpeg does not know.
    ffmpeg.args(["-map", "0:a:0?", "-c:a", "copy", "-map_metadata", "0", "-movflags", "+faststart"]).args(encoder).arg(&partial);
    let result = run_long(&mut ffmpeg, count, progress).and_then(|()| {
        if trim::cuts(tools, &partial)?.frames.len() != count + 1 {
            return Err("The check of the new clip failed: some frames are missing.".into());
        }
        rename(&partial, &folder.join(&name)).map_err(failed)
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.map(|()| Path::new(trim::FOLDER).join(name))
}
