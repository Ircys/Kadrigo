#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod key;

use base64::{Engine, engine::general_purpose::STANDARD};
use kadrigo_core::adjust::{self, Adjust};
use kadrigo_core::agency::{self, Agency};
use kadrigo_core::ask::{self, Ai, Maker};
use kadrigo_core::ai::{self, AiError, Described, Editorial, Notes, Quality};
use kadrigo_core::brands::{self, Checked};
use kadrigo_core::check::{self, Problem};
use kadrigo_core::convert;
use kadrigo_core::dust::Spot;
use kadrigo_core::fill::Rect;
use kadrigo_core::history::{Counts, Entry, Folder, History, Original, Past};
use kadrigo_core::kept::{self, Found, Kept};
use kadrigo_core::meta::Metadata;
use kadrigo_core::moving::{Clip, Mark};
use kadrigo_core::newer::{self, Newer};
use kadrigo_core::preview::{self, Info, Preview};
use kadrigo_core::retouch::{Area, Effect, Session, Shown};
use kadrigo_core::scan::{self, Kind, MediaFile};
use kadrigo_core::still;
use kadrigo_core::tools::Tools;
use kadrigo_core::trim::{self, Cuts};
use kadrigo_core::write;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::ipc::Channel;
use tauri::{Manager, State};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_window_state::StateFlags;

/// Bytes on disk for previews, enough for several thousand files.
const MOST_PREVIEWS: u64 = 2_000_000_000;

/// Spots of dust removed together are one entry.
type Marks = Vec<Vec<Mark>>;

struct App {
    tools: Tools,
    history: History,
    /// Previews stay on disk, so that hundreds of files do not fill the memory and a folder opens at once the next time.
    previews: Kept,
    /// Files needed only as long as the folder is open.
    cache: PathBuf,
    batch: Mutex<Batch>,
    /// The photo in the retouch window.
    retouched: Mutex<Option<(u64, Session)>>,
    /// The clip in the retouch window with the places marked so far.
    marked: Mutex<Option<(u64, Clip, Marks)>>,
    /// Held while a clip is turned into an ordinary MP4.
    plain: Mutex<()>,
    /// Ends the work on a single clip.
    stop: AtomicBool,
    next_id: AtomicU64,
}

#[derive(Default)]
struct Batch {
    source: PathBuf,
    files: HashMap<u64, MediaFile>,
    /// New files and their sizes at the last look. One that still grows is being copied.
    arriving: HashMap<PathBuf, u64>,
    /// What is known about a file, and where its preview is.
    infos: HashMap<u64, (Info, PathBuf)>,
    /// Held while the rest of a preview is made, because the list and the AI can ask for it at the same time.
    finishing: HashMap<u64, Arc<Mutex<()>>>,
}

#[derive(Serialize)]
struct Item {
    id: u64,
    name: String,
    kind: Kind,
    size: u64,
    /// Name of the copy when the original name is too long for Adobe Stock.
    short: Option<String>,
    /// Name of the copy when it is converted to another type of file.
    remade: Option<String>,
    /// Texts from an earlier session. `saved` only if the copy is still in the output folder.
    past: Option<Entry>,
    /// The preview, if it is there from the last time.
    seen: Option<Seen>,
}

/// Options for all copies in the folder.
#[derive(Clone, Copy, Deserialize)]
struct Saving {
    short: bool,
    silent: bool,
    convert: bool,
}

#[derive(Serialize)]
struct Seen {
    info: Info,
    thumb: String,
    /// Whether all pictures of a clip are there.
    whole: bool,
}

impl App {
    fn file(&self, id: u64) -> Result<MediaFile, String> {
        let batch = self.batch.lock().unwrap();
        batch.files.get(&id).cloned().ok_or_else(|| "This file is no longer on the list.".into())
    }

    /// Tells the window how the work goes on, until `clip_stop`.
    fn watched(&self, progress: Channel<f64>) -> impl Fn(f64) -> bool {
        self.stop.store(false, Ordering::Relaxed);
        self.reported(progress)
    }

    /// The same for one of many files, where a stop has to hold for the next ones too.
    fn reported(&self, progress: Channel<f64>) -> impl Fn(f64) -> bool {
        move |part| {
            // The window may already be gone.
            let _ = progress.send(part);
            !self.stop.load(Ordering::Relaxed)
        }
    }

    /// The clip for the windows that change it. One in an unusual type of file is first turned into an ordinary MP4.
    fn clip_file(&self, id: u64) -> Result<MediaFile, String> {
        let file = self.file(id)?;
        if !scan::is_other_clip(&file.path) {
            return Ok(file);
        }
        // A window asks for a few things at once, and one copy is enough for all of them.
        let _one = self.plain.lock().unwrap();
        let copy = self.cache.join(format!("plain-{id}.mp4"));
        if !copy.exists() {
            let partial = self.cache.join(format!("plain-{id}.part.mp4"));
            convert::plain_clip(&self.tools, &file, &partial, &self.cache.join(format!("plain-{id}")))?;
            fs::rename(&partial, &copy).map_err(|e| format!("Working folder: {e}"))?;
        }
        Ok(MediaFile { path: copy, rel: file.rel.with_extension("mp4"), ..file })
    }

