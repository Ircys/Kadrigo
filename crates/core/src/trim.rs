//! Cuts a part out of a clip.
//!
//! A compressed clip can only start at a key frame, and they come every one to three seconds.
//! Between those places the picture stays exactly as the camera saved it. Everywhere else
//! the part is compressed again, with a quality high enough not to see the difference.

use crate::scan::{MediaFile, UNFINISHED, new_name};
use crate::tools::{PROGRESS, Progress, Tools, command, run, run_long};
use crate::write::rename;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

/// Trimmed clips land here, inside the folder with originals.
pub const FOLDER: &str = "Trimmed";

/// Times in a clip, in seconds.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Cuts {
    /// When each frame appears, and at the end of the list when the last one disappears.
    pub frames: Vec<f64>,
    /// Places to cut without compressing again.
    pub starts: Vec<f64>,
    pub ends: Vec<f64>,
}

/// One compressed frame, in the order of the file, which differs from the order on the screen.
#[derive(Clone, Debug, PartialEq)]
struct Packet {
    shown: i64,
    lasts: i64,
    key: bool,
    /// Only helps to decode the next ones. Programs that cut without compressing leave such frames.
    hidden: bool,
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
        frames: packets.frames().into_iter().map(seconds).collect(),
        starts: packets.starts().into_iter().map(|i| seconds(packets.list[i].shown)).collect(),
        ends: packets.ends().into_iter().map(|(_, end)| seconds(end)).collect(),
    })
}

