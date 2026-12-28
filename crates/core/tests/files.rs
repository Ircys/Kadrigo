//! Writes to real files. Needs ffmpeg and exiftool in the system. The texts and names
//! use Polish letters on purpose: they are what usually breaks.
#![cfg(not(windows))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use kadrigo_core::check::{self, Fault};
use kadrigo_core::adjust::{self, Adjust};
use kadrigo_core::dust::Spot;
use kadrigo_core::fill::Rect;
use kadrigo_core::retouch::{Area, Effect, Session, Shown};
use kadrigo_core::kept::{self, Kept};
use kadrigo_core::meta::Metadata;
use kadrigo_core::moving::Clip;
use kadrigo_core::scan::{self, MediaFile};
use kadrigo_core::tools::{Progress, Tools};
use kadrigo_core::{convert, preview, still, trim, write};

const GO_ON: Progress = &|_| true;

fn sh(program: &str, args: &[&str], path: &Path) {
    let done = Command::new(program).args(args).arg(path).status().unwrap();
    assert!(done.success(), "{program} {args:?}");
}

fn tools() -> Tools {
    Tools::locate(Path::new("."))
}

fn meta() -> Metadata {
    Metadata {
        title: "Nowy tytuł".into(),
        description: "Nowy opis, z „cudzysłowem” i znakiem = w środku".into(),
        keywords: ["morze", "2026", "1.50", "True", "żółty liść"].map(String::from).to_vec(),
    }
}

struct Setup {
    dir: tempfile::TempDir,
    file: MediaFile,
}

impl Setup {
    /// A test file with someone else's texts in every field that agencies read.
    fn new(name: &str, lavfi: &[&str], foreign: &[&str]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Źródło");
        fs::create_dir(&source).unwrap();
        let path = source.join(name);
        let input = ["-v", "error", "-f", "lavfi", "-i"];
        sh("ffmpeg", &[&input[..], lavfi].concat(), &path);
        if !foreign.is_empty() {
            sh("exiftool", &[&["-q", "-overwrite_original"][..], foreign].concat(), &path);
        }
        let file = scan::scan(&source, None).unwrap().remove(0);
        Self { dir, file }
    }

    fn output(&self) -> PathBuf {
        self.dir.path().join("done")
    }
}

fn no_foreign_text(path: &Path) {
    let out = Command::new("exiftool").args(["-a", "-G1", "-s"]).arg(path).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(!text.contains("FOREIGN"), "foreign text is still there:\n{text}");
}

#[test]
fn photo_with_foreign_metadata() {
    let s = Setup::new(
        "zdjęcie 50%d.jpg",
        &["testsrc2=s=640x480", "-frames:v", "1", "-update", "1"],
        &[
            "-XMP-dc:Title=FOREIGN", "-XMP-dc:Title-de=FOREIGN", "-XMP-dc:Description-de=FOREIGN", "-XMP-dc:Subject=FOREIGN",
            "-IPTC:Keywords=FOREIGN", "-IPTC:ObjectName=FOREIGN", "-IPTC:Caption-Abstract=FOREIGN", "-XPTitle=FOREIGN",
            "-XPKeywords=FOREIGN", "-XPComment=FOREIGN", "-ImageDescription=FOREIGN", "-Artist=Autor", "-Make=Aparat",
        ],
    );
    let before = fs::read(&s.file.path).unwrap();
    let saved = write::write(&tools(), &s.file, &s.output(), &meta()).unwrap();
    assert_eq!(write::read(&tools(), &saved).unwrap(), meta());
    no_foreign_text(&saved);
    assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");
    assert_eq!(fs::read_dir(s.output()).unwrap().count(), 1, "a temporary file is left");
}

#[test]
fn video_with_foreign_metadata() {
    let s = Setup::new(
        "klip.mp4",
        &["testsrc2=s=640x480:d=2", "-pix_fmt", "yuv420p"],
        &[
            "-XMP-dc:Title=FOREIGN", "-XMP-dc:Subject=FOREIGN", "-ItemList:Title=FOREIGN", "-ItemList:Description=FOREIGN",
            "-ItemList:Comment=FOREIGN", "-Keys:Title=FOREIGN", "-Keys:Keywords=FOREIGN", "-UserData:Title=FOREIGN",
        ],
    );
    let before = fs::read(&s.file.path).unwrap();
    let saved = write::write(&tools(), &s.file, &s.output(), &meta()).unwrap();
    assert_eq!(write::read(&tools(), &saved).unwrap(), meta());
    no_foreign_text(&saved);
    assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");

    // Tagging a finished file again replaces the keywords instead of adding to them.
    let source = s.output();
    let again = scan::scan(&source, None).unwrap().remove(0);
    let saved = write::write(&tools(), &again, &s.dir.path().join("drugie"), &meta()).unwrap();
    let out = Command::new("exiftool").args(["-s3", "-Microsoft:Category", "-Keys:all"]).arg(&saved).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), meta().keywords.join(", "));
}

#[test]
fn copies_without_sound_keep_the_picture_and_its_times() {
    let sound = ["-f", "lavfi", "-i", "sine=d=2", "-pix_fmt", "yuv420p", "-metadata", "creation_time=2026-05-04T10:00:00Z", "-shortest"];
    for (name, codec) in [("dźwięk.mp4", ["-c:v", "libx264"]), ("dźwięk.mov", ["-c:v", "libx265"])] {
        let s = Setup::new(name, &[&["testsrc2=s=640x480:r=30000/1001:d=2"][..], &sound, &codec].concat(), &["-n", "-Rotation=90"]);
        let before = fs::read(&s.file.path).unwrap();
        let info = |file: &MediaFile| preview::make(&tools(), file, &s.dir.path().join("work")).unwrap().info;
        assert!(info(&s.file).sound);
        assert_eq!((info(&s.file).width, info(&s.file).height), (480, 640), "an upright clip");
        let saved = write::write(&tools(), &s.file.clone().without_sound(true), &s.output(), &meta()).unwrap();
        assert_eq!(write::read(&tools(), &saved).unwrap(), meta());
        let copy = scan::scan(&s.output(), None).unwrap().remove(0);
        let (old, new) = (info(&s.file), info(&copy));
        assert!(!new.sound, "{name}");
        assert_eq!((new.width, new.height, new.fps, &new.date, &new.codec), (old.width, old.height, old.fps, &old.date, &old.codec));
        assert_eq!(trim::cuts(&tools(), &saved).unwrap(), trim::cuts(&tools(), &s.file.path).unwrap());
        let rotation = |path: &Path| Command::new("exiftool").args(["-s3", "-n", "-Rotation"]).arg(path).output().unwrap().stdout;
        assert_eq!(rotation(&saved), b"90\n");
        // Nothing to take away: an ordinary copy.
        write::write(&tools(), &copy.without_sound(true), &s.dir.path().join("again"), &meta()).unwrap();
        assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");
    }
}

/// ExifTool shows such a file as "0 s" and refuses to write to it.
#[test]
fn fragmented_video() {
    let s = Setup::new(
        "kawałki.mp4",
        &[
            "testsrc2=s=640x480:r=30:d=4", "-f", "lavfi", "-i", "sine=d=4", "-pix_fmt", "yuv420p", "-g", "30",
            "-metadata", "title=FOREIGN", "-metadata", "comment=FOREIGN",
            "-movflags", "+frag_keyframe+empty_moov+default_base_moof",
        ],
        &[],
    );
    let before = fs::read(&s.file.path).unwrap();
    let made = preview::make(&tools(), &s.file, &s.dir.path().join("work")).unwrap();
    assert!((made.info.duration - 4.0).abs() < 0.1, "{:?}", made.info);
    assert_eq!((made.info.fps, made.frames.len()), (30.0, 6));
    let saved = write::write(&tools(), &s.file, &s.output(), &meta()).unwrap();
    assert_eq!(write::read(&tools(), &saved).unwrap(), meta());
    no_foreign_text(&saved);
    assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");
}