    /// The file with everything that the user wants from its copy.
    fn file_to_save(&self, id: u64, wanted: Saving) -> Result<MediaFile, String> {
        let file = self.file(id)?;
        let fix = self.batch.lock().unwrap().infos.get(&id).and_then(|(info, _)| info.fix.clone());
        let fix = fix.filter(|fix| wanted.convert || fix.must);
        Ok(file.with_short_name(wanted.short).converted(fix).without_sound(wanted.silent))
    }

    /// Numbers a file and finds its texts in the history.
    fn item(&self, file: &MediaFile, output: &Path) -> (u64, Item) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let past = self.history.find(&file.path, file.size).map(|mut entry| {
            let copy = output.join(&file.rel);
            entry.saved = entry.saved.filter(|saved| saved.parent() == copy.parent() && saved.is_file());
            entry
        });
        let last = |path: &Option<PathBuf>| path.as_deref().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned());
        let name = file.rel.to_string_lossy().into_owned();
        (id, Item { id, name, short: last(&file.short), remade: last(&file.remade), kind: file.kind, size: file.size, past, seen: None })
    }

    /// Puts a file found in the folder on the list, with its preview if there is one from the last time.
    fn list(&self, batch: &mut Batch, file: MediaFile, output: &Path) -> Item {
        let (id, mut item) = self.item(&file, output);
        if let Some(Found { place, info, thumb, whole }) = self.previews.find(&file) {
            item.seen = Some(Seen { info: info.clone(), thumb: jpeg_url(&thumb), whole });
            batch.infos.insert(id, (info, place));
        }
        batch.files.insert(id, file);
        item
    }

    /// Puts a file made by the app on the list.
    fn add(&self, source: &Path, rel: PathBuf, output: &Path) -> Result<Item, String> {
        let file = MediaFile::open(source, rel)?;
        let (id, item) = self.item(&file, output);
        self.batch.lock().unwrap().files.insert(id, file);
        Ok(item)
    }

    /// Works on the photo in the retouch window.
    fn retouch<T>(&self, id: u64, work: impl FnOnce(&mut Session) -> Result<T, String>) -> Result<T, String> {
        match self.retouched.lock().unwrap().as_mut() {
            Some((open, session)) if *open == id => work(session),
            _ => Err("This photo is no longer open.".into()),
        }
    }

    /// Works on the clip in the retouch window.
    fn clip<T>(&self, id: u64, work: impl FnOnce(&Clip, &mut Marks) -> Result<T, String>) -> Result<T, String> {
        match self.marked.lock().unwrap().as_mut() {
            Some((open, clip, marks)) if *open == id => work(clip, marks),
            _ => Err("This clip is no longer open.".into()),
        }
    }

    /// A copy of the clip that plays in the windows.
    fn playable(&self, id: u64) -> Result<PathBuf, String> {
        let copy = self.cache.join(format!("playable-{id}.mp4"));
        if !copy.exists() {
            let duration = self.batch.lock().unwrap().infos.get(&id).map_or(0.0, |(info, _)| info.duration);
            preview::playable(&self.tools, &self.clip_file(id)?, duration, &copy)?;
        }
        Ok(copy)
    }

    fn record(&self, id: u64, entry: &Entry, copy: Option<&Path>) -> Result<(), String> {
        let file = self.file(id)?;
        let place = self.batch.lock().unwrap().infos.get(&id).map(|(_, place)| place.clone());
        let thumb = place.and_then(|place| kept::thumb(&place)).unwrap_or_default();
        let name = file.rel.to_string_lossy();
        let original = Original { path: &file.path, size: file.size, name: &name, kind: file.kind, thumb: &thumb };
        self.history.record(&original, entry, copy)
    }

    /// Keeps a preview on disk for the list, the AI and the next time.
    fn keep(&self, id: u64, file: &MediaFile, made: &Preview) -> Result<Seen, String> {
        let place = self.previews.save(file, made)?;
        self.batch.lock().unwrap().infos.insert(id, (made.info.clone(), place));
        Ok(Seen { info: made.info.clone(), thumb: jpeg_url(&made.thumb), whole: made.left.is_none() })
    }

    /// Keeps what the check found.
    fn judge(&self, id: u64, mut made: Preview, found: Vec<Problem>) -> Result<Vec<Problem>, String> {
        made.info.problems = Some(found.clone());
        self.keep(id, &self.file(id)?, &made)?;
        Ok(found)
    }

    /// The preview with all its pictures. The ones that are missing are made now.
    fn whole_preview(&self, id: u64) -> Result<Preview, String> {
        let file = self.file(id)?;
        let turn = self.batch.lock().unwrap().finishing.entry(id).or_default().clone();
        let _one = turn.lock().unwrap();
        let known = self.batch.lock().unwrap().infos.get(&id).map(|(_, place)| place.clone());
        let preview = kept::read(&known.ok_or("The preview of this file is not ready yet.")?)?;
        if preview.left.is_none() {
            return Ok(preview);
        }
        let made = preview::finish(&self.tools, &file, preview, &self.cache.join(format!("rest-{id}")))?;
        self.keep(id, &file, &made)?;
        Ok(made)
    }
}

fn jpeg_url(jpeg: &[u8]) -> String {
    format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg))
}

