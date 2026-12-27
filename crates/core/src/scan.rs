//! Finds photos and clips in a folder.

use crate::convert::Fix;
use deunicode::deunicode;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Photo,
    Video,
}

#[derive(Clone, Debug)]
pub struct MediaFile {
    /// Path relative to the source folder.
    pub rel: PathBuf,
    /// Path of the finished copy, relative to the output folder.
    pub copy: PathBuf,
    /// Another name for the copy, only if its own is too long for the CSV of Adobe Stock, has letters that some
    /// agencies drop, or is already taken by a file from another subfolder.
    pub short: Option<PathBuf>,
    /// The copy of a file of another type once it is a JPEG or an MP4.
    pub remade: Option<PathBuf>,
    pub path: PathBuf,
    pub kind: Kind,
    pub size: u64,
    /// The finished copy of a clip goes without its sound.
    pub silent: bool,
    /// What the finished copy is converted to.
    pub fix: Option<Fix>,
}

impl MediaFile {
    /// A single file added to a folder that was scanned before.
    pub fn open(source: &Path, rel: PathBuf) -> Result<Self, String> {
        let path = source.join(&rel);
        let kind = kind_of(&path).ok_or("This type of file is not supported.")?;
        let size = path.metadata().map_err(|e| format!("Could not open the file: {e}"))?.len();
        let remade = remade_as(&rel, kind).map(|extension| rel.with_extension(extension));
        Ok(Self { copy: rel.clone(), rel, short: None, remade, path, kind, size, silent: false, fix: None })
    }

    pub fn with_short_name(mut self, wanted: bool) -> Self {
        if wanted && let Some(short) = self.short.clone() {
            self.copy = short;
        }
        self
    }

    pub fn without_sound(self, wanted: bool) -> Self {
        Self { silent: wanted, ..self }
    }

    /// Comes after `with_short_name`: a converted file has a name of its own.
    pub fn converted(mut self, fix: Option<Fix>) -> Self {
        if fix.is_some() && let Some(remade) = self.remade.clone() {
            self.copy = remade;
        }
        Self { fix, ..self }
    }
}

/// Adobe Stock matches CSV rows by names of up to 30 characters.
const ADOBE_NAME: usize = 30;

pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "tif" | "tiff" | "png" => Some(Kind::Photo),
        "mp4" | "mov" => Some(Kind::Video),
        _ if HEIF.contains(&ext.as_str()) || OTHER_PHOTOS.contains(&ext.as_str()) => Some(Kind::Photo),
        _ if OTHER_CLIPS.contains(&ext.as_str()) => Some(Kind::Video),
        _ => None,
    }
}

/// Photos of iPhones, of some other phones and of newer cameras.
const HEIF: &[&str] = &["heic", "heif", "hif", "avif"];
const OTHER_PHOTOS: &[&str] = &["webp", "bmp"];
const OTHER_CLIPS: &[&str] = &["m4v", "avi", "mkv", "webm", "mts", "m2ts", "mpg", "mpeg", "wmv", "3gp"];

fn is_one_of(path: &Path, extensions: &[&str]) -> bool {
    path.extension().is_some_and(|e| extensions.iter().any(|known| e.eq_ignore_ascii_case(known)))
}

pub fn is_heif(path: &Path) -> bool {
    is_one_of(path, HEIF)
}

pub fn is_png(path: &Path) -> bool {
    is_one_of(path, &["png"])
}

pub fn is_webp(path: &Path) -> bool {
    is_one_of(path, &["webp"])
}

/// Clips in other files than MP4 and MOV. ExifTool cannot write to most of them.
pub fn is_other_clip(path: &Path) -> bool {
    is_one_of(path, OTHER_CLIPS)
}

/// No agency takes this type of file, so the copy is always converted.
pub fn is_refused(path: &Path) -> bool {
    is_heif(path) || is_one_of(path, OTHER_PHOTOS) || is_other_clip(path)
}

/// The extension of a converted copy, when it differs from the original.
fn remade_as(path: &Path, kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::Photo => (!is_one_of(path, &["jpg", "jpeg"])).then_some("jpg"),
        Kind::Video => is_other_clip(path).then_some("mp4"),
    }
}

/// Photos and clips that the app does not open.
const OTHER: &[&str] = &[
    "gif", "jxl", "psd", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2", "mxf", "braw", "r3d", "insv",
];

/// The moving part of a Live Photo from an iPhone: `IMG_1.MOV` next to `IMG_1.HEIC`. It lasts up to 3 seconds and
/// agencies take clips from 5, so a proper clip in 4K is always bigger.
fn is_live(path: &Path, size: u64) -> bool {
    let photo = |extension: &&str| path.with_extension(extension).exists() || path.with_extension(extension.to_uppercase()).exists();
    size < 10_000_000 && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mov")) && ["heic", "jpg", "jpeg"].iter().any(photo)
}

