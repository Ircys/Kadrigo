//! Runs the bundled programs: FFmpeg and ExifTool.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

#[derive(Clone, Debug)]
pub struct Tools {
    pub ffmpeg: PathBuf,
    /// Windows: the folder with `perl.exe` and `exiftool.pl`; elsewhere: the program.
    pub exiftool: PathBuf,
}

impl Tools {
    /// The tools shipped with the app; outside Windows (tests) the ones from the system.
    pub fn locate(resource_dir: &Path) -> Self {
        let ffmpeg = resource_dir.join("ffmpeg").join("ffmpeg.exe");
        let exiftool = plain_path(resource_dir.join("exiftool").join("exiftool_files"));
        if cfg!(windows) {
            Self { ffmpeg, exiftool }
        } else {
            Self { ffmpeg: "ffmpeg".into(), exiftool: "exiftool".into() }
        }
    }

    pub fn check(&self) -> Result<(), String> {
        run(command(&self.ffmpeg).arg("-version"), None, "FFmpeg")?;
        self.exiftool(&["-ver".into()])?;
        Ok(())
    }

    /// Arguments go through stdin in UTF-8, because the Windows command line breaks
    /// letters such as `ż` in the paths passed to ExifTool.
    pub fn exiftool(&self, args: &[String]) -> Result<String, String> {
        let mut input = String::from("-charset\nfilename=UTF8\n");
        for arg in args {
            input.push_str(&one_line(arg));
            input.push('\n');
        }
        run(self.exiftool_command().args(["-@", "-"]), Some(input), "ExifTool")
    }

    /// Runs the bundled Perl from its own folder, without paths in the arguments:
    /// `exiftool.exe` loses letters from outside the system code page.
    fn exiftool_command(&self) -> Command {
        if cfg!(windows) {
            let mut perl = command(&self.exiftool.join("perl.exe"));
            perl.current_dir(&self.exiftool).arg("exiftool.pl");
            perl
        } else {
            command(&self.exiftool)
        }
    }
}

/// Perl does not work in a folder whose name is outside the system code page
/// (such as `Żaneta` on English Windows). The short name from Windows, such as
/// `ANETA~1`, has plain letters only.
#[cfg(windows)]
fn plain_path(path: PathBuf) -> PathBuf {
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Storage::FileSystem::GetShortPathNameW;

    if path.as_os_str().is_ascii() {
        return path;
    }
    let long: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut short = vec![0u16; 1024];
    // SAFETY: `long` ends with a zero and the length of `short` is the real one.
    let length = unsafe { GetShortPathNameW(long.as_ptr(), short.as_mut_ptr(), short.len() as u32) } as usize;
    if length == 0 || length >= short.len() {
        return path;
    }
    short.truncate(length);
    std::ffi::OsString::from_wide(&short).into()
}

#[cfg(not(windows))]
fn plain_path(path: PathBuf) -> PathBuf {
    path
}

/// ExifTool reads one argument per line.
fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

pub fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Starts a program that ends together with the app, also when the app is closed in the middle of the work.
pub fn spawn(command: &mut Command) -> std::io::Result<Child> {
    let child = command.spawn()?;
    #[cfg(windows)]
    job::add(&child);
    Ok(child)
}

/// Windows ends all programs of a job when the last handle to it is closed, and the only one belongs to the app.
#[cfg(windows)]
mod job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };

    static JOB: OnceLock<usize> = OnceLock::new();

    pub fn add(child: &Child) {
        // SAFETY: the structure is plain data of the size passed next to it, and both handles are open.
        unsafe {
            let job = JOB.get_or_init(|| {
                let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
                limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                let size = size_of_val(&limits) as u32;
                SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size);
                job as usize
            });
            AssignProcessToJobObject(*job as _, child.as_raw_handle() as _);
        }
    }
}

pub fn run(command: &mut Command, input: Option<String>, name: &str) -> Result<String, String> {
    run_with_warnings(command, input, name).map(|(text, _)| text)
}

/// Like `run`, but also returns what a program that succeeded had to complain about.
pub fn run_with_warnings(command: &mut Command, input: Option<String>, name: &str) -> Result<(String, String), String> {
    let stdin = if input.is_some() { Stdio::piped() } else { Stdio::null() };
    let mut child = spawn(command.stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped()))
        .map_err(|e| format!("Could not start {name}: {e}"))?;
    if let (Some(input), Some(mut stdin)) = (input, child.stdin.take()) {
        stdin
            .write_all(input.as_bytes())
            .map_err(|e| format!("{name} stopped unexpectedly: {e}"))?;
    }
    let output = child.wait_with_output().map_err(|e| format!("{name}: {e}"))?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    if output.status.success() {
        Ok((String::from_utf8_lossy(&output.stdout).into_owned(), stderr.into_owned()))
    } else {
        Err(failure(name, &stderr))
    }
}

fn failure(name: &str, complaints: &str) -> String {
    let reason = complaints.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("unknown error");
    format!("{name}: {}", reason.trim())
}

/// Gets numbers from 0 to 1 as the work goes on. Returns false when it should end.
pub type Progress<'a> = &'a (dyn Fn(f64) -> bool + Sync);

/// Goes in front of the other arguments of FFmpeg for `run_long` and `watch`.
pub const PROGRESS: [&str; 3] = ["-nostats", "-progress", "pipe:1"];

/// Runs FFmpeg that saves `count` frames.
pub fn run_long(ffmpeg: &mut Command, count: usize, progress: Progress) -> Result<(), String> {
    ffmpeg.stdin(Stdio::null());
    watch(start(ffmpeg)?, count, progress)
}

pub fn start(ffmpeg: &mut Command) -> Result<Child, String> {
    spawn(ffmpeg.stdout(Stdio::piped()).stderr(Stdio::piped())).map_err(|e| format!("Could not start FFmpeg: {e}"))
}

pub fn watch(mut ffmpeg: Child, count: usize, progress: Progress) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("FFmpeg: {e}");
    let (Some(numbers), Some(mut errors)) = (ffmpeg.stdout.take(), ffmpeg.stderr.take()) else {
        return Err("FFmpeg: no output".into());
    };
    std::thread::scope(|threads| {
        // A full pipe would stop FFmpeg.
        let complaints = threads.spawn(move || {
            let mut text = Vec::new();
            let _ = errors.read_to_end(&mut text);
            String::from_utf8_lossy(&text).into_owned()
        });
        for line in BufReader::new(numbers).lines().map_while(Result::ok) {
            let Some(frame) = line.strip_prefix("frame=").and_then(|n| n.trim().parse::<f64>().ok()) else { continue };
            if !progress((frame / count as f64).min(1.0)) {
                let _ = ffmpeg.kill();
                let _ = ffmpeg.wait();
                return Err("Stopped.".into());
            }
        }
        let status = ffmpeg.wait().map_err(failed)?;
        let complaints = complaints.join().unwrap_or_default();
        if status.success() { Ok(()) } else { Err(failure("FFmpeg", &complaints)) }
    })
}