/// Someone may have described the files in another program already.
#[test]
fn texts_already_in_the_file_are_found() {
    let photo = ["testsrc2=s=640x480", "-frames:v", "1", "-update", "1"];
    let clip = ["testsrc2=s=640x480:d=1", "-pix_fmt", "yuv420p"];
    let found = |name: &str, lavfi: &[&str], tags: &[&str]| {
        let s = Setup::new(name, lavfi, tags);
        preview::make(&tools(), &s.file, &s.dir.path().join("work")).unwrap().info.texts
    };
    let texts = |title: &str, description: &str, keywords: &[&str]| {
        Some(Metadata { title: title.into(), description: description.into(), keywords: keywords.iter().map(|k| k.to_string()).collect() })
    };
    let xmp = ["-XMP-dc:Title=Żuraw", "-XMP-dc:Description=Nad  morzem", "-XMP-dc:Subject=2026", "-XMP-dc:Subject=żuraw", "-IPTC:Keywords=old"];
    assert_eq!(found("xmp.jpg", &photo, &xmp), texts("Żuraw", "Nad morzem", &["2026", "żuraw"]));
    let iptc = ["-IPTC:ObjectName=Crane", "-IPTC:Caption-Abstract=By the sea", "-IPTC:Keywords=crane"];
    assert_eq!(found("iptc.jpg", &photo, &iptc), texts("Crane", "By the sea", &["crane"]));
    assert_eq!(found("clip.mp4", &clip, &["-Keys:Title=Sea", "-Keys:Keywords=sea, wave"]), texts("Sea", "", &["sea", "wave"]));
    assert_eq!(found("drone.jpg", &photo, &["-ImageDescription=default", "-XMP-dc:Title=DJI_0012"]), None);
    let s = Setup::new("saved.mp4", &clip, &[]);
    write::write(&tools(), &s.file, &s.output(), &meta()).unwrap();
    let saved = scan::scan(&s.output(), None).unwrap().remove(0);
    assert_eq!(preview::make(&tools(), &saved, &s.dir.path().join("work")).unwrap().info.texts, Some(meta()));
}

#[test]
fn previews_are_small_rotated_and_private() {
    let s = Setup::new(
        "pion.jpg",
        &["testsrc2=s=3840x2160", "-frames:v", "1", "-update", "1"],
        &["-n", "-Orientation=6", "-GPSLatitude=52", "-GPSLatitudeRef=N"],
    );
    let made = preview::make(&tools(), &s.file, &s.dir.path().join("work")).unwrap();
    assert_eq!((made.info.width, made.info.height), (2160, 3840));
    let out = s.dir.path().join("p.jpg");
    fs::write(&out, &made.frames[0].jpeg).unwrap();
    let text = Command::new("exiftool").args(["-s", "-G1"]).arg(&out).output().unwrap();
    let text = String::from_utf8_lossy(&text.stdout).into_owned();
    assert!(text.contains("576x1024"), "{text}");
    assert!(!text.contains("GPS"), "{text}");
}

/// Converting takes a working folder, which used to be named only after the file, without its type.
#[test]
fn photo_and_clip_with_one_name_are_converted_at_once() {
    let pair = Setup::new(
        "IMG_1.MP4",
        &["testsrc2=s=640x480:r=30:d=1,format=yuv420p10le", "-c:v", "libx265", "-tag:v", "hvc1", "-x265-params",
          "log-level=error:colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc"],
        &[],
    );
    let source = pair.file.path.parent().unwrap();
    fs::copy("tests/data/phone.heic", source.join("IMG_1.HEIC")).unwrap();
    let files: Vec<_> = scan::scan(source, None).unwrap().into_iter().map(|file| {
        let fix = preview::make(&tools(), &file, &pair.dir.path().join("work")).unwrap().info.fix;
        file.converted(fix)
    }).collect();
    std::thread::scope(|threads| {
        let saves: Vec<_> = files.iter().map(|file| threads.spawn(|| write::write(&tools(), file, &pair.output(), &meta()))).collect();
        for save in saves {
            save.join().unwrap().unwrap();
        }
    });
    let mut names: Vec<_> = fs::read_dir(pair.output()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    names.sort();
    assert_eq!(names, ["IMG_1.MP4", "IMG_1.jpg"]);
}

#[test]
fn files_out_of_focus_are_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let blurred = |name: &str, filter: &str| {
        let input = format!("testsrc2=s=1280x720:r=25:d=2,{filter}");
        let quality: &[&str] = if name.ends_with(".mp4") { &["-c:v", "libx264", "-pix_fmt", "yuv420p"] } else { &["-frames:v", "1"] };
        sh("ffmpeg", &[&["-v", "error", "-y", "-f", "lavfi", "-i", &input], quality].concat(), &dir.path().join(name));
        let file = MediaFile::open(dir.path(), name.into()).unwrap();
        preview::make(&tools(), &file, &dir.path().join("work")).unwrap().info.blurred
    };
    assert!(!blurred("sharp.jpg", "null"));
    assert!(blurred("soft.jpg", "gblur=4"));
    assert!(blurred("soft.mp4", "gblur=4"));
    // The focus is found in the second half of the clip.
    assert!(!blurred("found.mp4", "gblur=4:enable='lt(t,1)'"));
}

#[test]
fn damaged_files_are_noticed() {
    let dir = tempfile::tempdir().unwrap();
    let damaged = |name: &str, extra: &[&str], kept: usize| {
        let path = dir.path().join(name);
        sh("ffmpeg", &[&["-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=1280x720:r=25:d=4"], extra].concat(), &path);
        let whole = std::fs::read(&path).unwrap();
        std::fs::write(&path, &whole[..whole.len() * kept / 100]).unwrap();
        let file = MediaFile::open(dir.path(), name.into()).unwrap();
        preview::make(&tools(), &file, &dir.path().join("work")).map(|made| made.info.damaged)
    };
    let clip = ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-movflags", "+faststart"];
    assert_eq!(damaged("whole.jpg", &["-frames:v", "1"], 100), Ok(false));
    assert_eq!(damaged("cut.jpg", &["-frames:v", "1"], 80), Ok(true));
    assert_eq!(damaged("whole.mp4", &clip, 100), Ok(false));
    assert_eq!(damaged("cut.mp4", &clip, 70), Ok(true));
}

#[test]
fn never_writes_over_the_original() {
    let s = Setup::new("a.jpg", &["testsrc2=s=320x240", "-frames:v", "1", "-update", "1"], &["-Artist=x"]);
    let source = s.file.path.parent().unwrap();
    assert!(write::check_output(source, source, 1).is_err());
    assert!(write::write(&tools(), &s.file, source, &meta()).is_err());
}

#[test]
fn copy_gets_the_short_name() {
    let name = "żółta łódź na morzu przy zachodzie słońca.jpg";
    let s = Setup::new(name, &["testsrc2=s=320x240", "-frames:v", "1", "-update", "1"], &[]);
    let saved = write::write(&tools(), &s.file.clone().with_short_name(true), &s.output(), &meta()).unwrap();
    assert_eq!(saved, s.output().join("zolta lodz na morzu przy.jpg"));
    assert_eq!(write::read(&tools(), &saved).unwrap(), meta());
    assert!(s.file.path.ends_with(name) && s.file.path.exists());
}

#[test]
fn trimmed_clip_keeps_the_same_picture() {
    let s = Setup::new(
        "długi klip z wakacji nad morzem.mp4",
        &[
            "testsrc2=s=640x480:r=30:d=8", "-f", "lavfi", "-i", "sine=d=8", "-pix_fmt", "yuv420p", "-g", "30", "-bf", "3",
            "-metadata", "creation_time=2026-05-04T10:00:00Z",
        ],
        &[],
    );
    let source = s.file.path.parent().unwrap();
    let before = fs::read(&s.file.path).unwrap();
    let cuts = trim::cuts(&tools(), &s.file.path).unwrap();
    assert_eq!(cuts.starts.len(), 8, "{cuts:?}");
    assert!((cuts.ends.last().unwrap() - 8.0).abs() < 0.01);

    let end = *cuts.ends.iter().rfind(|end| **end <= 6.4).unwrap();
    let rel = trim::cut(&tools(), &s.file, source, (cuts.starts[2], end), GO_ON).unwrap();
    assert_eq!(rel, Path::new("Trimmed/długi klip z wakacji-cut1.mp4"));
    let made = preview::make(&tools(), &MediaFile::open(source, rel).unwrap(), &s.dir.path().join("work")).unwrap();
    assert!((made.info.duration - (end - cuts.starts[2])).abs() < 0.1, "{:?}", made.info);
    assert_eq!(made.info.date.as_deref(), Some("2026-05-04"));

    let second = trim::cut(&tools(), &s.file, source, (cuts.starts[0], end), GO_ON).unwrap();
    assert!(second.ends_with("długi klip z wakacji-cut2.mp4"));
    assert!(trim::cut(&tools(), &s.file, source, (9.0, 9.5), GO_ON).is_err(), "after the end");
    assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");
    assert_eq!(fs::read_dir(source.join("Trimmed")).unwrap().count(), 2, "a temporary file is left");
}