/// Disk and FFmpeg work, away from the window thread.
async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| format!("Internal error: {e}"))?
}

#[tauri::command]
async fn scan_folder(app: tauri::AppHandle, source: PathBuf, output: PathBuf) -> Result<Vec<Item>, String> {
    blocking(move || {
        let state = app.state::<App>();
        state.tools.check()?;
        let files = scan::scan(&source, Some(&output))?;
        scan::clean(&source);
        scan::clean(&output);
        let _ = fs::remove_dir_all(&state.cache);
        fs::create_dir_all(&state.cache).map_err(|e| format!("Working folder: {e}"))?;
        let mut batch = Batch { source, ..Batch::default() };
        let items = files.into_iter().map(|file| state.list(&mut batch, file, &output)).collect();
        *state.batch.lock().unwrap() = batch;
        Ok(items)
    })
    .await
}

/// Files that came to the open folder after `scan_folder`. Each is returned once, when it is there as a whole.
#[tauri::command]
async fn new_files(app: tauri::AppHandle, source: PathBuf, output: PathBuf) -> Result<Vec<Item>, String> {
    blocking(move || {
        let state = app.state::<App>();
        let known = |batch: &Batch| batch.files.values().map(|file| file.path.clone()).collect();
        let before: HashSet<PathBuf> = known(&state.batch.lock().unwrap());
        let found = scan::added(&source, Some(&output), &before)?;
        let mut batch = state.batch.lock().unwrap();
        // Another folder may be open by now, or the app may have made one of these files itself.
        if batch.source != source {
            return Ok(Vec::new());
        }
        let now: HashSet<PathBuf> = known(&batch);
        let sizes = found.iter().map(|file| (file.path.clone(), file.size)).collect();
        let last = std::mem::replace(&mut batch.arriving, sizes);
        // Windows does not let anyone open a file that is still being copied.
        let whole = |file: &MediaFile| file.size > 0 && last.get(&file.path) == Some(&file.size) && fs::File::open(&file.path).is_ok();
        let ready: Vec<MediaFile> = found.into_iter().filter(|file| !now.contains(&file.path) && whole(file)).collect();
        Ok(ready.into_iter().map(|file| state.list(&mut batch, file, &output)).collect())
    })
    .await
}

/// Counts the photos and clips that `scan_folder` does not take.
#[tauri::command]
async fn other_files(source: PathBuf, output: PathBuf) -> Result<BTreeMap<String, usize>, String> {
    blocking(move || Ok(scan::others(&source, Some(&output)))).await
}

#[tauri::command]
async fn make_preview(app: tauri::AppHandle, id: u64) -> Result<Seen, String> {
    blocking(move || {
        let state = app.state::<App>();
        let file = state.file(id)?;
        let made = preview::start(&state.tools, &file, &state.cache.join(format!("work-{id}")))?;
        state.keep(id, &file, &made)
    })
    .await
}

/// The rest of the pictures of a clip, and what they say about it.
#[tauri::command]
async fn finish_preview(app: tauri::AppHandle, id: u64) -> Result<Seen, String> {
    blocking(move || {
        let made = app.state::<App>().whole_preview(id)?;
        Ok(Seen { info: made.info, thumb: jpeg_url(&made.thumb), whole: true })
    })
    .await
}

#[derive(Serialize)]
struct Shot {
    at: f64,
    url: String,
}

/// The pictures behind a thumbnail: the same ones that the AI gets.
#[tauri::command]
async fn frames(app: tauri::AppHandle, id: u64) -> Result<Vec<Shot>, String> {
    blocking(move || {
        let preview = app.state::<App>().whole_preview(id)?;
        Ok(preview.frames.iter().map(|frame| Shot { at: frame.at, url: jpeg_url(&frame.jpeg) }).collect())
    })
    .await
}

#[tauri::command]
async fn closeup(app: tauri::AppHandle, id: u64) -> Result<String, String> {
    blocking(move || {
        let state = app.state::<App>();
        let duration = state.batch.lock().unwrap().infos.get(&id).map_or(0.0, |(info, _)| info.duration);
        // The window can ask again before the first picture is ready, so each request has its own folder.
        let work = state.cache.join(format!("closeup-{id}-{:?}", std::thread::current().id()));
        preview::closeup(&state.tools, &state.file(id)?, duration, &work).map(|jpeg| jpeg_url(&jpeg))
    })
    .await
}

/// The frames of a clip and the places to cut it.
#[tauri::command]
async fn cuts(app: tauri::AppHandle, id: u64) -> Result<Cuts, String> {
    blocking(move || {
        let state = app.state::<App>();
        trim::cuts(&state.tools, &state.clip_file(id)?.path)
    })
    .await
}

#[tauri::command]
async fn playable(app: tauri::AppHandle, id: u64) -> Result<tauri::ipc::Response, String> {
    blocking(move || {
        let copy = app.state::<App>().playable(id)?;
        fs::read(copy).map(tauri::ipc::Response::new).map_err(|e| format!("Working folder: {e}"))
    })
    .await
}

/// What can be done to a clip while trimming.
#[derive(Clone, Copy, Deserialize)]
struct Changes {
    steady: bool,
    /// How far to turn the picture clockwise.
    degrees: f64,
    /// How many times longer each frame is shown.
    slower: u32,
}

