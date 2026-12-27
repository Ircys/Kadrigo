//! Evens out a shaky clip and straightens a crooked one. Both enlarge the picture a little, which crops the edges.

use crate::convert;
use crate::scan::{MediaFile, UNFINISHED, new_name};
use crate::tools::{PROGRESS, Progress, Tools, command, run_long};
use crate::trim::{self, H264};
use crate::turn;
use crate::write::rename;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Default)]
pub struct Adjust {
    pub steady: bool,
    /// How far to turn the picture clockwise.
    pub degrees: f64,
    /// FFmpeg filters that change the light or remove noise, or an empty text.
    pub filters: String,
}

/// Saves the part between two times from `trim::cuts` as a new clip next to the trimmed ones and returns its path
/// relative to `source`. `work` is an empty folder for this clip only.
pub fn save(
    tools: &Tools,
    file: &MediaFile,
    source: &Path,
    (start, end): (f64, f64),
    adjust: &Adjust,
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
    let name = new_name(&folder, &file.rel, if !adjust.filters.is_empty() { "fixed" } else if adjust.steady { "steady" } else if adjust.degrees != 0.0 { "straight" } else { "cut" });
    let partial = folder.join(format!("{UNFINISHED}{name}"));

    // The filters work with eight bits, so H.265 and HDR gain nothing here. Copies become H.264 anyway.
    let original = trim::encoder(tools, &file.path)?;
    let (format, encoder) = if original.contains(&"prores_ks") { ("yuv422p", original) } else { ("yuv420p", H264) };
    let clip = std::path::absolute(&file.path).map_err(failed)?;
    let hdr = convert::bright(tools, &file.path);
    // Both passes have to see the same frames. FFmpeg starts in `work`, where the first one leaves the movements.
    let pass = |filter: &str| -> Result<Command, String> {
        let mut ffmpeg = command(&tools.ffmpeg);
        ffmpeg.args(PROGRESS).args(["-v", "error", "-nostdin", "-y", "-ss", &format!("{:.6}", (start - 0.0005).max(0.0)), "-i"]).arg(&clip);
        let colors = match hdr {
            Some(signal) => convert::darken(&mut ffmpeg, signal, work)?.to_string(),
            None => format!("format={format}"),
        };
        ffmpeg.current_dir(work).args(["-map", "0:v:0", "-vf", &format!("{colors},{filter}")]);
        ffmpeg.args(["-copypriorss", "0", "-fps_mode", "passthrough", "-enc_time_base", "demux"]);
        ffmpeg.args(["-frames:v", &count.to_string(), "-t", &format!("{:.6}", end - start)]);
        Ok(ffmpeg)
    };
    let (mut filters, mut before) = (String::new(), 0.0);
    if adjust.steady {
        // Finding the movements takes about a third of the time.
        before = 0.3;
        let mut find = pass("vidstabdetect=shakiness=6:accuracy=15:result=moves.trf")?;
        run_long(find.args(["-f", "null", "-"]), count, &|part| progress(part * before))?;
        // Movements slower than a second or two are meant to be there, for example when the camera follows something.
        let second = (count as f64 / (end - start)).round().max(1.0);
        filters = format!("vidstabtransform=input=moves.trf:smoothing={second}:optzoom=1:interpol=bicubic,");
    }
    if !adjust.filters.is_empty() {
        filters = format!("{},{filters}", adjust.filters);
    }
    if adjust.degrees != 0.0 {
        filters += &format!("{},", turn::filter(adjust.degrees));
    }
    let mut ffmpeg = pass(&format!("{filters}format={format}"))?;
    // Only the first sound track: the second one of new iPhones is in a format that FFmpeg does not know.
    ffmpeg.args(["-map", "0:a:0?", "-c:a", "copy", "-map_metadata", "0", "-movflags", "+faststart"]).args(encoder).arg(&partial);
    let result = run_long(&mut ffmpeg, count, &|part| progress(before + part * (1.0 - before))).and_then(|()| {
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