#[test]
fn saved_frame_is_the_chosen_one() {
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("clip.mp4");
    // Red turns into green at the frame number 30. The clip says how its colors are stored, like the ones from cameras.
    let input = "color=0xC03020:s=1280x720:r=25:d=2,drawbox=c=0x20A040:t=fill:enable='gte(n,30)',format=rgb24,\
                 scale=out_color_matrix=bt709:out_range=limited,format=yuv420p,setparams=colorspace=bt709";
    let date = ["-metadata", "creation_time=2026-12-23T18:24:32Z"];
    sh("ffmpeg", &[&["-v", "error", "-f", "lavfi", "-i", input, "-bf", "2"][..], &date].concat(), &clip);
    let file = MediaFile::open(dir.path(), "clip.mp4".into()).unwrap();
    let times = trim::cuts(&tools(), &clip).unwrap().frames;
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let save = |frame: usize| still::save(&tools(), &file, dir.path(), times[frame], 0.0, &work).unwrap();
    let (before, after) = (save(29), save(30));
    assert_eq!((before.to_str(), after.to_str()), (Some("Frames/clip-frame1.jpg"), Some("Frames/clip-frame2.jpg")));
    close(color(&dir.path().join(&before), 640, 360), [0xC0, 0x30, 0x20], 4);
    close(color(&dir.path().join(&after), 640, 360), [0x20, 0xA0, 0x40], 4);
    let photo = MediaFile::open(dir.path(), after).unwrap();
    let info = preview::make(&tools(), &photo, &work).unwrap().info;
    assert_eq!((info.width, info.height, info.date.as_deref(), info.fix), (1280, 720, Some("2026-12-23"), None));
}

#[test]
fn slowed_clip_has_the_same_frames() {
    let codecs: [&[&str]; 2] = [&["-pix_fmt", "yuv420p", "-bf", "3", "-g", "30"], &["-c:v", "prores_ks", "-profile:v", "standard"]];
    for codec in codecs {
        let sound = ["testsrc2=s=640x480:r=60000/1001:d=2", "-f", "lavfi", "-i", "sine=d=2", "-metadata", "creation_time=2026-12-23T18:24:32Z"];
        let s = Setup::new("bieg.mov", &[&sound[..], codec].concat(), &[]);
        let source = s.file.path.parent().unwrap();
        let frames = trim::cuts(&tools(), &s.file.path).unwrap().frames;
        let made = trim::cut(&tools(), &s.file, source, (frames[0], frames[frames.len() - 1]), GO_ON).unwrap();
        let slowed = trim::slow(&tools(), &s.file, source, &made, 2).unwrap();
        assert_eq!(slowed, Path::new("Trimmed/bieg-slow1.mov"));
        let after = trim::cuts(&tools(), &source.join(&slowed)).unwrap().frames;
        assert_eq!(after.len(), frames.len());
        assert!((after[after.len() - 1] - 2.0 * frames[frames.len() - 1]).abs() < 0.001, "{after:?}");
        let info = preview::make(&tools(), &MediaFile::open(source, slowed).unwrap(), &s.dir.path().join("work")).unwrap().info;
        assert!((info.fps - 29.97).abs() < 0.005 && !info.sound && info.fix.is_none(), "{info:?}");
        assert_eq!(info.date.as_deref(), Some("2026-12-23"));
    }
}

#[test]
fn shaky_clip_is_steadied() {
    let dir = tempfile::tempdir().unwrap();
    // A still picture seen by a trembling hand. The sound and the date have to survive.
    let input = "color=gray:s=1400x800:r=30,noise=alls=100,gblur=4,eq=contrast=6,trim=end_frame=1,loop=74:1,setpts=N/30/TB,crop=1280:720:60+9*sin(n*0.9)+14*sin(n*0.31):40+8*sin(n*1.1+2)+10*sin(n*0.27)";
    let sound = ["-f", "lavfi", "-i", "sine=d=2.5", "-metadata", "creation_time=2026-12-23T18:24:32Z"];
    let codecs: [&[&str]; 3] = [
        &["-pix_fmt", "yuv420p"],
        &["-pix_fmt", "yuv420p10le", "-c:v", "libx265", "-tag:v", "hvc1", "-x265-params", "log-level=error:colorprim=bt2020:transfer=arib-std-b67:colormatrix=bt2020nc"],
        &["-c:v", "prores_ks", "-profile:v", "standard"],
    ];
    let steady = &Adjust { steady: true, ..Default::default() };
    for (i, codec) in codecs.into_iter().enumerate() {
        let name = format!("ręka {i}.mov");
        sh("ffmpeg", &[&["-v", "error", "-f", "lavfi", "-i", input], &sound[..], codec].concat(), &dir.path().join(&name));
        let file = MediaFile::open(dir.path(), name.into()).unwrap();
        let work = dir.path().join(format!("work{i}"));
        fs::create_dir(&work).unwrap();
        let times = trim::cuts(&tools(), &file.path).unwrap().frames;
        let made = adjust::save(&tools(), &file, dir.path(), (times[5], times[65]), steady, &work, GO_ON).unwrap();
        assert_eq!(made, Path::new(&format!("Trimmed/ręka {i}-steady1.mov")));
        let (before, after) = (shake(&file.path), shake(&dir.path().join(&made)));
        assert!(after < before / 4.0, "{i}: {before} {after}");
        let info = preview::make(&tools(), &MediaFile::open(dir.path(), made).unwrap(), &work).unwrap().info;
        assert_eq!((info.width, info.height, info.sound, info.date.as_deref()), (1280, 720, true, Some("2026-12-23")));
        assert!((info.duration - 2.0).abs() < 0.1, "{info:?}");
        assert_eq!(info.codec, ["avc1", "avc1", "apcn"][i]);

        fs::create_dir_all(&work).unwrap();
        let stopped = adjust::save(&tools(), &file, dir.path(), (times[5], times[65]), steady, &work, &|part| part < 0.5);
        assert_eq!(stopped, Err("Stopped.".into()));
        assert_eq!(fs::read_dir(dir.path().join("Trimmed")).unwrap().count(), i + 1, "a temporary file is left");
    }
}

#[test]
fn crooked_clip_is_straightened() {
    let codecs: [&[&str]; 2] = [&["-pix_fmt", "yuv420p"], &["-c:v", "prores_ks", "-profile:v", "standard"]];
    for (i, codec) in codecs.into_iter().enumerate() {
        // A bright line, 4 degrees off level.
        let line = "color=gray:s=640x360:r=25,geq=lum='20+200*exp(-pow((Y-H/2-(X-W/2)*tan(4*PI/180))/5,2))':cb=128:cr=128";
        let s = Setup::new("morze.mov", &[&[line, "-f", "lavfi", "-i", "sine", "-t", "1"], codec].concat(), &[]);
        let (source, work) = (s.file.path.parent().unwrap(), s.dir.path().join("work"));
        fs::create_dir_all(&work).unwrap();
        let times = trim::cuts(&tools(), &s.file.path).unwrap().frames;
        let adjust = &Adjust { degrees: -4.0, ..Default::default() };
        let made = adjust::save(&tools(), &s.file, source, (times[3], times[23]), adjust, &work, GO_ON).unwrap();
        assert_eq!(made, Path::new("Trimmed/morze-straight1.mov"));
        let made = MediaFile::open(source, made).unwrap();
        let info = preview::make(&tools(), &made, &work).unwrap().info;
        assert_eq!((info.width, info.height, info.sound, info.codec.as_str()), (640, 360, true, ["avc1", "apcn"][i]));

        fs::create_dir_all(&work).unwrap();
        let photo = source.join(still::save(&tools(), &s.file, source, times[3], -4.0, &work).unwrap());
        for (path, width, height, count) in [(made.path, 640, 360, 20), (photo, 570, 320, 1)] {
            let out = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(path).args(["-pix_fmt", "gray", "-f", "rawvideo", "-"]).output().unwrap();
            let frames: Vec<&[u8]> = out.stdout.chunks(width * height).collect();
            assert_eq!((frames.len(), out.stdout.len()), (count, width * height * count));
            for frame in frames {
                let brightest = |x: usize| (0..height).max_by_key(|y| frame[y * width + x]).unwrap();
                assert!(brightest(3).abs_diff(height / 2) <= 1 && brightest(width - 4).abs_diff(height / 2) <= 1);
            }
        }
    }
}

/// How much one frame differs from the next on average.
fn shake(clip: &Path) -> f64 {
    let (width, height) = (320, 180);
    let size = format!("scale={width}:{height},format=gray");
    let out = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(clip).args(["-vf", &size, "-f", "rawvideo", "-"]).output().unwrap();
    let frames: Vec<&[u8]> = out.stdout.chunks(width * height).collect();
    let apart = |pair: &[&[u8]]| pair[0].iter().zip(pair[1]).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>();
    frames.windows(2).map(apart).sum::<f64>() / out.stdout.len() as f64
}