/// Cuts a part out of a clip and adds it to the list as a separate file.
#[tauri::command]
async fn trim_clip(
    app: tauri::AppHandle,
    id: u64,
    start: f64,
    end: f64,
    changes: Changes,
    output: PathBuf,
    progress: Channel<f64>,
) -> Result<Item, String> {
    blocking(move || {
        let state = app.state::<App>();
        let report = state.watched(progress);
        let source = state.batch.lock().unwrap().source.clone();
        let file = state.clip_file(id)?;
        let Changes { steady, degrees, slower } = changes;
        let mut rel = if steady || degrees != 0.0 {
            let work = state.cache.join(format!("adjust-{id}"));
            fs::create_dir_all(&work).map_err(|e| format!("Working folder: {e}"))?;
            let rel = adjust::save(&state.tools, &file, &source, (start, end), &Adjust { steady, degrees, ..Default::default() }, &work, &report);
            let _ = fs::remove_dir_all(&work);
            rel?
        } else {
            trim::cut(&state.tools, &file, &source, (start, end), &report)?
        };
        if slower > 1 {
            let slowed = trim::slow(&state.tools, &file, &source, &rel, slower);
            let _ = fs::remove_file(source.join(&rel));
            rel = slowed?;
        }
        state.add(&source, rel, &output)
    })
    .await
}

/// Saves the frame at `at` seconds as a photo, turned like the clip in the window, and adds it to the list.
#[tauri::command]
async fn save_frame(app: tauri::AppHandle, id: u64, at: f64, degrees: f64, output: PathBuf) -> Result<Item, String> {
    blocking(move || {
        let state = app.state::<App>();
        let source = state.batch.lock().unwrap().source.clone();
        let work = state.cache.join(format!("frame-{id}"));
        fs::create_dir_all(&work).map_err(|e| format!("Working folder: {e}"))?;
        let rel = still::save(&state.tools, &state.clip_file(id)?, &source, at, degrees, &work);
        let _ = fs::remove_dir_all(&work);
        state.add(&source, rel?, &output)
    })
    .await
}

#[tauri::command]
async fn retouch_open(app: tauri::AppHandle, id: u64) -> Result<Shown, String> {
    blocking(move || {
        let state = app.state::<App>();
        let mut place = state.retouched.lock().unwrap();
        // The previous photo goes first: two large ones need a lot of memory.
        *place = None;
        let session = Session::open(&state.tools, &state.file(id)?, &state.cache.join(format!("retouch-{id}")))?;
        let shown = session.shown();
        *place = Some((id, session));
        Ok(shown)
    })
    .await
}

/// Pixels for the screen, as RGBA.
#[tauri::command]
async fn retouch_view(app: tauri::AppHandle, id: u64, part: Option<Rect>) -> Result<tauri::ipc::Response, String> {
    blocking(move || app.state::<App>().retouch(id, |session| Ok(tauri::ipc::Response::new(session.view(part))))).await
}

#[tauri::command]
async fn retouch_apply(app: tauri::AppHandle, id: u64, effect: Effect, area: Area) -> Result<Shown, String> {
    blocking(move || app.state::<App>().retouch(id, |session| session.apply(effect, &area))).await
}

#[tauri::command]
async fn retouch_dust(app: tauri::AppHandle, id: u64) -> Result<Vec<Spot>, String> {
    blocking(move || app.state::<App>().retouch(id, |session| Ok(session.dust()))).await
}

#[tauri::command]
async fn retouch_clean(app: tauri::AppHandle, id: u64, spots: Vec<Spot>) -> Result<Shown, String> {
    blocking(move || app.state::<App>().retouch(id, |session| session.clean(&spots))).await
}

#[tauri::command]
async fn retouch_straighten(app: tauri::AppHandle, id: u64, degrees: f64) -> Result<Shown, String> {
    blocking(move || app.state::<App>().retouch(id, |session| Ok(session.straighten(degrees)))).await
}

#[tauri::command]
async fn retouch_undo(app: tauri::AppHandle, id: u64) -> Result<Shown, String> {
    blocking(move || app.state::<App>().retouch(id, |session| Ok(session.undo()))).await
}

/// Saves the photo from the retouch window as a new file and adds it to the list.
#[tauri::command]
async fn retouch_save(app: tauri::AppHandle, id: u64, crop: Option<Rect>, output: PathBuf) -> Result<Item, String> {
    blocking(move || {
        let state = app.state::<App>();
        let source = state.batch.lock().unwrap().source.clone();
        let file = state.file(id)?;
        let rel = state.retouch(id, |session| session.save(&state.tools, &file, &source, crop))?;
        state.add(&source, rel, &output)
    })
    .await
}

/// Frees the memory, which can be hundreds of megabytes.
#[tauri::command]
async fn retouch_close(app: tauri::AppHandle, id: u64) -> Result<(), String> {
    blocking(move || {
        app.state::<App>().retouched.lock().unwrap().take_if(|(open, _)| *open == id);
        Ok(())
    })
    .await
}

#[derive(Serialize)]
struct OpenedClip {
    width: usize,
    height: usize,
    /// When each frame appears, and at the end when the last one disappears.
    frames: Vec<f64>,
}