/// Saves the part between two times from `cuts` as a new clip and returns its path relative to `source`.
pub fn cut(tools: &Tools, file: &MediaFile, source: &Path, (start, end): (f64, f64), progress: Progress) -> Result<PathBuf, String> {
    let packets = read(tools, &file.path)?;
    let near = |time: i64, wanted: f64| (time as f64 * packets.unit - wanted).abs() < 0.001;
    let first = packets.starts().into_iter().find(|&i| near(packets.list[i].shown, start));
    let last = packets.ends().into_iter().find(|&(_, time)| near(time, end));
    let same = first.zip(last).and_then(|(first, (count, _))| packets.list.get(first..count));
    let inside = |p: &&Packet| !p.hidden && (start - 0.001..end - 0.001).contains(&(p.shown as f64 * packets.unit));
    let count = same.map_or_else(|| packets.list.iter().filter(inside).count(), <[Packet]>::len);
    if count == 0 {
        return Err("The clip cannot be cut here. Pick another start or end.".into());
    }

    let folder = source.join(FOLDER);
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create the Trimmed folder: {e}"))?;
    let name = new_name(&folder, &file.rel, "cut");
    let partial = folder.join(format!("{UNFINISHED}{name}"));

    let mut ffmpeg = command(&tools.ffmpeg);
    // Just after a key frame, because rounding down would jump to the one before.
    // Just before any other frame, because an earlier time would be dropped with it.
    let from = if same.is_some() { start + 0.000_001 } else { (start - 0.0005).max(0.0) };
    ffmpeg.args(PROGRESS).args(["-v", "error", "-nostdin", "-y", "-ss", &format!("{from:.6}"), "-i"]).arg(&file.path);
    ffmpeg.args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy", "-map_metadata", "0", "-movflags", "+faststart"]);
    if same.is_none() {
        ffmpeg.args(["-copypriorss", "0", "-fps_mode", "passthrough", "-enc_time_base", "demux"]);
        ffmpeg.args(encoder(tools, &file.path)?);
    }
    ffmpeg.args(["-frames:v", &count.to_string(), "-t", &format!("{:.6}", end - start)]).arg(&partial);
    let result = run_long(&mut ffmpeg, count, progress).and_then(|()| {
        let saved = read(tools, &partial)?.list;
        let good = match same {
            Some(part) => saved.iter().map(|p| &p.data).eq(part.iter().map(|p| &p.data)),
            None => saved.len() == count,
        };
        if !good {
            return Err("The check after trimming failed: the picture differs from the original.".into());
        }
        rename(&partial, &folder.join(&name)).map_err(|e| format!("Could not save the trimmed clip: {e}"))
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.map(|()| Path::new(FOLDER).join(name))
}

/// Saves the clip `made` from `file` once more, with every frame shown `times` longer, and returns its path relative
/// to `source`. The picture is not compressed again and the sound is left out.
pub fn slow(tools: &Tools, file: &MediaFile, source: &Path, made: &Path, times: u32) -> Result<PathBuf, String> {
    let folder = source.join(FOLDER);
    let name = new_name(&folder, &file.rel, "slow");
    let partial = folder.join(format!("{UNFINISHED}{name}"));
    let made = source.join(made);
    let longer = format!("setts=pts=PTS*{times}:dts=DTS*{times}:duration=DURATION*{times}");
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-y", "-i"]).arg(&made);
    ffmpeg.args(["-map", "0:v:0", "-c", "copy", "-bsf:v", &longer, "-map_metadata", "0", "-movflags", "+faststart"]).arg(&partial);
    let result = run(&mut ffmpeg, None, "FFmpeg").and_then(|_| {
        let pictures = |path: &Path| Ok::<_, String>(read(tools, path)?.list.into_iter().map(|p| p.data).collect::<Vec<_>>());
        if pictures(&made)? != pictures(&partial)? {
            return Err("The check of the new clip failed: the picture differs from the original.".into());
        }
        rename(&partial, &folder.join(&name)).map_err(|e| format!("Could not save the clip: {e}"))
    });
    if result.is_err() {
        let _ = fs::remove_file(&partial);
    }
    result.map(|()| Path::new(FOLDER).join(name))
}

pub(crate) const H264: &[&str] = &["-c:v", "libx264", "-preset", "fast", "-crf", "13"];

/// The same kind of compression as in the original, so that agencies and editors treat both alike.
pub(crate) fn encoder(tools: &Tools, path: &Path) -> Result<&'static [&'static str], String> {
    let codec = tools.exiftool(&["-s3".into(), "-CompressorID".into(), path.to_string_lossy().into_owned()])?;
    Ok(match codec.trim() {
        "hvc1" | "hev1" | "dvh1" | "dvhe" => {
            &["-c:v", "libx265", "-preset", "veryfast", "-crf", "12", "-tag:v", "hvc1", "-x265-params", "log-level=error"]
        }
        "apco" => &["-c:v", "prores_ks", "-profile:v", "proxy", "-vendor", "apl0"],
        "apcs" => &["-c:v", "prores_ks", "-profile:v", "lt", "-vendor", "apl0"],
        "apcn" => &["-c:v", "prores_ks", "-profile:v", "standard", "-vendor", "apl0"],
        "apch" => &["-c:v", "prores_ks", "-profile:v", "hq", "-vendor", "apl0"],
        "ap4h" | "ap4x" => &["-c:v", "prores_ks", "-profile:v", "4444", "-vendor", "apl0"],
        _ => H264,
    })
}

fn read(tools: &Tools, path: &Path) -> Result<Packets, String> {
    let mut ffmpeg = command(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-nostdin", "-i"]).arg(path);
    ffmpeg.args(["-map", "0:v:0", "-c", "copy", "-f", "framecrc", "-"]);
    let text = run(&mut ffmpeg, None, "FFmpeg")?;
    parse(&text).filter(|p| p.list.iter().any(|packet| !packet.hidden)).ok_or_else(|| "This clip cannot be trimmed.".into())
}

/// Lines such as `0, -2002, 2002, 1001, 95141, 0x8abbabf3, F=0x0`: stream, order, time,
/// duration, size and checksum. Key frames have no flags at the end.
fn parse(text: &str) -> Option<Packets> {
    let (top, bottom) = text.lines().find_map(|l| l.strip_prefix("#tb 0: "))?.trim().split_once('/')?;
    let unit = top.parse::<f64>().ok()? / bottom.parse::<f64>().ok()?;
    let packet = |line: &str| {
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        let flags = cells.iter().find_map(|cell| cell.strip_prefix("F=0x")).map_or(1, |f| u32::from_str_radix(f, 16).unwrap_or(0));
        Some(Packet {
            shown: cells.get(2)?.parse().ok()?,
            lasts: cells.get(3)?.parse().ok()?,
            key: flags & 1 != 0,
            hidden: flags & 4 != 0,
            data: format!("{} {}", cells.get(4)?, cells.get(5)?),
        })
    };
    let list = text.lines().filter(|l| !l.starts_with('#')).map(packet).collect::<Option<_>>()?;
    Some(Packets { list, unit })
}

impl Packets {
    fn frames(&self) -> Vec<i64> {
        let visible = || self.list.iter().filter(|p| !p.hidden);
        let mut times: Vec<i64> = visible().map(|p| p.shown).collect();
        times.extend(visible().map(|p| p.shown + p.lasts).max());
        times.sort_unstable();
        times.dedup();
        times
    }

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
        (0..self.list.len()).filter(|&i| self.list[i].key && !self.list[i].hidden && earliest[i] == self.list[i].shown).collect()
    }

    /// Number of packets to keep and the time when the last frame ends, without gaps between frames.
    fn ends(&self) -> Vec<(usize, i64)> {
        let earliest = self.earliest_after();
        let mut end = i64::MIN;
        let mut ends = Vec::new();
        for (i, packet) in self.list.iter().enumerate() {
            end = end.max(packet.shown + packet.lasts);
            if end <= earliest[i + 1] && !packet.hidden {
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
        assert_eq!(packets.frames(), [0, 1, 2, 3, 4, 5, 6]);
        assert_eq!(packets.starts(), [0, 3]);
        assert_eq!(packets.ends(), [(1, 1), (3, 3), (4, 4), (6, 6)]);

        // Another program cut this clip in front of 0 without compressing it again.
        let hidden = "0, -3, -2, 1, 9, 0x1, F=0x5\n0, -2, -1, 1, 9, 0x2, F=0x4\n0, -1, 0, 1, 9, 0xa\n";
        let packets = parse(&text.replace("0, -1, 0, 1, 9, 0xa\n", hidden)).unwrap();
        assert_eq!((packets.frames(), packets.starts()), (vec![0, 1, 2, 3, 4, 5, 6], vec![2, 5]));
        assert_eq!(packets.ends(), [(3, 1), (5, 3), (6, 4), (8, 6)]);
    }
}