#[test]
fn exact_cut_starts_at_any_frame() {
    for codec in ["libx264", "libx265"] {
        let s = Setup::new(
            "a.mp4",
            &[
                "testsrc2=s=640x480:r=25:d=4", "-f", "lavfi", "-i", "sine=d=4", "-pix_fmt", "yuv420p10le", "-c:v", codec, "-g",
                "50", "-colorspace", "bt709", "-color_trc", "bt709", "-color_primaries", "bt709",
            ],
            &[],
        );
        let source = s.file.path.parent().unwrap();
        let frames = trim::cuts(&tools(), &s.file.path).unwrap().frames;
        assert_eq!((frames.len(), frames[33]), (101, 1.32));
        let made = source.join(trim::cut(&tools(), &s.file, source, (frames[33], frames[83]), GO_ON).unwrap());
        let again = trim::cuts(&tools(), &made).unwrap().frames;
        assert!(again.len() == 51 && again[0].abs() < 0.002 && (again[50] - 2.0).abs() < 0.002, "{again:?}");

        // The new clip holds exactly frames 33 to 82, with the same colors.
        let (least, text) = likeness(&s.file.path, &made, "select='between(n,33,82)',setpts=N", "setpts=N");
        assert!(least > 40.0, "{codec} {least}");
        assert_eq!(text.matches("yuv420p10le(tv, bt709").count(), 3, "{text}");
        assert_eq!(text.matches("Audio: aac").count(), 2);
    }
}

/// How alike two clips are after some filters: 30 is a clear difference, 40 hardly any. Also what FFmpeg says about both.
fn likeness(one: &Path, other: &Path, first: &str, second: &str) -> (f64, String) {
    let compare = format!("[0:v]{first}[a];[1:v]{second}[b];[a][b]psnr");
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.arg("-i").arg(one).arg("-i").arg(other).args(["-lavfi", &compare, "-f", "null", "-"]);
    let text = String::from_utf8_lossy(&ffmpeg.output().unwrap().stderr).into_owned();
    (text.split("min:").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap(), text)
}

#[test]
fn prores_stays_prores() {
    let s = Setup::new("a.mov", &["testsrc2=s=640x480:r=25:d=1", "-c:v", "prores_ks", "-profile:v", "standard", "-pix_fmt", "yuv422p10le"], &[]);
    let source = s.file.path.parent().unwrap();
    let cut = trim::cut(&tools(), &s.file, source, (0.2, 0.8), GO_ON).unwrap();
    let part = MediaFile::open(source, cut).unwrap();
    let clip = Clip::open(&tools(), &part.path).unwrap();
    let mark = clip.mark(&tools(), Effect::Blur, 3, Rect { x: 200, y: 100, width: 100, height: 60 }, &|_| true).unwrap();
    let retouched = source.join(clip.save(&tools(), &part, source, &[mark], GO_ON).unwrap());
    for path in [&s.file.path, &part.path, &retouched] {
        let out = Command::new("ffmpeg").arg("-i").arg(path).output().unwrap();
        let text = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(text.contains("prores (Standard) (apcn") && text.contains("yuv422p10le"), "{text}");
    }
}

#[test]
fn covering_a_place_does_not_change_other_colors() {
    // The first clip says how it stores colors only in the picture itself, as some cameras do. The second has more colors.
    for (format, saved) in [("yuv420p", "yuv420p(tv, bt709/unknown/unknown"), ("yuv422p10le", "yuv422p10le(tv, bt709/unknown/unknown")] {
        let colors = "setparams=range=tv:colorspace=bt709:color_primaries=unknown:color_trc=unknown";
        let picture = format!("testsrc2=s=640x360:r=25:d=0.4,format={format},{colors}");
        let s = Setup::new("a.mp4", &[&picture, "-c:v", "libx264", "-crf", "4"], &[]);
        let source = s.file.path.parent().unwrap();
        let clip = Clip::open(&tools(), &s.file.path).unwrap();
        let mark = clip.mark(&tools(), Effect::Blur, 3, Rect { x: 40, y: 40, width: 80, height: 60 }, &|_| true).unwrap();
        let made = source.join(clip.save(&tools(), &s.file, source, &[mark], GO_ON).unwrap());
        let rest = "crop=300:300:300:0";
        let (least, text) = likeness(&s.file.path, &made, rest, rest);
        assert!(least > 45.0 && text.matches(saved).count() >= 2, "{least} {text}");
    }
}

#[test]
fn hidden_frames_at_the_start_are_not_offered() {
    let s = Setup::new("whole.mp4", &["testsrc2=s=640x480:r=25:d=4", "-pix_fmt", "yuv420p", "-g", "50"], &[]);
    let source = s.file.path.parent().unwrap();
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(["-v", "error", "-ss", "1.2", "-i"]).arg(&s.file.path).args(["-c", "copy"]).arg(source.join("b.mp4"));
    assert!(ffmpeg.status().unwrap().success());
    let file = MediaFile::open(source, "b.mp4".into()).unwrap();
    let cuts = trim::cuts(&tools(), &file.path).unwrap();
    assert!(cuts.frames.len() == 71 && cuts.frames[0] == 0.0 && cuts.starts.len() == 1, "{cuts:?}");
    let rel = trim::cut(&tools(), &file, source, (cuts.frames[0], cuts.frames[25]), GO_ON).unwrap();
    let again = trim::cuts(&tools(), &source.join(rel)).unwrap().frames;
    assert!(again.len() == 26 && again[0].abs() < 0.002, "{again:?}");
}

#[test]
fn playable_copy_keeps_the_times() {
    let s = Setup::new("a.mp4", &["testsrc2=s=1080x1920:r=30:d=2", "-pix_fmt", "yuv420p"], &[]);
    let copy = s.dir.path().join("copy.mp4");
    preview::playable(&tools(), &s.file, 5.0, &copy).unwrap();
    assert_eq!(trim::cuts(&tools(), &copy).unwrap().frames, trim::cuts(&tools(), &s.file.path).unwrap().frames);
    assert_eq!(fs::read_dir(s.dir.path()).unwrap().filter(|f| f.as_ref().unwrap().path().is_file()).count(), 1);
}

#[test]
fn closer_look_covers_the_whole_file() {
    let clip = Setup::new("klip.mp4", &["testsrc2=s=2560x1440:r=10:d=9", "-pix_fmt", "yuv420p"], &[]);
    // The list shows a clip after its first picture, and the others come later.
    let work = clip.dir.path().join("work");
    let started = preview::start(&tools(), &clip.file, &work).unwrap();
    assert!(started.left.is_some() && started.frames.len() == 1);
    let kept = Kept::new(clip.dir.path().join("kept"));
    let place = kept.save(&clip.file, &started).unwrap();
    assert!(!kept.find(&clip.file).unwrap().whole);
    let finished = preview::finish(&tools(), &clip.file, kept::read(&place).unwrap(), &work).unwrap();
    let times: Vec<f64> = finished.frames.iter().map(|frame| frame.at).collect();
    assert!(finished.left.is_none() && times.len() == 6 && times.is_sorted());
    assert_eq!((times[3], &finished.thumb), (started.frames[0].at, &started.thumb));

    let (duration, frames) = preview::details(&tools(), &clip.file, &clip.dir.path().join("work")).unwrap();
    assert!((duration - 9.0).abs() < 0.1 && frames.len() == 6, "{duration} {}", frames.len());
    assert!(frames[0].at == 0.0 && frames[5].at > 8.5 && frames.windows(2).all(|pair| pair[0].at < pair[1].at));

    let photo = Setup::new("a.jpg", &["testsrc2=s=3000x2000", "-frames:v", "1", "-update", "1"], &["-n", "-Orientation=6"]);
    let (_, parts) = preview::details(&tools(), &photo.file, &photo.dir.path().join("work")).unwrap();
    let out = photo.dir.path().join("part.jpg");
    fs::write(&out, &parts[3].jpeg).unwrap();
    let size = Command::new("exiftool").args(["-s3", "-ImageSize"]).arg(&out).output().unwrap();
    assert_eq!((parts.len(), String::from_utf8_lossy(&size.stdout).trim()), (4, "1100x1650"));

    // Pictures for comparing similar shots.
    for (setup, expected) in [(&photo, "1706x2560"), (&clip, "2560x1440")] {
        let jpeg = preview::closeup(&tools(), &setup.file, duration, &setup.dir.path().join("work")).unwrap();
        fs::write(&out, jpeg).unwrap();
        let size = Command::new("exiftool").args(["-s3", "-ImageSize"]).arg(&out).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&size.stdout).trim(), expected);
    }
}