#[tauri::command]
async fn clip_open(app: tauri::AppHandle, id: u64) -> Result<OpenedClip, String> {
    blocking(move || {
        let state = app.state::<App>();
        let clip = Clip::open(&state.tools, &state.clip_file(id)?.path)?;
        let opened = OpenedClip { width: clip.width, height: clip.height, frames: clip.times.clone() };
        *state.marked.lock().unwrap() = Some((id, clip, Vec::new()));
        Ok(opened)
    })
    .await
}

/// Where a marked place is in the clip. Each move turns a point of the marked frame into a point
/// of another one, starting with the frame number `first`.
#[derive(Serialize)]
struct Followed {
    first: usize,
    moves: Vec<[f64; 6]>,
}

/// Follows a place through the clip. `progress` gets numbers from 0 to 1.
#[tauri::command]
async fn clip_mark(
    app: tauri::AppHandle,
    id: u64,
    effect: Effect,
    frame: usize,
    place: Rect,
    progress: Channel<f64>,
) -> Result<Followed, String> {
    blocking(move || {
        let state = app.state::<App>();
        let report = state.watched(progress);
        let clip = state.clip(id, |clip, _| Ok(clip.clone()))?;
        let mark = clip.mark(&state.tools, effect, frame, place, &report)?;
        if state.stop.load(Ordering::Relaxed) {
            return Err("Stopped.".into());
        }
        let found = Followed { first: mark.track.first, moves: mark.track.moves.iter().map(|m| m.0).collect() };
        state.clip(id, |_, marks| {
            marks.push(vec![mark]);
            Ok(found)
        })
    })
    .await
}

/// Looks for spots left by dust on the sensor.
#[tauri::command]
async fn clip_dust(app: tauri::AppHandle, id: u64, progress: Channel<f64>) -> Result<Vec<Spot>, String> {
    blocking(move || {
        let state = app.state::<App>();
        let report = state.watched(progress);
        state.clip(id, |clip, _| Ok(clip.clone()))?.dust(&state.tools, &report)
    })
    .await
}

/// Marks spots of dust to remove in the whole clip.
#[tauri::command]
async fn clip_clean(app: tauri::AppHandle, id: u64, spots: Vec<Spot>, progress: Channel<f64>) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<App>();
        let report = state.watched(progress);
        let found = state.clip(id, |clip, _| Ok(clip.clone()))?.clean(&state.tools, &spots, &report)?;
        state.clip(id, |_, marks| {
            marks.push(found);
            Ok(())
        })
    })
    .await
}

