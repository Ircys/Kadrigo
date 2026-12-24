//! Saves one frame of a clip as a photo. A frame in 4K has 8 MP, twice as much as agencies ask for.

use crate::scan::{MediaFile, UNFINISHED, new_name};
use crate::tools::{Tools, command, run};
use crate::write::rename;
use crate::{convert, preview, retouch, turn};
use crate::fill::Picture;
use std::fs;
use std::path::{Path, PathBuf};

/// Saved frames land here, inside the folder with originals.
pub const FOLDER: &str = "Frames";

/// Saves the frame that appears at `at` seconds, turned clockwise by `degrees`, and returns its path relative to `source`.
/// `work` is an empty folder for this frame only.
pub fn save(tools: &Tools, file: &MediaFile, source: &Path, at: f64, degrees: f64, work: &Path) -> Result<PathBuf, String> {
    let failed = |e: std::io::Error| format!("Could not save the frame: {e}");
    let (picture, raw) = (work.join("frame.ppm"), work.join("frame.raw"));
    let clip = std::path::absolute(&file.path).map_err(failed)?;
    let mut ffmpeg = command(&tools.ffmpeg);
    // Just before the frame, because an earlier time would be dropped with it.
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-ss", &format!("{:.6}", (at - 0.0005).max(0.0)), "-i"]).arg(clip);
    let colors = convert::ordinary_colors(&mut ffmpeg, tools, &file.path, work)?;
    ffmpeg.args(["-map", "0:v:0", "-frames:v", "1", "-vf"]);
    ffmpeg.arg(format!("{colors}:flags=accurate_rnd+full_chroma_int+full_chroma_inp,format=rgb24"));
    ffmpeg.args(["-c:v", "ppm", "-f", "image2", "-update", "1"]).arg(std::path::absolute(&picture).map_err(failed)?);
    run(&mut ffmpeg, None, "FFmpeg")?;
    let bytes = fs::read(&picture).map_err(|_| preview::unreadable())?;
    let mut pixels = bytes.as_slice();
    let (width, height) = preview::ppm_size(&mut pixels).ok_or_else(preview::unreadable)?;
    let mut picture = Picture { width, height, data: pixels.to_vec() };
    if degrees != 0.0 {
        picture = turn::turned(&picture, degrees);
    }
    fs::write(&raw, &picture.data).map_err(failed)?;

    let folder = source.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create the Frames folder: {e}"))?;
    let name = new_name(&folder, &file.rel.with_extension("jpg"), "frame");
    let partial = folder.join(format!("{UNFINISHED}{name}"));
    let result = retouch::encode(tools, (picture.width, picture.height), &raw, &partial)
        .and_then(|()| tags(tools, &file.path, &partial, &convert::srgb_file(work)?))
        .and_then(|()| rename(&partial, &folder.join(&name)).map_err(failed));
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.map(|()| Path::new(FOLDER).join(name))
}

/// Clips and photos keep the date and the camera under different names.
fn tags(tools: &Tools, clip: &Path, photo: &Path, srgb: &Path) -> Result<(), String> {
    let path = |p: &Path| p.to_string_lossy().into_owned();
    let mut args = ["-overwrite_original", "-m", "-tagsfromfile"].map(String::from).to_vec();
    args.push(path(clip));
    // The last one that exists wins. Local camera time is better than CreateDate, which is often in UTC.
    args.extend(["CreateDate", "CreationDate", "DateTimeOriginal"].map(|tag| format!("-ExifIFD:DateTimeOriginal<{tag}")));
    args.extend(["-IFD0:Make<Make", "-IFD0:Model<Model", "-ExifIFD:ColorSpace#=1"].map(String::from));
    args.push(format!("-icc_profile<={}", path(srgb)));
    args.push(path(photo));
    tools.exiftool(&args).map(|_| ())
}