#[test]
fn retouched_photo_keeps_its_details_but_not_the_removed_thing() {
    let red = "color=c=gray:s=900x600,drawbox=x=400:y=250:w=60:h=40:c=red:t=fill";
    let s = Setup::new(
        "wakacje nad morzem w sierpniu 2026.jpg",
        &[red, "-frames:v", "1", "-update", "1", "-q:v", "1"],
        &["-n", "-Orientation=6", "-DateTimeOriginal=2026:05:04 10:00:00", "-XMP-dc:Creator=Ola"],
    );
    // The built-in preview still shows the red box.
    let small = s.dir.path().join("small.jpg");
    fs::copy(&s.file.path, &small).unwrap();
    let thumb = format!("-ThumbnailImage<={}", small.display());
    assert!(Command::new("exiftool").args(["-q", "-overwrite_original", &thumb]).arg(&s.file.path).status().unwrap().success());
    let before = fs::read(&s.file.path).unwrap();

    let source = s.file.path.parent().unwrap();
    let mut session = Session::open(&tools(), &s.file, &s.dir.path().join("work")).unwrap();
    let Shown { width, height, step, .. } = session.shown();
    assert_eq!((width, height, step), (600, 900, 1), "upright");
    let red = |view: &[u8]| view.chunks_exact(4).filter(|p| p[0] > 150 && p[1] < 90).count();
    // Turned a quarter clockwise, the box is 40 wide and 60 high.
    assert_eq!(red(&session.view(None)) / 100, 24);
    let area = Area::Box { x: 300.0, y: 390.0, width: 70.0, height: 80.0 };
    let changed = session.apply(Effect::Remove, &area).unwrap();
    assert_eq!((red(&session.view(None)), red(&session.view(Some(changed.part))), changed.changes), (0, 0, 1));
    let undone = session.undo();
    assert_eq!((undone.part, undone.changes, red(&session.view(None)) / 100), (changed.part, 0, 24));
    // Trying a few angles counts as one change and does not blur the photo again and again.
    let straight = session.straighten(2.0);
    let sharp = session.view(None);
    session.straighten(-9.0);
    assert_eq!(session.straighten(2.0), straight);
    assert_eq!((straight.changes, straight.turns, straight.degrees), (1, 1, 2.0));
    assert!(straight.width < 600 && straight.width > 550 && session.view(None) == sharp, "{straight:?}");
    assert_eq!((session.undo().width, session.undo().changes, red(&session.view(None)) / 100), (600, 0, 24));
    let stroke = Area::Brush { points: vec![(330.0, 390.0), (330.0, 470.0)], radius: 40.0 };
    session.apply(Effect::Remove, &stroke).unwrap();
    assert!(session.apply(Effect::Blur, &Area::Box { x: 700.0, y: 0.0, width: 9.0, height: 9.0 }).is_err(), "outside");

    let rel = session.save(&tools(), &s.file, source, Some(Rect { x: 100, y: 200, width: 400, height: 500 })).unwrap();
    assert_eq!(rel, Path::new("Retouched/wakacje nad 2026-edit1.jpg"));
    let made = MediaFile::open(source, rel).unwrap();
    let info = preview::make(&tools(), &made, &s.dir.path().join("work")).unwrap().info;
    assert_eq!((info.width, info.height, info.date.as_deref()), (400, 500, Some("2026-05-04")));
    assert_eq!(red(&Session::open(&tools(), &made, &s.dir.path().join("work")).unwrap().view(None)), 0);
    let tags = Command::new("exiftool").args(["-s3", "-Orientation#", "-ThumbnailImage", "-XMP-dc:Creator"]).arg(&made.path).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&tags.stdout).trim(), "1\nOla");
    assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");
    assert_eq!(fs::read_dir(source.join("Retouched")).unwrap().count(), 1, "a temporary file is left");
}

#[test]
fn dust_is_removed_and_can_come_back() {
    let sky = "gradients=s=1500x1000:c0=0x90a8c8:c1=0xb0c0d0:x0=0:y0=0:x1=0:y1=1000,format=gbrp,\
        geq='r=r(X,Y)*(1-0.12*D):g=g(X,Y)*(1-0.12*D):b=b(X,Y)*(1-0.12*D)'";
    let spot = |x: u32, y: u32| format!("1/(1+pow(hypot(X-{x},Y-{y})/12,6))");
    let sky = sky.replace('D', &format!("({}+{})", spot(700, 400), spot(1300, 900)));
    let s = Setup::new("niebo.jpg", &[&sky, "-frames:v", "1", "-update", "1", "-q:v", "2"], &[]);
    let source = s.file.path.parent().unwrap();
    let mut session = Session::open(&tools(), &s.file, &s.dir.path().join("work")).unwrap();
    let (before, spots) = (session.view(None), session.dust());
    let is_at = |x: f64, y: f64| spots.iter().any(|spot| (spot.x - x).hypot(spot.y - y) < 3.0);
    assert!(spots.len() == 2 && is_at(700.0, 400.0) && is_at(1300.0, 900.0), "{spots:?}");

    assert_eq!(session.clean(&spots).unwrap().changes, 1);
    assert_eq!(session.dust(), []);
    let rel = session.save(&tools(), &s.file, source, None).unwrap();
    let made = MediaFile::open(source, rel).unwrap();
    assert_eq!(Session::open(&tools(), &made, &s.dir.path().join("work")).unwrap().dust(), []);
    assert_eq!(session.undo().changes, 0);
    assert!(session.view(None) == before);
}

#[test]
fn dust_in_a_clip_gives_the_light_back() {
    // Clouds go by, and dust stays in one place.
    let clouds = "color=0x90a0b0:s=1300x700:r=25:d=2,noise=alls=70:all_seed=3,gblur=sigma=7,crop=960:540:x='5*n':y='2*n'";
    let speck = "color=black:s=60x60:r=25:d=2,format=yuva420p,geq=lum=16:cb=128:cr=128:a='45/(1+pow(hypot(X-30,Y-30)/9,6))'";
    let dusty = format!("{clouds}[clouds];{speck},split[a][b];[clouds][a]overlay=600:100[one];[one][b]overlay=200:400");
    let encoder = ["-c:v", "libx264", "-crf", "8", "-pix_fmt", "yuv420p"];
    let clean = Setup::new("a.mp4", &[&[clouds][..], &encoder].concat(), &[]);
    let s = Setup::new("a.mp4", &[&[&*dusty][..], &encoder].concat(), &[]);
    let source = s.file.path.parent().unwrap();
    let clip = Clip::open(&tools(), &s.file.path).unwrap();
    let mut spots = clip.dust(&tools(), GO_ON).unwrap();
    spots.sort_by(|a, b| a.x.total_cmp(&b.x));
    let near = |spot: &Spot, x: f64, y: f64| (spot.x - x).hypot(spot.y - y) < 3.0 && (6.0..13.0).contains(&spot.radius);
    assert!(spots.len() == 2 && near(&spots[0], 230.0, 430.0) && near(&spots[1], 630.0, 130.0), "{spots:?}");

    let marks = clip.clean(&tools(), &spots, GO_ON).unwrap();
    let made = source.join(clip.save(&tools(), &s.file, source, &marks, GO_ON).unwrap());
    let small = s.dir.path().join("small.mp4");
    preview::playable(&tools(), &s.file, 5.0, &small).unwrap();
    let draft = s.dir.path().join("draft.mp4");
    clip.draft(&tools(), &small, &marks, &draft).unwrap();
    for place in ["crop=60:60:600:100", "crop=60:60:200:400"] {
        let like = |path: &Path| likeness(&clean.file.path, path, place, &format!("scale=960:540,{place}")).0;
        let (before, after, shown) = (like(&s.file.path), like(&made), like(&draft));
        assert!(before < 36.0 && after > 48.0 && shown > 42.0, "{place}: {before} {after} {shown}");
    }
    assert_eq!(clip.clean(&tools(), &spots, &|part| part < 0.5).unwrap_err(), "Stopped.");
}

/// `plate.jpg` is a part of a frame from a Pexels clip: text on a plate, with buttons, an edge and a dark line nearby.
#[test]
fn nothing_from_nearby_appears_where_text_was() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let file = MediaFile::open(&folder, "plate.jpg".into()).unwrap();
    let work = tempfile::tempdir().unwrap();
    for (left, top, right, bottom) in [(217, 217, 362, 273), (210, 215, 370, 280), (215, 215, 365, 275), (218, 218, 361, 272)] {
        let mut session = Session::open(&tools(), &file, &work.path().join("work")).unwrap();
        let area = Area::Box { x: left as f64, y: top as f64, width: (right - left) as f64, height: (bottom - top) as f64 };
        session.apply(Effect::Remove, &area).unwrap();
        let view = session.view(Some(Rect { x: left, y: top, width: right - left, height: bottom - top }));
        let mut greens: Vec<u8> = view.chunks_exact(4).map(|p| p[1]).collect();
        greens.sort_unstable();
        let (darkest, middle, lightest) = (greens[0], greens[greens.len() / 2], greens[greens.len() - 1]);
        assert!(middle - darkest < 20 && lightest - middle < 20, "{left},{top}: {darkest} {middle} {lightest}");
    }
}

/// How many pixels are red in each frame.
fn red_pixels(path: &Path) -> Vec<usize> {
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(["-v", "error", "-i"]).arg(path).args(["-vf", "scale=320:180:flags=area", "-pix_fmt", "rgb24"]);
    let out = ffmpeg.args(["-fps_mode", "passthrough", "-f", "rawvideo", "-"]).output().unwrap();
    out.stdout.chunks_exact(320 * 180 * 3).map(|f| f.chunks_exact(3).filter(|p| p[0] > 140 && p[1] < 80).count()).collect()
}