/// Stops following a place, looking for dust, trimming, or saving a clip.
#[tauri::command]
fn clip_stop(state: State<'_, App>) {
    state.stop.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn clip_unmark(app: tauri::AppHandle, id: u64, index: usize) -> Result<(), String> {
    app.state::<App>().clip(id, |_, marks| {
        if index < marks.len() {
            marks.remove(index);
        }
        Ok(())
    })
}

/// The small copy of the clip with the marked places covered.
#[tauri::command]
async fn clip_draft(app: tauri::AppHandle, id: u64) -> Result<tauri::ipc::Response, String> {
    blocking(move || {
        let state = app.state::<App>();
        let (clip, marks) = state.clip(id, |clip, marks| Ok((clip.clone(), marks.concat())))?;
        let draft = state.cache.join(format!("draft-{id}.mp4"));
        clip.draft(&state.tools, &state.playable(id)?, &marks, &draft)?;
        let data = fs::read(&draft).map_err(|e| format!("Working folder: {e}"));
        let _ = fs::remove_file(&draft);
        data.map(tauri::ipc::Response::new)
    })
    .await
}

/// Saves the clip from the retouch window as a new file and adds it to the list.
#[tauri::command]
async fn clip_save(app: tauri::AppHandle, id: u64, output: PathBuf, progress: Channel<f64>) -> Result<Item, String> {
    blocking(move || {
        let state = app.state::<App>();
        let report = state.watched(progress);
        let source = state.batch.lock().unwrap().source.clone();
        let (clip, marks) = state.clip(id, |clip, marks| Ok((clip.clone(), std::mem::take(marks).concat())))?;
        let rel = clip.save(&state.tools, &state.clip_file(id)?, &source, &marks, &report)?;
        state.add(&source, rel, &output)
    })
    .await
}

#[tauri::command]
async fn clip_close(app: tauri::AppHandle, id: u64) -> Result<(), String> {
    let state = app.state::<App>();
    state.stop.store(true, Ordering::Relaxed);
    state.marked.lock().unwrap().take_if(|(open, ..)| *open == id);
    Ok(())
}

/// The AI chosen in the window. `model` is only for a local one.
#[derive(Deserialize)]
struct Chosen {
    maker: Maker,
    model: String,
}

impl Chosen {
    fn ready(&self) -> Result<Ai, AiError> {
        let key = match self.maker {
            Maker::Local => String::new(),
            maker => key::load(maker).ok_or(AiError { message: "Add an API key first.".into(), fatal: true, ..Default::default() })?,
        };
        Ai::new(self.maker, &key, &self.model)
    }
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn describe(
    app: tauri::AppHandle,
    id: u64,
    chosen: Chosen,
    quality: Quality,
    note: String,
    about: String,
    editorial: Option<Editorial>,
    many: bool,
) -> Result<Described, AiError> {
    let local = |message: String| AiError { message, ..Default::default() };
    let file = app.state::<App>().file(id).map_err(local)?;
    let ai = chosen.ready()?;
    let preview = blocking(move || app.state::<App>().whole_preview(id)).await.map_err(local)?;
    ai::describe(&ai, quality, &file, &preview, Notes { all: &note, file: &about }, editorial.as_ref(), many).await
}

/// A closer look for brands, only when the user asks for it.
#[tauri::command]
async fn check_brands(app: tauri::AppHandle, id: u64, chosen: Chosen, quality: Quality) -> Result<Checked, AiError> {
    let local = |message: String| AiError { message, ..Default::default() };
    let ai = chosen.ready()?;
    let file = app.state::<App>().file(id).map_err(local)?;
    let kind = file.kind;
    let (duration, pictures) = blocking(move || {
        let state = app.state::<App>();
        preview::details(&state.tools, &file, &state.cache.join(format!("details-{id}")))
    })
    .await
    .map_err(local)?;
    brands::check(&ai, quality, kind, duration, &pictures).await
}

/// Looks for the reasons for which agencies refuse files. The answer is kept with the preview.
#[tauri::command]
async fn check_file(app: tauri::AppHandle, id: u64, progress: Channel<f64>) -> Result<Vec<Problem>, String> {
    blocking(move || {
        let state = app.state::<App>();
        let made = state.whole_preview(id)?;
        let report = state.reported(progress);
        let found = check::check(&state.tools, &state.file(id)?, &made.info, &state.cache.join(format!("check-{id}")), &report)?;
        state.judge(id, made, found)
    })
    .await
}

/// The user says that the file is fine as it is.
#[tauri::command]
async fn accept_file(app: tauri::AppHandle, id: u64) -> Result<Vec<Problem>, String> {
    blocking(move || {
        let state = app.state::<App>();
        state.judge(id, state.whole_preview(id)?, Vec::new())
    })
    .await
}

/// Saves a new file without the chosen problems and adds it to the list.
#[tauri::command]
async fn repair_file(app: tauri::AppHandle, id: u64, problems: Vec<Problem>, output: PathBuf, progress: Channel<f64>) -> Result<Item, String> {
    blocking(move || {
        let state = app.state::<App>();
        let report = state.reported(progress);
        let source = state.batch.lock().unwrap().source.clone();
        let file = state.file(id)?;
        let file = if file.kind == Kind::Video { state.clip_file(id)? } else { file };
        let rel = check::repair(&state.tools, &file, &source, &problems, &state.cache.join(format!("repair-{id}")), &report)?;
        state.add(&source, rel, &output)
    })
    .await
}

/// Before a batch of checks or repairs, which `clip_stop` ends.
#[tauri::command]
fn begin(state: State<'_, App>) {
    state.stop.store(false, Ordering::Relaxed);
}

/// Checks the output folder and returns the files that are already in it.
#[tauri::command]
async fn prepare_save(app: tauri::AppHandle, ids: Vec<u64>, output: PathBuf, saving: Option<Saving>) -> Result<Vec<u64>, String> {
    blocking(move || {
        let state = app.state::<App>();
        // Copies without metadata keep the names and formats of the originals.
        let file = |id| saving.map_or_else(|| state.file(id), |saving| state.file_to_save(id, saving));
        let files = ids.iter().map(|&id| Ok((id, file(id)?))).collect::<Result<Vec<_>, String>>()?;
        let source = state.batch.lock().unwrap().source.clone();
        // H.264 needs more space than H.265, and a JPEG more than a HEIC.
        let size = |file: &MediaFile| if file.fix.is_some() { file.size * 4 } else { file.size };
        write::check_output(&source, &output, files.iter().map(|(_, f)| size(f)).sum())?;
        Ok(files.iter().filter(|(_, f)| output.join(&f.copy).exists()).map(|(id, _)| *id).collect())
    })
    .await
}

/// The texts the way they go to a file, with the place and date in front of the description.
fn tidy(entry: &Entry) -> Result<Metadata, String> {
    if entry.meta.description.trim().is_empty() {
        return Err("Not saved: the description is missing.".into());
    }
    let meta = Metadata { description: entry.full_description(), ..entry.meta.clone() }.cleaned();
    meta.problem().map_or(Ok(meta), |problem| Err(format!("Not saved: {problem}.")))
}

/// Writes the finished copy. The entry comes back tidied up, the way it is in the file.
#[tauri::command]
async fn save_file(app: tauri::AppHandle, id: u64, output: PathBuf, saving: Saving, entry: Entry) -> Result<Entry, String> {
    blocking(move || {
        let state = app.state::<App>();
        let meta = tidy(&entry)?;
        let file = state.file_to_save(id, saving)?;
        let copy = write::write(&state.tools, &file, &output, &meta)?;
        let description = entry.meta.clone().cleaned().description;
        let entry = Entry { meta: Metadata { description, ..meta }, ..entry };
        state.record(id, &entry, Some(&copy))?;
        Ok(entry)
    })
    .await
}

/// Keeps texts that are not saved to a file yet.
#[tauri::command]
async fn remember(app: tauri::AppHandle, id: u64, entry: Entry) -> Result<(), String> {
    blocking(move || app.state::<App>().record(id, &entry, None)).await
}

#[tauri::command]
async fn write_csv(app: tauri::AppHandle, output: PathBuf, agencies: Vec<Agency>) -> Result<(), String> {
    blocking(move || agency::write_csv(&output, &app.state::<App>().history.saved_in(&output)?, &agencies)).await
}

/// Writes only the CSV files, next to the originals and with their names.
#[tauri::command]
async fn write_csv_only(app: tauri::AppHandle, texts: Vec<(u64, Entry)>, agencies: Vec<Agency>) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<App>();
        let source = state.batch.lock().unwrap().source.clone();
        let entries = texts.into_iter().map(|(id, entry)| {
            let name = state.file(id)?.rel.to_string_lossy().into_owned();
            Ok(Entry { name, saved: None, meta: tidy(&entry)?, dateline: String::new(), ..entry })
        });
        agency::write_csv(&source, &entries.collect::<Result<Vec<_>, String>>()?, &agencies)
    })
    .await
}

