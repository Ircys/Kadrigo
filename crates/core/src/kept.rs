//! Previews on disk, so that a folder opens at once the next time.
//!
//! One file for each original: a line of JSON, the thumbnail and then the frames. A change of the original makes it
//! useless, and then the preview is simply made again.

use crate::preview::{Frame, Info, Left, Preview};
use crate::scan::MediaFile;
use crate::write::rename;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The version of the app that last changed what is in a preview or how it is made. Older previews are made again.
const FORMAT: &str = "0.23.0";
const DAY: Duration = Duration::from_secs(24 * 3600);

#[derive(Serialize, Deserialize)]
struct Head {
    version: String,
    path: PathBuf,
    size: u64,
    /// When the original was last changed, in milliseconds since 1970.
    changed: u128,
    info: Info,
    /// Sizes in bytes, and seconds of the clip for the frames.
    thumb: usize,
    frames: Vec<(f64, usize)>,
    #[serde(default)]
    left: Option<Left>,
}

pub struct Kept(PathBuf);

pub struct Found {
    pub place: PathBuf,
    pub info: Info,
    pub thumb: Vec<u8>,
    /// Whether all pictures of a clip are there.
    pub whole: bool,
}

impl Kept {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    /// Where the preview of a file is, also when it is not there yet.
    fn place(&self, file: &MediaFile) -> PathBuf {
        let mut hasher = DefaultHasher::new();
        (&file.path, file.size).hash(&mut hasher);
        self.0.join(format!("{:016x}.preview", hasher.finish()))
    }

    pub fn save(&self, file: &MediaFile, preview: &Preview) -> Result<PathBuf, String> {
        let place = self.place(file);
        let head = Head {
            version: FORMAT.into(),
            path: file.path.clone(),
            size: file.size,
            changed: changed(&file.path),
            info: preview.info.clone(),
            thumb: preview.thumb.len(),
            frames: preview.frames.iter().map(|frame| (frame.at, frame.jpeg.len())).collect(),
            left: preview.left.clone(),
        };
        let write = || -> io::Result<()> {
            fs::create_dir_all(&self.0)?;
            let partial = place.with_extension("part");
            let mut out = File::create(&partial)?;
            let mut bytes = serde_json::to_vec(&head)?;
            bytes.push(b'\n');
            bytes.extend_from_slice(&preview.thumb);
            preview.frames.iter().for_each(|frame| bytes.extend_from_slice(&frame.jpeg));
            out.write_all(&bytes)?;
            drop(out);
            rename(&partial, &place)
        };
        write().map_err(|e| format!("Working folder: {e}"))?;
        Ok(place)
    }

    /// The preview of a file that has not changed since. Damaged files get another chance, because a disk or
    /// a program that was still writing could be the reason.
    pub fn find(&self, file: &MediaFile) -> Option<Found> {
        let place = self.place(file);
        let (head, thumb, _) = open(&place).ok()?;
        let same = head.version == FORMAT && head.path == file.path && head.size == file.size && head.changed == changed(&file.path);
        if !same || head.info.damaged {
            return None;
        }
        // `tidy` removes the ones that nobody has used for the longest time.
        if let Ok(out) = OpenOptions::new().write(true).open(&place)
            && out.metadata().and_then(|data| data.modified()).is_ok_and(|time| time.elapsed().is_ok_and(|age| age > DAY))
        {
            let _ = out.set_modified(SystemTime::now());
        }
        Some(Found { place, whole: head.left.is_none(), info: head.info, thumb })
    }

    /// Leaves the most recently used previews that fit in `limit` bytes.
    pub fn tidy(&self, limit: u64) {
        let Ok(list) = fs::read_dir(&self.0) else { return };
        let mut files: Vec<_> = list.flatten().filter_map(|entry| {
            let data = entry.metadata().ok()?;
            Some((data.modified().ok()?, data.len(), entry.path()))
        }).collect();
        files.sort_by_key(|(used, ..)| std::cmp::Reverse(*used));
        let mut sum = 0;
        for (_, size, path) in files {
            sum += size;
            if sum > limit {
                let _ = fs::remove_file(path);
            }
        }
    }
}