#[test]
fn a_moving_thing_is_covered_in_every_frame() {
    let scene = "color=0x608080:s=900x500:r=25:d=1.2,noise=alls=100:all_seed=7,gblur=sigma=2,\
        drawbox=x=400:y=200:w=80:h=40:c=red:t=fill,drawbox=x=410:y=208:w=24:h=12:c=white:t=fill,\
        crop=640:360:x='100+60*sin(5*t)':y='60+40*t'";
    let uneven = format!("{scene},select='not(eq(mod(n,7),3))'");
    let sound = ["-f", "lavfi", "-i", "sine=d=1.2"];
    let plain = ["-c:v", "libx264", "-pix_fmt", "yuv420p"];
    let deep = ["-c:v", "libx265", "-pix_fmt", "yuv420p10le", "-tag:v", "hvc1", "-x265-params", "log-level=error", "-fps_mode", "vfr"];
    for (name, scene, codec) in [("łódź.mp4", scene, &plain[..]), ("łódź.mov", &uneven, &deep[..])] {
        let s = Setup::new(name, &[&[scene][..], &sound, codec].concat(), &[]);
        let before = fs::read(&s.file.path).unwrap();
        assert!(red_pixels(&s.file.path).iter().all(|&n| n > 400), "{name}");
        let clip = Clip::open(&tools(), &s.file.path).unwrap();
        assert_eq!((clip.width, clip.height), (640, 360));
        // In the first frame the box starts 100 and 60 pixels closer to the corner.
        let box_at = |x: usize, y: usize| Rect { x: x - 6, y: y - 6, width: 92, height: 52 };
        let time = clip.times[10] + 0.001;
        let (x, y) = (400.0 - (100.0 + 60.0 * (5.0 * time).sin()), 200.0 - (60.0 + 40.0 * time));
        assert_eq!(clip.frame_at(time), 10);
        let marks: Vec<_> = [Effect::Remove, Effect::Blur]
            .map(|effect| clip.mark(&tools(), effect, 10, box_at(x as usize, y as usize), &|_| true).unwrap())
            .into();
        assert!(marks.iter().all(|m| m.track.first == 0 && m.track.moves.len() == clip.count()), "{name}: lost");

        let small = s.dir.path().join("small.mp4");
        preview::playable(&tools(), &s.file, 5.0, &small).unwrap();
        let draft = s.dir.path().join("draft.mp4");
        clip.draft(&tools(), &small, &marks[..1], &draft).unwrap();
        let source = s.file.path.parent().unwrap();
        let rel = clip.save(&tools(), &s.file, source, &marks[..1], GO_ON).unwrap();
        assert_eq!(red_pixels(&source.join(&rel)), vec![0; clip.count()], "{name}");
        // The draft is laid over a compressed copy, where a speck can stay on the edge.
        let left = red_pixels(&draft);
        assert!(left.len() == clip.count() && left.iter().all(|&n| n < 3), "{name}: {left:?}");
        let made = Clip::open(&tools(), &source.join(&rel)).unwrap();
        let start = |c: &Clip| c.times.iter().map(|t| t - c.times[0]).collect::<Vec<_>>();
        assert!(start(&made).iter().zip(start(&clip)).all(|(a, b)| (a - b).abs() < 0.002), "{name}: times");
        assert_eq!(sound_of(&source.join(&rel)), sound_of(&s.file.path), "{name}");

        // Blurring leaves a paler spot without the white part.
        let rel = clip.save(&tools(), &s.file, source, &marks[1..], GO_ON).unwrap();
        assert_eq!(rel.file_name().unwrap(), name.replace("ź.", "ź-edit2.").as_str());
        assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");
        assert_eq!(fs::read_dir(source.join("Retouched")).unwrap().count(), 2, "a temporary file is left");
        assert!(clip.mark(&tools(), Effect::Blur, 10, box_at(100, 100), &|part| part < 0.3).unwrap().track.moves.len() < clip.count());
    }
}

fn sound_of(path: &Path) -> Vec<u8> {
    let out = Command::new("ffmpeg").args(["-v", "error", "-i"]).arg(path).args(["-map", "0:a", "-f", "md5", "-"]).output().unwrap();
    assert!(out.stdout.len() > 30);
    out.stdout
}

/// Color of one pixel, from a photo or the first frame of a clip.
fn color(path: &Path, x: u32, y: u32) -> [i32; 3] {
    let crop = format!("format=rgb24,crop=1:1:{x}:{y}");
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg.args(["-v", "error", "-i"]).arg(path);
    let out = ffmpeg.args(["-frames:v", "1", "-vf", &crop, "-f", "rawvideo", "-"]).output().unwrap().stdout;
    [out[0], out[1], out[2]].map(i32::from)
}

fn close(found: [i32; 3], wanted: [i32; 3], most: i32) {
    let near = found.iter().zip(wanted).all(|(a, b)| (a - b).abs() <= most);
    assert!(near, "{found:?} instead of {wanted:?}");
}

fn converted(file: &MediaFile, work: &Path, output: &Path) -> (String, PathBuf) {
    let fix = preview::make(&tools(), file, work).unwrap().info.fix.expect("nothing to convert");
    let saved = write::write(&tools(), &file.clone().converted(Some(fix.clone())), output, &meta()).unwrap();
    assert_eq!(write::read(&tools(), &saved).unwrap(), meta());
    assert_eq!(fs::read_dir(saved.parent().unwrap()).unwrap().count(), 1, "a temporary file is left");
    (fix.label, saved)
}

#[test]
fn photos_are_converted_to_srgb() {
    // The expected colors come from LittleCMS.
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("Źródło");
    fs::create_dir(&source).unwrap();
    let work = dir.path().join("work");

    // A photo from a phone: Display P3, lying on its side.
    fs::write(source.join("telefon.HEIC"), include_bytes!("data/phone.heic")).unwrap();
    let phone = scan::scan(&source, None).unwrap().remove(0);
    let info = preview::make(&tools(), &phone, &work).unwrap().info;
    assert_eq!((info.width, info.height), (1200, 1800));
    let (label, saved) = converted(&phone, &work, &dir.path().join("phone"));
    assert_eq!((label.as_str(), saved.file_name().unwrap().to_str().unwrap()), ("JPG in sRGB", "telefon.jpg"));
    close(color(&saved, 600, 200), [0, 204, 73], 4);
    close(color(&saved, 600, 1600), [213, 115, 42], 4);
    let tags = Command::new("exiftool").args(["-s3", "-n", "-Orientation", "-Make", "-ProfileDescription", "-ImageSize"]).arg(&saved).output();
    assert_eq!(String::from_utf8_lossy(&tags.unwrap().stdout), "1\nTest\nsRGB IEC61966-2.1\n1200 1800\n");

    // Sixteen bits and a mark that cameras leave when they are set to Adobe RGB.
    let flat = ["color=c=0xC8783C:s=300x200,format=rgb24", "-frames:v", "1", "-pix_fmt", "rgb48le"];
    let camera = Setup::new("aparat.tif", &flat, &["-InteropIndex=R03", "-ColorSpace=Uncalibrated"]);
    let (label, saved) = converted(&camera.file, &work, &camera.output());
    assert_eq!((label.as_str(), saved.extension().unwrap().to_str().unwrap()), ("JPG in sRGB", "jpg"));
    close(color(&saved, 100, 100), [224, 121, 53], 3);

    let plain = Setup::new("zwykłe.tif", &flat, &[]);
    let (label, saved) = converted(&plain.file, &work, &plain.output());
    assert_eq!(label, "JPG");
    close(color(&saved, 100, 100), [200, 120, 60], 3);

    let good = Setup::new("dobre.jpg", &["testsrc2=s=640x480", "-frames:v", "1", "-update", "1"], &[]);
    assert_eq!(preview::make(&tools(), &good.file, &work).unwrap().info.fix, None);
}

#[test]
fn pictures_from_other_programs_become_jpeg() {
    let work = tempfile::tempdir().unwrap();
    let work = work.path().join("work");
    let flat = |format| ["color=c=0xC8783C:s=300x200,format=rgb24", "-frames:v", "1", "-pix_fmt", format];
    let avif = ["color=c=0xC8783C:s=300x200,format=yuv444p", "-frames:v", "1", "-c:v", "libaom-av1", "-still-picture", "1"];
    let webp = [&flat("bgra")[..], &["-c:v", "libwebp", "-lossless", "1"]].concat();
    let types = [("głębia.png", &flat("rgb48be")[..]), ("warstwa.png", &flat("rgba")), ("lista.bmp", &flat("bgr24")), ("sieć.webp", &webp), ("nowe.avif", &avif)];
    for (name, how) in types {
        let s = Setup::new(name, how, &[]);
        let info = preview::make(&tools(), &s.file, &work).unwrap().info;
        assert_eq!((info.width, info.height, info.fix.unwrap().must), (300, 200, true), "{name}");
        let (label, saved) = converted(&s.file, &work, &s.output());
        assert_eq!((label.as_str(), saved.extension().unwrap()), ("JPG", "jpg".as_ref()), "{name}");
        close(color(&saved, 100, 100), [200, 120, 60], 4);
    }
}

