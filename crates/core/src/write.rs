//! Writes metadata into a copy of the file and checks the result.

use crate::convert;
use crate::fragments;
use crate::meta::Metadata;
use crate::scan::{Kind, MediaFile, UNFINISHED, is_png};
use crate::tools::Tools;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

/// Checks the output folder before a batch starts.
pub fn check_output(source: &Path, output: &Path, needed: u64) -> Result<(), String> {
    fs::create_dir_all(output).map_err(|e| format!("Could not create the folder for finished files: {e}"))?;
    let same = match (source.canonicalize(), output.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => source == output,
    };
    if same {
        return Err("The folder for finished files must be different from the folder with originals.".into());
    }
    let free = fs4::available_space(output).unwrap_or(u64::MAX);
    // 5% extra for metadata and temporary files.
    if free < needed + needed / 20 {
        return Err(format!(
            "Not enough disk space: {} needed, {} free.",
            gigabytes(needed + needed / 20),
            gigabytes(free)
        ));
    }
    Ok(())
}

fn gigabytes(bytes: u64) -> String {
    format!("{:.1} GB", bytes as f64 / 1e9)
}

/// Copies the file to `output`, adds the metadata to the copy and checks the result.
/// Only a checked file appears under the final name.
pub fn write(tools: &Tools, file: &MediaFile, output: &Path, meta: &Metadata) -> Result<PathBuf, String> {
    finish(file, output.join(&file.copy), |partial| write_partial(tools, file, partial, meta))
}

/// Saves a copy without the texts, camera, date, place and anything else that is not the picture or the sound.
pub fn clean(tools: &Tools, file: &MediaFile, output: &Path) -> Result<PathBuf, String> {
    finish(file, output.join(&file.rel), |partial| {
        let hash = |path: &Path| match file.kind {
            Kind::Photo if is_bmp(path) => Ok(String::new()),
            Kind::Photo => image_hash(tools, path),
            Kind::Video => fragments::bare_hash(tools, path),
        };
        match file.kind {
            Kind::Photo => {
                fs::copy(&file.path, partial).map_err(|e| format!("Could not copy the file: {e}"))?;
                make_writable(partial)?;
                // A BMP has no room for texts, and ExifTool does not write to it.
                if !is_bmp(partial) {
                    let mut args = with_path(&CLEAN, partial);
                    args.extend((0..4).flat_map(|page| PAGE.map(|tag| format!("-IFD{page}:{tag}="))));
                    tools.exiftool(&args)?;
                }
            }
            Kind::Video => fragments::strip(tools, &file.path, partial)?,
        }
        if !tools.exiftool(&with_path(&LEFT, partial))?.trim().is_empty() {
            return Err("Some metadata could not be removed, so the copy was not saved.".into());
        }
        if hash(&file.path)? != hash(partial)? {
            return Err("The check after saving failed: the picture in the copy differs from the original.".into());
        }
        Ok(())
    })
}

/// The color profile and the way up stay, because without them the picture looks different.
const CLEAN: [&str; 9] = [
    "-overwrite_original", "-m", "-all=", "-CommonIFD0=", "--ICC_Profile:all", "-tagsfromfile", "@", "-ColorSpaceTags", "-Orientation",
];
/// A TIFF keeps these next to the size of the picture, on every page.
const PAGE: [&str; 11] = [
    "ImageDescription", "DocumentName", "PageName", "Make", "Model", "Software", "HostComputer", "CameraSerialNumber", "Artist", "Copyright", "ModifyDate",
];
/// Anything found here stops the save. Maps of brightness and depth in phone photos come with numbers that only describe the map.
const LEFT: [&str; 25] = [
    "-s3", "-XMP:all", "--XMP-x:all", "--XMP-hdrgm:all", "--XMP-HDRGainMap:all", "--XMP-apdi:all", "--XMP-depthData:all", "--XMP-GContainer:all",
    "-IPTC:all", "-GPS:all", "-MakerNotes:all", "-JUMBF:all", "-Photoshop:all", "-ItemList:all", "-UserData:all", "-Keys:all",
    "-Make", "-Artist", "-Software", "-DocumentName", "-HostComputer", "-CameraSerialNumber", "-ImageDescription", "-DateTimeOriginal", "-PNG:Description",
];

