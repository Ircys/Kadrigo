//! Cuts a part out of a clip without compressing the picture again.
//!
//! A compressed clip can only start at a key frame, so the start moves in steps, usually
//! of one to three seconds. In return, the picture stays exactly as the camera saved it.

use crate::scan::{MediaFile, short_name};
use crate::tools::{Tools, command, run};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Trimmed clips land here, inside the folder with originals.
pub const FOLDER: &str = "Trimmed";

/// Where the clip can be cut, in seconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Cuts {
    pub starts: Vec<f64>,
    pub ends: Vec<f64>,
}

/// One compressed frame, in the order of the file, which differs from the order on the screen.
#[derive(Clone, Debug, PartialEq)]
struct Packet {
    shown: i64,
    lasts: i64,
    key: bool,
    /// Size and checksum.
    data: String,
}

struct Packets {
    list: Vec<Packet>,
    /// Seconds in one unit of time.
    unit: f64,
}

pub fn cuts(tools: &Tools, path: &Path) -> Result<Cuts, String> {
    let packets = read(tools, path)?;
    let seconds = |time: i64| time as f64 * packets.unit;
    Ok(Cuts {
        starts: packets.starts().into_iter().map(|i| seconds(packets.list[i].shown)).collect(),
        ends: packets.ends().into_iter().map(|(_, end)| seconds(end)).collect(),
    })
}

/// Saves the part between two times from `cuts` as a new clip and returns its path relative to `source`.
pub fn cut(tools: &Tools, file: &MediaFile, source: &Path, start: f64, end: f64) -> Result<PathBuf, String> {
    let packets = read(tools, &file.path)?;
    let near = |time: i64, wanted: f64| (time as f64 * packets.unit - wanted).abs() < 0.001;
    let bad = || "The clip cannot be cut here. Pick another start or end.".to_string();
    let first = packets.starts().into_iter().find(|&i| near(packets.list[i].shown, start)).ok_or_else(bad)?;
    let (count, _) = packets.ends().into_iter().find(|&(_, time)| near(time, end)).ok_or_else(bad)?;
    let part = packets.list.get(first..count).filter(|part| !part.is_empty()).ok_or_else(bad)?;

    let folder = source.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create the Trimmed folder: {e}"))?;
    let name = file.rel.file_name().unwrap_or_default().to_string_lossy();
    let name = (1..)
        .map(|number| short_name(&name, &format!("-cut{number}")))
        .find(|name| !folder.join(name).exists())
        .unwrap_or_default();
    let partial = folder.join(format!(".saving-{name}"));

    let mut ffmpeg = command(&tools.ffmpeg);
    // A microsecond more, because rounding down would jump to the key frame before.
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-ss", &format!("{:.6}", start + 0.000_001), "-i"]).arg(&file.path);
    ffmpeg
        .args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy", "-map_metadata", "0", "-movflags", "+faststart"])
        .args(["-frames:v", &part.len().to_string(), "-t", &format!("{:.6}", end - start)])
        .arg(&partial);
    let result = run(&mut ffmpeg, None, "FFmpeg").and_then(|_| {
        let saved = read(tools, &partial)?.list;
        if !saved.iter().map(|p| &p.data).eq(part.iter().map(|p| &p.data)) {
            return Err("The check after trimming failed: the picture differs from the original.".into());
        }
        fs::rename(&partial, folder.join(&name)).map_err(|e| format!("Could not save the trimmed clip: {e}"))
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.map(|()| Path::new(FOLDER).join(name))
}

fn read(tools: &Tools, path: &Path) -> Result<Packets, String> {
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-i"]).arg(path);
    ffmpeg.args(["-map", "0:v:0", "-c", "copy", "-f", "framecrc", "-"]);
    let text = run(&mut ffmpeg, None, "FFmpeg")?;
    parse(&text).filter(|p| !p.list.is_empty()).ok_or_else(|| "This clip cannot be trimmed.".into())
}

/// Lines such as `0, -2002, 2002, 1001, 95141, 0x8abbabf3, F=0x0`: stream, order, time,
/// duration, size and checksum. Key frames have no flags at the end.
fn parse(text: &str) -> Option<Packets> {
    let (top, bottom) = text.lines().find_map(|l| l.strip_prefix("#tb 0: "))?.trim().split_once('/')?;
    let unit = top.parse::<f64>().ok()? / bottom.parse::<f64>().ok()?;
    let packet = |line: &str| {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        Some(Packet {
            shown: cells.get(2)?.parse().ok()?,
            lasts: cells.get(3)?.parse().ok()?,
            key: !cells.iter().any(|cell| cell.starts_with("F=")),
            data: format!("{} {}", cells.get(4)?, cells.get(5)?),
        })
    };
    let list = text.lines().filter(|l| !l.starts_with('#')).map(packet).collect::<Option<_>>()?;
    Some(Packets { list, unit })
}

impl Packets {
    /// The earliest time shown from each packet on.
    fn earliest_after(&self) -> Vec<i64> {
        let mut earliest = vec![i64::MAX; self.list.len() + 1];
        for i in (0..self.list.len()).rev() {
            earliest[i] = earliest[i + 1].min(self.list[i].shown);
        }
        earliest
    }

    /// Key frames that no later frame comes before. Others would leave broken frames at the start.
    fn starts(&self) -> Vec<usize> {
        let earliest = self.earliest_after();
        (0..self.list.len()).filter(|&i| self.list[i].key && earliest[i] == self.list[i].shown).collect()
    }

    /// Number of packets to keep and the time when the last frame ends, without gaps between frames.
    fn ends(&self) -> Vec<(usize, i64)> {
        let earliest = self.earliest_after();
        let mut end = i64::MIN;
        let mut ends = Vec::new();
        for (i, packet) in self.list.iter().enumerate() {
            end = end.max(packet.shown + packet.lasts);
            if end <= earliest[i + 1] {
                ends.push((i + 1, end));
            }
        }
        ends
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_only_where_no_frame_is_missing() {
        // On the screen: 0 1 2 3 | 4 5, but frame 5 (a key frame) is stored before 4.
        let text = "#tb 0: 1/10\n0, -1, 0, 1, 9, 0xa\n0, 0, 2, 1, 5, 0xb, F=0x0\n0, 1, 1, 1, 3, 0xc, F=0x0\n\
                    0, 2, 3, 1, 9, 0xd\n0, 3, 5, 1, 9, 0xe\n0, 4, 4, 1, 3, 0xf, F=0x0\n";
        let packets = parse(text).unwrap();
        assert_eq!(packets.starts(), [0, 3]);
        assert_eq!(packets.ends(), [(1, 1), (3, 3), (4, 4), (6, 6)]);
    }
}