/// Files get their final names once they are complete. Until then the name starts with this.
pub const UNFINISHED: &str = ".saving-";

/// Removes what is left after the app was closed or the power went out in the middle of saving.
pub fn clean(folder: &Path) {
    let walker = WalkDir::new(folder).into_iter().filter_entry(|e| {
        e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.') || is_unfinished(e)
    });
    let left: Vec<DirEntry> = walker.flatten().filter(is_unfinished).collect();
    for entry in left {
        let _ = if entry.file_type().is_dir() { fs::remove_dir_all(entry.path()) } else { fs::remove_file(entry.path()) };
    }
}

fn is_unfinished(entry: &DirEntry) -> bool {
    entry.depth() > 0 && entry.file_name().to_string_lossy().starts_with(UNFINISHED)
}

/// All files sorted by name, without hidden ones. Subfolders without access are skipped
/// instead of stopping the whole scan.
fn walk(source: &Path, skip: Option<&Path>) -> impl Iterator<Item = DirEntry> {
    let walker = WalkDir::new(source).sort_by_file_name().into_iter().filter_entry(move |e| {
        let hidden = e.depth() > 0 && e.file_name().to_string_lossy().starts_with('.');
        !hidden && Some(e.path()) != skip
    });
    walker.flatten().filter(|e| e.file_type().is_file())
}

fn size(entry: &DirEntry) -> u64 {
    entry.metadata().map(|m| m.len()).unwrap_or(0)
}

/// How many photos and clips in the folder are not on the list: `PNG` 3, `Live Photo MOV` 1.
pub fn others(source: &Path, skip: Option<&Path>) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    for entry in walk(source, skip) {
        let extension = entry.path().extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        if OTHER.contains(&extension.as_str()) {
            *found.entry(extension.to_ascii_uppercase()).or_default() += 1;
        } else if is_live(entry.path(), size(&entry)) {
            *found.entry("Live Photo MOV".into()).or_default() += 1;
        }
    }
    found
}

/// Returns files sorted by name. `skip` is the output folder, which may lie
/// inside the source folder.
pub fn scan(source: &Path, skip: Option<&Path>) -> Result<Vec<MediaFile>, String> {
    let mut files = find(source, skip)?;
    name_copies(&mut files);
    Ok(files)
}

/// Files that are not among the `known` ones yet. Copies of the known ones keep their names.
pub fn added(source: &Path, skip: Option<&Path>, known: &HashSet<PathBuf>) -> Result<Vec<MediaFile>, String> {
    let mut files = find(source, skip)?;
    files.sort_by_key(|file| !known.contains(&file.path));
    name_copies(&mut files);
    files.retain(|file| !known.contains(&file.path));
    Ok(files)
}

fn find(source: &Path, skip: Option<&Path>) -> Result<Vec<MediaFile>, String> {
    if !source.is_dir() {
        return Err("This folder does not exist or cannot be opened.".into());
    }
    let mut files = Vec::new();
    for entry in walk(source, skip) {
        let Some(kind) = kind_of(entry.path()) else { continue };
        let Ok(rel) = entry.path().strip_prefix(source) else { continue };
        if is_live(entry.path(), size(&entry)) {
            continue;
        }
        files.push(MediaFile {
            rel: rel.to_path_buf(),
            copy: rel.to_path_buf(),
            short: None,
            remade: None,
            path: entry.path().to_path_buf(),
            kind,
            size: size(&entry),
            silent: false,
            fix: None,
        });
    }
    Ok(files)
}

/// Agencies see only the file name, so other names of copies are unique in the whole batch, not just in a subfolder.
fn name_copies(files: &mut [MediaFile]) {
    let name = |file: &MediaFile| file.rel.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let mut taken = HashSet::new();
    // The first file with a good name keeps it, whatever the others are called.
    let good: Vec<bool> = files
        .iter()
        .map(|file| {
            let name = name(file);
            !is_refused(&file.rel) && name.chars().count() <= ADOBE_NAME && plain_name(&name) == name && taken.insert(name.to_lowercase())
        })
        .collect();
    let mut free = |name: &str| {
        let name = plain_name(name);
        (1..)
            .map(|number| if number == 1 { short_name(&name, "") } else { short_name(&name, &format!("-{number}")) })
            .find(|short| taken.insert(short.to_lowercase()))
    };
    for (file, good) in files.iter_mut().zip(good) {
        let full = name(file);
        if !good && !is_refused(&file.rel) {
            file.short = free(&full).map(|short| file.rel.with_file_name(short));
        }
        if let Some(extension) = remade_as(&file.rel, file.kind) {
            let full = Path::new(&full).with_extension(extension);
            file.remade = free(&full.to_string_lossy()).map(|remade| file.rel.with_file_name(remade));
        }
    }
}