/// Saves a copy with nothing but the picture and the sound.
#[tauri::command]
async fn clean_file(app: tauri::AppHandle, id: u64, output: PathBuf) -> Result<(), String> {
    blocking(move || {
        let state = app.state::<App>();
        write::clean(&state.tools, &state.file(id)?, &output).map(|_| ())
    })
    .await
}

#[derive(Serialize)]
struct PastFile {
    #[serde(flatten)]
    past: Past,
    thumb: String,
}

#[tauri::command]
async fn history(app: tauri::AppHandle, search: String, kind: Option<Kind>, limit: usize, offset: usize) -> Result<Vec<PastFile>, String> {
    blocking(move || {
        let page = app.state::<App>().history.page(&search, kind, limit, offset)?;
        Ok(page.into_iter().map(|past| PastFile { thumb: jpeg_url(&past.thumb), past }).collect())
    })
    .await
}

#[tauri::command]
async fn history_counts(app: tauri::AppHandle, search: String) -> Result<Counts, String> {
    blocking(move || app.state::<App>().history.counts(&search)).await
}

#[tauri::command]
async fn delete_past(app: tauri::AppHandle, ids: Vec<i64>) -> Result<(), String> {
    blocking(move || app.state::<App>().history.delete(&ids)).await
}

#[tauri::command]
async fn clear_history(app: tauri::AppHandle) -> Result<(), String> {
    blocking(move || app.state::<App>().history.clear()).await
}

/// Folders that the user has opened.
#[tauri::command]
async fn folders(app: tauri::AppHandle) -> Result<Vec<Folder>, String> {
    blocking(move || app.state::<App>().history.folders()).await
}

#[tauri::command]
async fn keep_folder(app: tauri::AppHandle, folder: Folder) -> Result<(), String> {
    blocking(move || app.state::<App>().history.keep_folder(&folder)).await
}

#[tauri::command]
fn copy_text(app: tauri::AppHandle, text: String) -> Result<(), String> {
    app.clipboard().write_text(text).map_err(|e| format!("Could not copy: {e}"))
}

#[derive(Serialize)]
struct Categories {
    adobe: &'static [&'static str],
    photo: &'static [&'static str],
    video: &'static [&'static str],
}

#[tauri::command]
fn categories() -> Categories {
    Categories {
        adobe: &agency::ADOBE,
        photo: agency::shutterstock(Kind::Photo),
        video: agency::shutterstock(Kind::Video),
    }
}

#[tauri::command]
async fn check_update() -> Result<Option<Newer>, String> {
    newer::newer(env!("CARGO_PKG_VERSION")).await
}

#[tauri::command]
async fn download_update(app: tauri::AppHandle, progress: Channel<f64>) -> Result<(), String> {
    // The window may already be gone.
    newer::download(&update_folder(&app)?, |part| drop(progress.send(part))).await.map(|_| ())
}

/// Starts the downloaded installer, which waits until the app closes and opens it again.
#[tauri::command]
fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    let installer = update_folder(&app)?.join(newer::INSTALLER);
    std::process::Command::new(installer).arg("/UPDATE").spawn().map_err(|e| format!("Could not start the installer: {e}"))?;
    app.exit(0);
    Ok(())
}

fn update_folder(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("update"))
}

#[tauri::command]
async fn has_key(maker: Maker) -> bool {
    key::load(maker).is_some()
}

#[tauri::command]
async fn save_key(maker: Maker, key: String) -> Result<(), AiError> {
    Ai::new(maker, &key, "")?.check().await?;
    key::store(maker, key.trim()).map_err(|message| AiError { message, fatal: true, ..Default::default() })
}

#[tauri::command]
async fn delete_key(maker: Maker) -> Result<(), String> {
    key::delete(maker)
}

/// Models in Ollama that can see pictures.
#[tauri::command]
async fn local_models() -> Result<Vec<String>, AiError> {
    ask::local_models().await
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Language {
    En,
    Pl,
}

/// Pages that the app opens in the browser.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Page {
    /// Where the key comes from, or the program for local models.
    Keys(Maker),
    /// Where files are uploaded.
    Upload(Agency),
    /// Where the agency describes its rules.
    Rules(Agency),
    /// Where people can support the app, by the language of the window.
    Donate(Language),
    /// How to get the latest version.
    Download,
    /// Where testers say how it went.
    Feedback,
}