#[test]
fn an_empty_background_stays_in_png_and_is_white_elsewhere() {
    // The left half was erased, but its red color is still in the file.
    let half = "color=c=red:s=400x300,format=rgba,geq=r=255:g=0:b=0:a='if(lt(X,200),0,255)'";
    let s = Setup::new("wycięte.png", &[half, "-frames:v", "1"], &["-XMP-dc:Title=FOREIGN", "-Description=FOREIGN"]);
    let work = s.dir.path().join("work");
    let seen = preview::make(&tools(), &s.file, &work).unwrap();
    assert!(seen.info.transparent && seen.info.fix.is_none());
    let shown = s.dir.path().join("shown.jpg");
    fs::write(&shown, &seen.frames[0].jpeg).unwrap();
    close(color(&shown, 50, 150), [255, 255, 255], 3);
    close(color(&shown, 350, 150), [254, 0, 0], 4);

    let saved = write::write(&tools(), &s.file, &s.output(), &meta()).unwrap();
    assert_eq!((saved.extension().unwrap(), write::read(&tools(), &saved).unwrap()), ("png".as_ref(), meta()));
    no_foreign_text(&saved);
    let bytes = fs::read(&saved).unwrap();
    let at = |text: &[u8]| bytes.windows(text.len()).position(|part| part == text).unwrap();
    assert!(at(b"adobe.xmp") < at(b"IDAT"));
    assert!(preview::make(&tools(), &scan::scan(&s.output(), None).unwrap()[0], &work).unwrap().info.transparent);

    let session = Session::open(&tools(), &s.file, &work).unwrap();
    let rel = session.save(&tools(), &s.file, s.file.path.parent().unwrap(), None).unwrap();
    close(color(&s.file.path.parent().unwrap().join(rel), 50, 150), [255, 255, 255], 3);
}

#[test]
fn clips_are_converted_to_h264() {
    let hevc = ["-c:v", "libx265", "-tag:v", "hvc1", "-x265-params"];
    let phone = Setup::new(
        "telefon.mov",
        &[&["testsrc2=s=640x480:r=30:d=2", "-f", "lavfi", "-i", "sine=d=2", "-pix_fmt", "yuv420p10le"][..], &hevc, &["log-level=error"]].concat(),
        &[],
    );
    let work = phone.dir.path().join("work");
    let (label, saved) = converted(&phone.file, &work, &phone.output());
    let info = preview::make(&tools(), &scan::scan(&phone.output(), None).unwrap()[0], &work).unwrap().info;
    assert_eq!((label.as_str(), info.codec.as_str(), info.fps, info.sound), ("H.264", "avc1", 30.0, true));
    assert_eq!(trim::cuts(&tools(), &saved).unwrap().frames, trim::cuts(&tools(), &phone.file.path).unwrap().frames);
    assert_eq!(sound_of(&saved), sound_of(&phone.file.path));

    // White paper in HDR has 58% of the signal; in an ordinary clip that would be dark gray.
    let gray = "color=c=gray:s=640x480:r=25:d=1,format=yuv420p10le,geq=lum=571:cb=512:cr=512";
    let bright = "log-level=error:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc";
    let hdr = Setup::new("hdr.mp4", &[&[gray][..], &hevc, &[bright]].concat(), &[]);
    let (_, saved) = converted(&hdr.file, &work, &hdr.output());
    close(color(&saved, 100, 100), [232, 232, 232], 5);

    let odd = Setup::new("dziwny.mp4", &["testsrc2=s=640x480:r=24.95:d=6", "-pix_fmt", "yuv420p"], &[]);
    let (label, saved) = converted(&odd.file, &work, &odd.output());
    assert_eq!(label, "H.264 at 25 fps");
    let frames = trim::cuts(&tools(), &saved).unwrap().frames;
    assert!((149..=151).contains(&(frames.len() - 1)), "{}", frames.len());
}

#[test]
fn clips_in_other_files_become_mp4() {
    let scene = ["testsrc2=s=640x480:r=30000/1001:d=3", "-f", "lavfi", "-i", "sine=d=3"];
    let types: [(&str, &[&str]); 9] = [
        ("ekran.mkv", &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "libopus"]),
        ("sieć.webm", &["-c:v", "libvpx-vp9", "-deadline", "realtime", "-cpu-used", "8", "-c:a", "libopus"]),
        ("aparat.AVI", &["-c:v", "mjpeg", "-pix_fmt", "yuvj422p", "-c:a", "pcm_s16le"]),
        ("strumień.avi", &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "mp3"]),
        ("kamera.MTS", &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "ac3", "-f", "mpegts"]),
        ("taśma.mpg", &["-c:v", "mpeg2video", "-q:v", "3", "-c:a", "mp2", "-f", "vob"]),
        ("stary.wmv", &["-c:v", "wmv2", "-q:v", "3", "-c:a", "wmav2"]),
        ("telefon.3gp", &["-c:v", "mpeg4", "-q:v", "3", "-c:a", "aac"]),
        ("gotowe.m4v", &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac", "-f", "mp4"]),
    ];
    std::thread::scope(|threads| {
        for (name, how) in types {
            threads.spawn(move || {
                let s = Setup::new(name, &[&scene[..], how].concat(), &[]);
                let before = fs::read(&s.file.path).unwrap();
                let work = s.dir.path().join("work");
                let info = preview::make(&tools(), &s.file, &work).unwrap_or_else(|e| panic!("{name}: {e}")).info;
                assert_eq!((info.width, info.height, info.sound), (640, 480, true), "{name}");
                assert!((info.duration - 3.0).abs() < 0.2 && (info.fps - 29.97).abs() < 0.01, "{name}: {} s, {} fps", info.duration, info.fps);
                let (label, saved) = converted(&s.file, &work, &s.output());
                assert_eq!(label, if name == "gotowe.m4v" { "MP4" } else { "MP4 in H.264" }, "{name}");
                assert_eq!(saved.extension().unwrap(), "mp4");
                let copy = scan::scan(&s.output(), None).unwrap().remove(0);
                let info = preview::make(&tools(), &copy, &work).unwrap().info;
                assert_eq!((info.fix.clone(), info.codec.as_str(), info.sound), (None, "avc1", true), "{name}");
                assert!((info.fps - 29.97).abs() < 0.01, "{name}: {} fps", info.fps);
                let frames = trim::cuts(&tools(), &saved).unwrap().frames;
                assert!((88..=93).contains(&frames.len()), "{name}: {} frames", frames.len());
                assert_eq!(fs::read(&s.file.path).unwrap(), before, "the original changed");
                let silent = s.file.clone().without_sound(true).converted(preview::make(&tools(), &s.file, &work).unwrap().info.fix);
                let saved = write::write(&tools(), &silent, &s.dir.path().join("ciche"), &meta()).unwrap();
                let copy = MediaFile::open(saved.parent().unwrap(), saved.file_name().unwrap().into()).unwrap();
                assert!(!preview::make(&tools(), &copy, &work).unwrap().info.sound, "{name}");
            });
        }
    });
}

#[test]
fn clips_from_older_cameras_get_square_pixels_and_whole_frames() {
    let tape = "testsrc2=s=1440x1080:r=50:d=2,interlace,setsar=4/3";
    let s = Setup::new("kaseta.m2ts", &[tape, "-c:v", "mpeg2video", "-flags", "+ildct+ilme", "-q:v", "3", "-f", "mpegts"], &[]);
    let work = s.dir.path().join("work");
    let info = preview::make(&tools(), &s.file, &work).unwrap().info;
    assert_eq!((info.width, info.height, info.fps), (1920, 1080, 25.0));
    let (_, saved) = converted(&s.file, &work, &s.output());
    let about = Command::new("ffmpeg").arg("-i").arg(&saved).output().unwrap().stderr;
    let about = String::from_utf8_lossy(&about);
    assert!(about.contains("1920x1080 [SAR 1:1") && about.contains("progressive"), "{about}");
}

/// Trimming and retouching work on an ordinary copy of such a clip.
#[test]
fn clips_in_other_files_can_be_trimmed() {
    let s = Setup::new("ekran.webm", &["testsrc2=s=640x480:r=25:d=3", "-c:v", "libvpx", "-deadline", "realtime"], &[]);
    let plain = s.dir.path().join("plain.mp4");
    convert::plain_clip(&tools(), &s.file, &plain, &s.dir.path().join("work")).unwrap();
    let file = MediaFile { path: plain, rel: "ekran.mp4".into(), ..s.file.clone() };
    let source = s.file.path.parent().unwrap();
    let cuts = trim::cuts(&tools(), &file.path).unwrap();
    let rel = trim::cut(&tools(), &file, source, (cuts.frames[10], cuts.frames[60]), GO_ON).unwrap();
    assert_eq!(rel, Path::new("Trimmed/ekran-cut1.mp4"));
    assert_eq!(trim::cuts(&tools(), &source.join(rel)).unwrap().frames.len(), 51);
}