/// Reads the whole preview from the place that `save` or `find` gave.
pub fn read(place: &Path) -> Result<Preview, String> {
    let all = || -> io::Result<Preview> {
        let (head, thumb, mut rest) = open(place)?;
        let mut frames = Vec::new();
        for (at, size) in head.frames {
            frames.push(Frame { at, jpeg: take(&mut rest, size)? });
        }
        Ok(Preview { info: head.info, frames, thumb, left: head.left })
    };
    all().map_err(|e| format!("The preview is missing from disk: {e}"))
}

pub fn thumb(place: &Path) -> Option<Vec<u8>> {
    open(place).ok().map(|(_, thumb, _)| thumb)
}

fn open(place: &Path) -> io::Result<(Head, Vec<u8>, impl Read)> {
    let mut file = BufReader::new(File::open(place)?);
    let mut line = Vec::new();
    file.read_until(b'\n', &mut line)?;
    let head: Head = serde_json::from_slice(&line)?;
    let thumb = take(&mut file, head.thumb)?;
    Ok((head, thumb, file))
}

fn take(from: &mut impl Read, size: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    from.take(size as u64).read_to_end(&mut bytes)?;
    if bytes.len() == size { Ok(bytes) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
}

fn changed(path: &Path) -> u128 {
    let time = path.metadata().and_then(|data| data.modified()).ok();
    time.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |time| time.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn preview(damaged: bool) -> Preview {
        let info = Info { width: 3840, fps: 29.97, damaged, ..Info::default() };
        let frame = |at, byte| Frame { at, jpeg: vec![byte; 5] };
        Preview { info, frames: vec![frame(0.5, b'\n'), frame(1.5, 7)], thumb: b"th\numb".to_vec(), left: None }
    }

    fn original(folder: &Path, name: &str) -> MediaFile {
        fs::write(folder.join(name), "abc").unwrap();
        MediaFile::open(folder, name.into()).unwrap()
    }

    #[test]
    fn a_preview_comes_back_until_the_file_changes() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().join("kept"));
        let file = original(dir.path(), "Żuk.jpg");
        assert!(kept.find(&file).is_none());
        kept.save(&file, &preview(false)).unwrap();
        let Found { place, info, thumb: small, .. } = kept.find(&file).unwrap();
        assert_eq!((info.width, info.fps, small.as_slice()), (3840, 29.97, b"th\numb".as_slice()));
        assert_eq!(thumb(&place).unwrap(), small);
        let whole = read(&place).unwrap();
        assert_eq!((whole.frames.len(), whole.frames[0].jpeg.as_slice(), whole.frames[1].at), (2, b"\n\n\n\n\n".as_slice(), 1.5));

        // The same size, but written again later.
        File::options().write(true).open(&file.path).unwrap().set_modified(SystemTime::now() + DAY).unwrap();
        assert!(kept.find(&file).is_none());
        fs::write(&place, "cut").unwrap();
        assert!(kept.find(&file).is_none() && read(&place).is_err());
    }

    #[test]
    fn damaged_files_are_looked_at_again() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().join("kept"));
        let file = original(dir.path(), "a.jpg");
        let place = kept.save(&file, &preview(true)).unwrap();
        assert!(kept.find(&file).is_none() && read(&place).is_ok());
    }

    #[test]
    fn the_oldest_previews_make_room() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().join("kept"));
        let (old, new) = (original(dir.path(), "old.jpg"), original(dir.path(), "new.jpg"));
        let place = kept.save(&old, &preview(false)).unwrap();
        File::options().write(true).open(&place).unwrap().set_modified(SystemTime::now() - DAY).unwrap();
        let size = kept.save(&new, &preview(false)).unwrap().metadata().unwrap().len();
        kept.tidy(size + 1);
        assert!(kept.find(&old).is_none() && kept.find(&new).is_some());
    }
}
