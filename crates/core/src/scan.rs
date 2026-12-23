//! Finds photos and clips in a folder.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Photo,
    Video,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MediaFile {
    /// Path relative to the source folder.
    pub rel: PathBuf,
    pub path: PathBuf,
    pub kind: Kind,
    pub size: u64,
}

pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "jpg" | "jpeg" | "tif" | "tiff" => Some(Kind::Photo),
        "mp4" | "mov" => Some(Kind::Video),
        _ => None,
    }
}

/// Returns files sorted by name. `skip` is the output folder, which may lie
/// inside the source folder.
pub fn scan(source: &Path, skip: Option<&Path>) -> Result<Vec<MediaFile>, String> {
    if !source.is_dir() {
        return Err("This folder does not exist or cannot be opened.".into());
    }
    let mut files = Vec::new();
    let walker = WalkDir::new(source).sort_by_file_name().into_iter().filter_entry(|e| {
        let hidden = e.depth() > 0 && e.file_name().to_string_lossy().starts_with('.');
        !hidden && Some(e.path()) != skip
    });
    // Subfolders without access are skipped instead of stopping the whole scan.
    for entry in walker.flatten().filter(|e| e.file_type().is_file()) {
        let Some(kind) = kind_of(entry.path()) else { continue };
        let Ok(rel) = entry.path().strip_prefix(source) else { continue };
        files.push(MediaFile {
            rel: rel.to_path_buf(),
            path: entry.path().to_path_buf(),
            kind,
            size: entry.metadata().map(|m| m.len()).unwrap_or(0),
        });
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_media_and_skips_output_and_hidden() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Łąka")).unwrap();
        fs::create_dir_all(root.join("done")).unwrap();
        for f in ["a.JPG", "Łąka/b.mov", "done/a.jpg", "._a.jpg", "notes.txt"] {
            fs::write(root.join(f), b"x").unwrap();
        }
        let found = scan(root, Some(&root.join("done"))).unwrap();
        let rel: Vec<_> = found.iter().map(|f| f.rel.as_path()).collect();
        assert_eq!(rel, [Path::new("a.JPG"), Path::new("Łąka/b.mov")]);
        assert_eq!(found[1].kind, Kind::Video);
    }
}