/// The name in letters, digits, spaces and `-_.` only. Some agencies drop everything else, and then the file no longer
/// matches the CSV.
fn plain_name(name: &str) -> String {
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let allowed = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
    let stem: String = deunicode(stem).replace('\'', "").chars().map(|c| if allowed(c) { c } else { ' ' }).collect();
    let stem = stem.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{}.{extension}", if stem.is_empty() { "file" } else { &stem })
}

/// A free name in `folder` for a file made from `from`: `sea-cut1.mp4`, `sea-cut2.mp4` and so on.
pub fn new_name(folder: &Path, from: &Path, tag: &str) -> String {
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    (1..)
        .map(|number| short_name(&name, &format!("-{tag}{number}")))
        .find(|name| !folder.join(name).exists())
        .unwrap_or_default()
}

/// Drops words from the end of the name, or cuts it when that would lose more than half.
/// The number at the end stays, because it is often the only thing that identifies the file.
pub fn short_name(name: &str, suffix: &str) -> String {
    const GAPS: [char; 4] = [' ', '-', '_', '.'];
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    let room = ADOBE_NAME - extension.chars().count() - 1 - suffix.chars().count();
    if stem.chars().count() <= room {
        return format!("{stem}{suffix}.{extension}");
    }
    let number = stem.rfind(GAPS).map_or("", |gap| &stem[gap..]);
    let digits = number.chars().filter(char::is_ascii_digit).count();
    let number = if digits >= 3 && number.chars().count() * 2 <= room { number } else { "" };
    let room = room - number.chars().count();

    let mut head: String = stem.chars().take(room).collect();
    let mid_word = stem.chars().nth(room).is_some_and(|next| !GAPS.contains(&next));
    if mid_word
        && let Some(gap) = head.rfind(GAPS)
        && head[..gap].chars().count() * 2 >= room
    {
        head.truncate(gap);
    }
    format!("{}{number}{suffix}.{extension}", head.trim_end_matches(GAPS))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn only_unfinished_files_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Trimmed/.saving-b.heic.work")).unwrap();
        fs::create_dir_all(root.join(".git")).unwrap();
        for f in ["a.mp4", ".saving-a.mp4", "Trimmed/.saving-b.heic.work/srgb.raw", "Trimmed/saving-c.mp4", ".git/.saving-d", ".hidden"] {
            fs::write(root.join(f), b"x").unwrap();
        }
        clean(root);
        let left: Vec<_> = WalkDir::new(root).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file()).collect();
        let left: Vec<_> = left.iter().map(|e| e.path().strip_prefix(root).unwrap()).collect();
        assert_eq!(left, [".git/.saving-d", ".hidden", "Trimmed/saving-c.mp4", "a.mp4"].map(Path::new));
    }

    #[test]
    fn finds_all_files_in_a_very_big_folder() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..10_000 {
            fs::write(dir.path().join(format!("{i}.jpg")), b"x").unwrap();
        }
        assert_eq!(scan(dir.path(), None).unwrap().len(), 10_000);
    }

    #[test]
    fn finds_media_and_skips_output_and_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Łąka")).unwrap();
        fs::create_dir_all(root.join("done")).unwrap();
        for f in ["a.JPG", "Łąka/b.mov", "done/a.jpg", "._a.jpg", "notes.txt", "c.PSD", "Łąka/d.psd", "Łąka/e.mxf", "done/f.psd", "Łąka/g.AVI", "IMG_1.HEIC", "IMG_1.MOV"] {
            fs::write(root.join(f), b"x").unwrap();
        }
        let found = scan(root, Some(&root.join("done"))).unwrap();
        let rel: Vec<_> = found.iter().map(|f| f.rel.as_path()).collect();
        assert_eq!(rel, [Path::new("IMG_1.HEIC"), Path::new("a.JPG"), Path::new("Łąka/b.mov"), Path::new("Łąka/g.AVI")]);
        assert_eq!(found[2].kind, Kind::Video);
        let others: Vec<_> = others(root, Some(&root.join("done"))).into_iter().collect();
        assert_eq!(others, [("Live Photo MOV".to_string(), 1), ("MXF".to_string(), 1), ("PSD".to_string(), 2)]);
    }

    #[test]
    fn names_of_copies_are_plain() {
        let names = ["IMG_2045.jpg", "Łódź (1).jpg", "farmer's stall, winter.mp4", "sea & sky.MOV", "!!.jpg", "a.b-c_d e.jpg"];
        let expected = ["IMG_2045.jpg", "Lodz 1.jpg", "farmers stall winter.mp4", "sea sky.MOV", "file.jpg", "a.b-c_d e.jpg"];
        assert_eq!(names.map(plain_name), expected);
    }

    #[test]
    fn long_names_get_short_unique_copies() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("b")).unwrap();
        for f in [
            "11694820-uhd_3840_2160_30fps.mp4",
            "b/11694820-UHD_3840_2160_60fps.mp4",
            "exactly-thirty-characters-.jpg",
            "pexels-pexels-user-poliakova-1619458514-35658798.jpg",
            "ŻółtaŁódźNaMorzuBałtyckimWieczorem.jpeg",
        ] {
            fs::write(root.join(f), b"x").unwrap();
        }
        let found = scan(root, None).unwrap();
        let copies: Vec<_> = found.into_iter().map(|f| f.with_short_name(true).copy).collect();
        let expected = [
            "11694820-uhd_3840_2160.mp4",
            "b/11694820-UHD_3840_2160-2.mp4",
            "exactly-thirty-characters-.jpg",
            "pexels-pexels-35658798.jpg",
            "ZoltaLodzNaMorzuBaltyckim.jpeg",
        ];
        assert_eq!(copies, expected.map(PathBuf::from));
    }

    #[test]
    fn the_same_name_in_another_subfolder_gets_a_number() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for f in ["day 1/DJI_0001.MP4", "day 2/DJI_0001.MP4", "day 2/DJI_0001-2.MP4", "day 3/dji_0001.mp4", "day 3/DJI_0001.JPG"] {
            fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            fs::write(root.join(f), b"x").unwrap();
        }
        let found: HashMap<_, _> = scan(root, None).unwrap().into_iter().map(|f| (f.rel, f.short)).collect();
        let short = |rel: &str| found[Path::new(rel)].clone();
        assert_eq!(short("day 1/DJI_0001.MP4"), None);
        assert_eq!(short("day 2/DJI_0001-2.MP4"), None);
        assert_eq!(short("day 2/DJI_0001.MP4"), Some("day 2/DJI_0001-3.MP4".into()));
        assert_eq!(short("day 3/dji_0001.mp4"), Some("day 3/dji_0001-4.mp4".into()));
        assert_eq!(short("day 3/DJI_0001.JPG"), None);
    }

    #[test]
    fn a_file_added_later_does_not_take_the_name_of_a_known_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for f in ["a/1.jpg", "b/1.jpg", "b/done/1.jpg"] {
            fs::create_dir_all(root.join(f).parent().unwrap()).unwrap();
            fs::write(root.join(f), b"x").unwrap();
        }
        let new = |known: &[&str]| -> Vec<_> {
            let known = known.iter().map(|rel| root.join(rel)).collect();
            added(root, Some(&root.join("b/done")), &known).unwrap().into_iter().map(|f| (f.rel, f.short)).collect()
        };
        assert_eq!(new(&["b/1.jpg"]), [("a/1.jpg".into(), Some("a/1-2.jpg".into()))]);
        assert_eq!(new(&["a/1.jpg", "b/1.jpg"]), []);
    }

    #[test]
    fn converted_files_do_not_take_the_name_of_another_one() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for f in ["IMG_1.HEIC", "IMG_1.JPG", "IMG_2.heic", "scan.jpg", "scan.tif", "a TIFF photo with a very long name.tif", "clip.mp4", "clip.mkv", "clip.webm"] {
            fs::write(root.join(f), b"x").unwrap();
        }
        let files: HashMap<_, _> = scan(root, None).unwrap().into_iter().map(|f| (f.rel.clone(), f)).collect();
        let remade = |rel: &str| files[Path::new(rel)].remade.clone();
        assert_eq!(remade("IMG_1.JPG"), None);
        assert_eq!(remade("IMG_1.HEIC"), Some("IMG_1-2.jpg".into()));
        assert_eq!(remade("IMG_2.heic"), Some("IMG_2.jpg".into()));
        assert_eq!(remade("scan.tif"), Some("scan-2.jpg".into()));
        assert_eq!(remade("a TIFF photo with a very long name.tif"), Some("a TIFF photo with a very.jpg".into()));
        assert_eq!(files[Path::new("a TIFF photo with a very long name.tif")].short, Some("a TIFF photo with a very.tif".into()));
        assert_eq!(files[Path::new("scan.tif")].short, None);
        assert_eq!(remade("clip.mp4"), None);
        assert_eq!(remade("clip.mkv"), Some("clip-2.mp4".into()));
        assert_eq!(remade("clip.webm"), Some("clip-3.mp4".into()));
    }
}