#[test]
fn a_recording_with_longer_sound_and_a_single_frame_are_fine() {
    let picture = ["testsrc2=s=640x480:r=25:d=3", "-f", "lavfi", "-i", "sine=d=6", "-c:v", "libvpx", "-deadline", "realtime"];
    let s = Setup::new("ekran.webm", &picture, &[]);
    let info = preview::make(&tools(), &s.file, &s.dir.path().join("work")).unwrap().info;
    assert!((info.duration - 3.0).abs() < 0.1 && !info.damaged, "{info:?}");
    convert::plain_clip(&tools(), &s.file, &s.dir.path().join("plain.mp4"), &s.dir.path().join("work")).unwrap();

    let s = Setup::new("klatka.mov", &["testsrc2=s=640x480:r=25", "-frames:v", "1", "-c:v", "prores_ks"], &[]);
    assert_eq!(preview::make(&tools(), &s.file, &s.dir.path().join("work")).unwrap().frames.len(), 1);
}

#[test]
fn everything_but_the_picture_can_be_removed() {
    let secret = ["-XMP:Title=FOREIGN", "-GPSLatitude=50.1", "-GPSLatitudeRef=N"];
    let photo: Vec<&str> = [&secret[..], &["-Make=FOREIGN", "-DateTimeOriginal=2026:01:01 10:00:00", "-Orientation#=6"]].concat();
    let clip = ["-XMP:Title=FOREIGN", "-ItemList:Title=FOREIGN", "-Keys:GPSCoordinates=50.1, 19.9, 200", "-UserData:Comment=FOREIGN"];
    let picture = ["testsrc2=s=320x240", "-frames:v", "1"];
    for ext in ["jpg", "png", "tif", "webp", "bmp"] {
        let s = Setup::new(&format!("Łąka.{ext}"), &picture, if ext == "bmp" { &[] } else { &photo });
        let copy = write::clean(&tools(), &s.file, &s.output()).unwrap_or_else(|e| panic!("{ext}: {e}"));
        assert_eq!(copy.file_name().unwrap(), s.file.path.file_name().unwrap());
        assert_clean(&copy);
        if ext == "jpg" {
            let up = Command::new("exiftool").args(["-s3", "-n", "-Orientation"]).arg(&copy).output().unwrap();
            assert_eq!(String::from_utf8_lossy(&up.stdout).trim(), "6");
        }
    }
    let s = Setup::new("page.tif", &picture, &["-DocumentName=FOREIGN", "-Software=FOREIGN", "-HostComputer=FOREIGN"]);
    assert_clean(&write::clean(&tools(), &s.file, &s.output()).unwrap());
    let note = "h264_metadata=sei_user_data=17ee8c60-f84d-11d9-8cd6-0800200c9a66+FOREIGN";
    let s = Setup::new("camera.mts", &["testsrc2=s=320x240:r=25:d=2", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-bsf:v", note], &[]);
    let has_note = |path: &Path| fs::read(path).unwrap().windows(7).any(|bytes| bytes == b"FOREIGN");
    assert!(has_note(&s.file.path));
    assert!(!has_note(&write::clean(&tools(), &s.file, &s.output()).unwrap()));
    let sound = ["testsrc2=s=320x240:r=25:d=2", "-f", "lavfi", "-i", "sine=d=2", "-pix_fmt", "yuv420p", "-metadata", "comment=FOREIGN"];
    for ext in ["mp4", "mov", "m4v", "mkv", "avi", "webm", "mts", "m2ts", "mpg", "wmv", "3gp"] {
        let args = if ext == "3gp" { [&sound[..], &["-c:v", "libx264", "-c:a", "aac"]].concat() } else { sound.to_vec() };
        let s = Setup::new(&format!("Łąka.{ext}"), &args, if ["mp4", "mov", "m4v"].contains(&ext) { &clip } else { &[] });
        let copy = write::clean(&tools(), &s.file, &s.output()).unwrap_or_else(|e| panic!("{ext}: {e}"));
        assert_clean(&copy);
        assert!(fs::read_dir(s.output()).unwrap().count() == 1, "{ext}: something was left");
    }
}

fn assert_clean(path: &Path) {
    no_foreign_text(path);
    let out = Command::new("exiftool").args(["-a", "-s", "-GPS*", "-DateTimeOriginal", "-CreateDate", "-Make"]).arg(path).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(!text.lines().any(|line| !line.contains("0000:00:00")), "{path:?} still has:\n{text}");
}

/// Makes a picture of the sea with FFmpeg, `change` spoils it.
fn sea(target: &Path, change: &str, more: &[&str]) {
    let mut args = vec!["-v", "error", "-y", "-f", "lavfi", "-i", "color=0xa8c4e0:s=1280x960:r=25,drawbox=y=520:h=440:c=0x305068:t=fill,drawbox=x=300:y=600:w=90:h=60:c=0xd0b080:t=fill,drawbox=x=820:y=700:w=140:h=50:c=0x102030:t=fill,drawbox=x=560:y=200:w=120:h=90:c=0xf0f0e0:t=fill,drawbox=x=960:y=260:w=70:h=70:c=0x8090a0:t=fill,drawbox=x=180:y=220:w=70:h=70:c=0x8090a0:t=fill"];
    args.extend(["-vf", change]);
    args.extend(more);
    assert!(Command::new("ffmpeg").args(args).arg(target).status().unwrap().success());
}

#[test]
fn finds_and_repairs_what_agencies_refuse() {
    use Fault::{BlackEnd, BlackStart, Dark, Flickering, Noisy, Shaky, Tilted};
    let shake = "drawgrid=w=97:h=83:t=3:c=gray@0.6,crop=960:640:x='160+8*sin(n*0.9)+6*sin(n*0.37)':y='190+8*sin(n*0.7)'";
    let cases: [(&str, &str, &[&str], &[Fault]); 6] = [
        ("good.jpg", "crop=960:640", &["-frames:v", "1", "-q:v", "2"], &[]),
        ("bad.jpg", "rotate=3*PI/180,crop=960:640,noise=alls=40:allf=t", &["-frames:v", "1", "-q:v", "1"], &[Noisy, Tilted]),
        ("dark.png", "crop=960:640,exposure=-2.6", &["-frames:v", "1"], &[Dark]),
        ("good.mp4", "crop=960:640:x='4*n':y=190,format=yuv420p", &["-t", "2", "-crf", "18"], &[]),
        ("shaky.mp4", shake, &["-t", "3", "-crf", "18", "-pix_fmt", "yuv420p"], &[Shaky]),
        ("flicker.mp4", "crop=960:640,eq=brightness='0.08*sin(n*2.1)':eval=frame,tpad=start=5:stop=3:color=black", &["-t", "3", "-crf", "18", "-pix_fmt", "yuv420p"], &[Flickering, BlackStart, BlackEnd]),
    ];
    let dir = tempfile::tempdir().unwrap();
    std::thread::scope(|threads| {
        for (name, change, more, faults) in cases {
            let source = dir.path();
            threads.spawn(move || {
                sea(&source.join(name), change, more);
                let look = |rel: &Path| {
                    let file = MediaFile::open(source, rel.into()).unwrap();
                    let work = source.join(format!("work-{name}"));
                    let info = preview::make(&tools(), &file, &work).unwrap().info;
                    let found = check::check(&tools(), &file, &info, &work, GO_ON).unwrap();
                    (file, info, found)
                };
                let (file, info, found) = look(Path::new(name));
                let mut kinds: Vec<Fault> = found.iter().map(|problem| problem.fault).collect();
                if name == "flicker.mp4" {
                    // The end depends on the length of the clip.
                    kinds.retain(|&kind| kind != BlackEnd);
                    assert_eq!(kinds, [Flickering, BlackStart], "{name}: {found:?}");
                } else {
                    assert_eq!(kinds, faults, "{name}: {found:?}");
                }
                if found.is_empty() {
                    return;
                }
                let before = std::fs::read(&file.path).unwrap();
                let made = check::repair(&tools(), &file, source, &found, &source.join(format!("repair-{name}")), GO_ON).unwrap();
                let (_, after, left) = look(&made);
                assert_eq!(left, [], "{name}");
                assert_eq!(std::fs::read(&file.path).unwrap(), before);
                if name == "flicker.mp4" {
                    assert!(after.duration < info.duration - 0.15);
                }
            });
        }
    });
}