fn with_path(args: &[&str], path: &Path) -> Vec<String> {
    args.iter().map(|arg| arg.to_string()).chain([path.to_string_lossy().into_owned()]).collect()
}

fn is_bmp(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("bmp"))
}

/// Makes a file under a temporary name and renames it when it is ready.
fn finish(file: &MediaFile, target: PathBuf, make: impl FnOnce(&Path) -> Result<(), String>) -> Result<PathBuf, String> {
    if same_file(&file.path, &target) {
        return Err("The finished file would replace the original, so it was not saved.".into());
    }
    let folder = target.parent().ok_or("Invalid file path.")?;
    fs::create_dir_all(folder).map_err(|e| format!("Could not create the folder: {e}"))?;

    let name = target.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let partial = folder.join(format!("{UNFINISHED}{name}"));
    let result = make(&partial).and_then(|()| {
        rename(&partial, &target).map_err(|e| {
            if busy(&e) && target.exists() {
                return format!("Could not replace {name}. Close it in other programs and try again.");
            }
            format!("Could not save the finished file: {e}")
        })
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.map(|()| target)
}

/// Renames a finished file. An antivirus or the search index of Windows often opens a new file for a moment,
/// and an open file cannot be renamed.
pub(crate) fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..30 {
        match fs::rename(from, to) {
            Err(e) if busy(&e) => sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
    fs::rename(from, to)
}

fn busy(error: &io::Error) -> bool {
    const ACCESS_DENIED: i32 = 5;
    const SHARING_VIOLATION: i32 = 32;
    cfg!(windows) && matches!(error.raw_os_error(), Some(ACCESS_DENIED | SHARING_VIOLATION))
}

fn same_file(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

fn write_partial(tools: &Tools, file: &MediaFile, partial: &Path, meta: &Metadata) -> Result<(), String> {
    let silent = file.silent && file.kind == Kind::Video && has_sound(tools, &file.path)?;
    let repacked = silent || (file.kind == Kind::Video && fragments::has_fragments(&file.path));
    if let Some(fix) = &file.fix {
        // With the whole name: an iPhone saves a photo and a clip as IMG_1.HEIC and IMG_1.MOV.
        let mut work = partial.as_os_str().to_owned();
        work.push(".work");
        let work = PathBuf::from(work);
        fs::create_dir_all(&work).map_err(|e| format!("Working folder: {e}"))?;
        let converted = convert::convert(tools, file, fix, partial, &work);
        let _ = fs::remove_dir_all(&work);
        converted?;
    } else if repacked {
        fragments::repack(tools, &file.path, partial, silent)?;
    } else {
        fs::copy(&file.path, partial).map_err(|e| format!("Could not copy the file: {e}"))?;
        make_writable(partial)?;
    }

    // A converted picture is compared with itself: writing the texts must not change it.
    let compared = if file.fix.is_some() { partial } else { file.path.as_path() };
    let repacked = repacked && file.fix.is_none();
    let hash = |path| if repacked { fragments::stream_hash(tools, path, silent) } else { image_hash(tools, path) };
    let before = hash(compared)?;

    let mut args = write_args(file.kind, meta);
    if is_png(partial) {
        // Texts of the format itself, left by graphics programs.
        args.extend(["Title", "Description", "Comment"].map(|tag| format!("-PNG:{tag}=")));
        // Before the picture, because some programs stop reading there.
        args.extend(["-api", "PNGEarlyXMP=1"].map(String::from));
    }
    args.push(partial.to_string_lossy().into_owned());
    tools.exiftool(&args)?;

    let saved = read(tools, partial)?;
    if saved != *meta {
        return Err("The check after saving failed: the metadata in the file differs from what you entered.".into());
    }
    if before != hash(partial)? {
        return Err("The check after saving failed: the picture in the copy differs from the original.".into());
    }
    Ok(())
}

fn has_sound(tools: &Tools, path: &Path) -> Result<bool, String> {
    let format = tools.exiftool(&["-s3".into(), "-AudioFormat".into(), path.to_string_lossy().into_owned()])?;
    Ok(!format.trim().is_empty())
}

/// A copy of a read-only file (from a memory card, for example) is read-only too.
#[allow(clippy::permissions_set_readonly_false)]
fn make_writable(path: &Path) -> Result<(), String> {
    let mut permissions = fs::metadata(path).map_err(|e| e.to_string())?.permissions();
    if permissions.readonly() {
        permissions.set_readonly(false);
        fs::set_permissions(path, permissions).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn write_args(kind: Kind, meta: &Metadata) -> Vec<String> {
    // -m: a title of 70 characters is fine for Adobe, although IPTC recommends 64.
    let mut args = ["-overwrite_original", "-P", "-m"].map(String::from).to_vec();
    if kind == Kind::Photo {
        args.push("-codedcharacterset=UTF8".into());
    }
    let mut set = |tag: &str, value: &str| args.push(format!("-{tag}={value}"));

    set("XMP-dc:Title", &meta.title);
    set("XMP-photoshop:Headline", &meta.title);
    set("XMP-dc:Description", &meta.description);
    for keyword in &meta.keywords {
        set("XMP-dc:Subject", keyword);
    }
    match kind {
        Kind::Photo => {
            set("IPTC:ObjectName", &meta.title);
            set("IPTC:Headline", &meta.title);
            set("IPTC:Caption-Abstract", &meta.description);
            for keyword in &meta.keywords {
                set("IPTC:Keywords", keyword);
            }
            set("IFD0:ImageDescription", &meta.description);
            set("IPTCDigest", "new");
            // Windows Explorer fields: old texts by someone else must not stay in the file.
            for tag in ["XPTitle", "XPSubject", "XPKeywords", "XPComment"] {
                set(&format!("IFD0:{tag}"), "");
            }
        }
        Kind::Video => {
            let joined = meta.keywords.join(", ");
            set("ItemList:Title", &meta.title);
            set("ItemList:Description", &meta.description);
            set("ItemList:Keyword", &joined);
            // Windows Properties show the description under Comments and the keywords under Tags.
            set("ItemList:Comment", &meta.description);
            for keyword in &meta.keywords {
                set("Microsoft:Category", keyword);
            }
            // When Keys has the same field too, Windows shows neither.
            // The rest are older fields left by phones and older programs.
            for group in ["Keys", "UserData"] {
                for tag in ["Title", "Description", "Keywords", "Comment"] {
                    set(&format!("{group}:{tag}"), "");
                }
            }
        }
    }
    args
}

/// Reads the texts from a file (from XMP, which photos and clips share).
pub fn read(tools: &Tools, path: &Path) -> Result<Metadata, String> {
    // JSONQ: texts such as "1.50" or "True" come back as they are, not as numbers and flags.
    let mut args: Vec<String> =
        ["-j", "-api", "StructFormat=JSONQ", "-XMP-dc:Title", "-XMP-dc:Description", "-XMP-dc:Subject"]
            .map(String::from)
            .to_vec();
    args.push(path.to_string_lossy().into_owned());
    let json: serde_json::Value =
        serde_json::from_str(&tools.exiftool(&args)?).map_err(|e| format!("ExifTool: {e}"))?;
    let text = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_string();
    let tags = &json[0];
    let keywords = match &tags["Subject"] {
        serde_json::Value::Array(list) => list.iter().map(text).collect(),
        serde_json::Value::Null => vec![],
        one => vec![text(one)],
    };
    Ok(Metadata { title: text(&tags["Title"]), description: text(&tags["Description"]), keywords })
}

/// Checksum of the picture and sound only, without metadata.
fn image_hash(tools: &Tools, path: &Path) -> Result<String, String> {
    let hash = tools.exiftool(&["-s3".into(), "-ImageDataHash".into(), path.to_string_lossy().into_owned()])?;
    match hash.trim() {
        "" => Err("Could not verify the picture in this file.".into()),
        hash => Ok(hash.to_string()),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn waits_for_a_program_that_reads_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("new.jpg"), dir.path().join("old.jpg"));
        fs::write(&from, b"new").unwrap();
        fs::write(&to, b"old").unwrap();
        let open = |path: &Path| fs::OpenOptions::new().read(true).share_mode(0).open(path).unwrap();
        let readers = [open(&from), open(&to)];
        assert!(busy(&fs::rename(&from, &to).unwrap_err()));
        std::thread::spawn(move || {
            sleep(Duration::from_millis(500));
            drop(readers);
        });
        rename(&from, &to).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"new");
    }
}