#[tauri::command]
fn open_page(app: tauri::AppHandle, page: Page) -> Result<(), String> {
    let open = |address: &str| app.opener().open_url(address, None::<&str>).map_err(|e| e.to_string());
    let address = match page {
        // Both ways to pay open, each in its own tab.
        Page::Donate(language) => {
            open("https://github.com/sponsors/Ircys")?;
            match language {
                Language::En => "https://ko-fi.com/ircys",
                Language::Pl => "https://buycoffee.to/ircys",
            }
        }
        Page::Download => "https://github.com/Ircys/Kadrigo#download",
        Page::Feedback => "https://github.com/Ircys/Kadrigo/issues/new/choose",
        Page::Keys(maker) => match maker {
            Maker::Claude => "https://platform.claude.com/settings/keys",
            Maker::Gemini => "https://aistudio.google.com/apikey",
            Maker::OpenAi => "https://platform.openai.com/api-keys",
            Maker::Local => "https://ollama.com/download",
        },
        Page::Upload(agency) => match agency {
            Agency::Adobe => "https://contributor.stock.adobe.com/",
            Agency::Shutterstock => "https://submit.shutterstock.com/",
            Agency::IStock => "https://esp.gettyimages.com/",
            Agency::Pond5 => "https://www.pond5.com/index.php?page=my_uploads",
            Agency::Depositphotos => "https://depositphotos.com/contributors.html",
            Agency::Rf123 => "https://www.123rf.com/contributors/",
            Agency::Dreamstime => "https://www.dreamstime.com/",
            Agency::Vecteezy => "https://contributors.vecteezy.com/uploads",
            Agency::Magnific => "https://www.magnific.com/ai/contributors/web-upload-method",
            Agency::Alamy => "https://www.alamy.com/contributor/",
        },
        Page::Rules(agency) => match agency {
            Agency::Adobe => "https://helpx.adobe.com/stock/contributor/submit-your-content/submit-photos/photo-submission-overview.html",
            Agency::Shutterstock => "https://submit.shutterstock.com/help/en/articles/10594702-description-and-keyword-best-practices",
            Agency::IStock => "https://contributors.gettyimages.com/article/9146",
            Agency::Pond5 => "https://contributor.pond5.com/getting-started/preparing-your-files/",
            Agency::Depositphotos => "https://depositphotos.com/seller-price.html",
            Agency::Rf123 => "https://www.123rf.com/submit/photographersfaq.php",
            Agency::Dreamstime => "https://www.dreamstime.com/faq13-do-my-images-have-to-meet-certain-size-or-format-requirements",
            Agency::Vecteezy => "https://eezycontributors.zendesk.com/hc/en-us/articles/360032985951-Content-Guidelines",
            Agency::Magnific => "https://www.magnific.com/ai/contributors/content-submission-requirements",
            Agency::Alamy => "https://www.alamy.com/help/contributor-uploading",
        },
    };
    open(address)
}

#[tauri::command]
fn open_folder(app: tauri::AppHandle, path: PathBuf) -> Result<(), String> {
    if !Path::is_dir(&path) {
        return Err("This folder no longer exists.".into());
    }
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn folder_of(path: PathBuf) -> PathBuf {
    if path.is_file() { path.parent().map_or(path.clone(), Path::to_path_buf) } else { path }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            // The bundled tools sit next to the program.
            let exe = std::env::current_exe()?;
            let previews = app.path().app_local_data_dir()?.join("kept");
            let old = Kept::new(previews.clone());
            std::thread::spawn(move || old.tidy(MOST_PREVIEWS));
            // The installer of the last update. It cannot be removed while it still runs, so that waits for the next start.
            let _ = update_folder(app.handle()).map(fs::remove_dir_all);
            app.manage(App {
                tools: Tools::locate(exe.parent().unwrap_or(Path::new("."))),
                // Roaming, so that uninstalling the app does not take the history with it.
                history: History::open(&app.path().app_data_dir()?.join("history.db")),
                previews: Kept::new(previews),
                cache: app.path().app_local_data_dir()?.join("previews"),
                batch: Mutex::default(),
                retouched: Mutex::default(),
                marked: Mutex::default(),
                plain: Mutex::default(),
                stop: AtomicBool::new(false),
                next_id: AtomicU64::new(1),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan_folder, new_files, other_files, make_preview, finish_preview, frames, closeup, cuts, playable, trim_clip, save_frame, retouch_open, retouch_view, retouch_apply, retouch_dust, retouch_clean, retouch_straighten, retouch_undo,
            retouch_save, retouch_close, clip_open, clip_mark, clip_dust, clip_clean, clip_stop, clip_unmark, clip_draft, clip_save, clip_close, describe, check_brands, check_file, accept_file, repair_file, begin, prepare_save, save_file, remember, write_csv, write_csv_only, clean_file, history, history_counts, delete_past, clear_history, folders, keep_folder,
            copy_text, categories, check_update, download_update, install_update, has_key, save_key, delete_key, local_models, open_page, open_folder, folder_of
        ])
        .run(tauri::generate_context!())
        .expect("could not open the application window");
}
