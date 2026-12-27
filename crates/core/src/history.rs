//! Everything the app has ever described, kept in one SQLite file.
//!
//! The history fills the fields in when a folder is opened again, feeds the CSV
//! files and lets people copy a text by hand months later.

use crate::brands::Check;
use crate::meta::Metadata;
use crate::scan::Kind;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum License {
    #[default]
    Commercial,
    Editorial,
}

/// The texts of one file together with everything agencies ask for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    #[serde(default)]
    pub id: i64,
    /// Path relative to the folder with originals.
    #[serde(default)]
    pub name: String,
    #[serde(flatten)]
    pub meta: Metadata,
    /// Place and date in front of an editorial description, empty for commercial files.
    pub dateline: String,
    pub license: License,
    pub city: String,
    pub country: String,
    pub date: String,
    /// Adobe Stock category number.
    pub adobe: Option<u8>,
    pub shutterstock: Vec<String>,
    /// Brands and texts that the AI noticed in the picture.
    #[serde(default)]
    pub brands: Vec<String>,
    /// The AI noticed somebody who can be recognized.
    #[serde(default)]
    pub person: bool,
    /// Set after the closer look for brands.
    #[serde(default)]
    pub check: Option<Check>,
    /// Name of the file this one was cut out of, empty for files from the camera.
    #[serde(default)]
    pub origin: String,
    /// Seconds since 1970.
    #[serde(default)]
    pub updated: i64,
    /// The finished copy. `None` also when the texts changed after saving.
    #[serde(default)]
    pub saved: Option<PathBuf>,
}

impl Entry {
    /// Name of the finished copy, which can be shorter than the name of the original.
    pub fn file_name(&self) -> String {
        let copy = self.saved.as_ref().and_then(|copy| copy.file_name()).map(|name| name.to_string_lossy().into_owned());
        copy.unwrap_or_else(|| self.name.rsplit(['/', '\\']).next().unwrap_or(&self.name).to_string())
    }

    pub fn full_description(&self) -> String {
        format!("{}{}", self.dateline, self.meta.description)
    }
}

/// The original file an entry belongs to. Path and size together identify it.
pub struct Original<'a> {
    pub path: &'a Path,
    pub size: u64,
    pub name: &'a str,
    pub kind: Kind,
    pub thumb: &'a [u8],
}

/// A folder that the user has opened, with the settings and notes that belong to all of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub path: String,
    /// JSON that only the window reads.
    pub data: String,
    /// False after the user takes it off the list. The rest stays in case the folder comes back.
    pub shown: bool,
}

/// An entry on the history screen.
#[derive(Clone, Debug, Serialize)]
pub struct Past {
    #[serde(flatten)]
    pub entry: Entry,
    pub kind: Kind,
    /// The folder with originals that was open.
    pub folder: String,
    #[serde(skip)]
    pub thumb: Vec<u8>,
}

/// How many entries a search finds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Counts {
    pub photo: usize,
    pub video: usize,
}

const FOUND: &str = "title || description || keywords <> '' AND name || ' ' || title || ' ' || dateline || description || ' ' || keywords LIKE ?1 ESCAPE '\\'";

fn pattern(search: &str) -> String {
    format!("%{}%", search.trim().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

pub struct History(Mutex<Connection>);

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS entries (
    id INTEGER PRIMARY KEY,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    thumb BLOB NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    keywords TEXT NOT NULL,
    dateline TEXT NOT NULL,
    license TEXT NOT NULL,
    city TEXT NOT NULL,
    country TEXT NOT NULL,
    date TEXT NOT NULL,
    adobe INTEGER,
    shutterstock TEXT NOT NULL,
    updated INTEGER NOT NULL,
    copy TEXT,
    fresh INTEGER NOT NULL,
    UNIQUE (path, size)
);
CREATE INDEX IF NOT EXISTS entries_updated ON entries (updated DESC);
";

/// Each step takes the file one version up. Version 1 is `SCHEMA`.
/// Nothing reads `uploaded` any more.
const UPGRADES: [&str; 6] = [
    "ALTER TABLE entries ADD COLUMN brands TEXT NOT NULL DEFAULT ''",
    "ALTER TABLE entries ADD COLUMN checked TEXT",
    "ALTER TABLE entries ADD COLUMN origin TEXT NOT NULL DEFAULT ''",
    "ALTER TABLE entries ADD COLUMN person INTEGER NOT NULL DEFAULT 0",
    "ALTER TABLE entries ADD COLUMN uploaded TEXT NOT NULL DEFAULT '[]'",
    "CREATE TABLE folders (id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, data TEXT NOT NULL, shown INTEGER NOT NULL)",
];

const COLUMNS: &str = "id, name, title, description, keywords, dateline, license, city, country, date, adobe, \
                       shutterstock, brands, checked, origin, person, updated, copy, fresh";

impl History {
    /// A damaged file is set aside so that the app still starts.
    pub fn open(path: &Path) -> Self {
        let connect = || -> rusqlite::Result<Connection> {
            if let Some(folder) = path.parent() {
                let _ = std::fs::create_dir_all(folder);
            }
            let db = Connection::open(path)?;
            prepare(&db)?;
            Ok(db)
        };
        let db = connect().or_else(|_| {
            let _ = std::fs::rename(path, path.with_extension("damaged.db"));
            connect()
        });
        let db = db.unwrap_or_else(|_| {
            let db = Connection::open_in_memory().expect("SQLite in memory");
            prepare(&db).expect("history schema");
            db
        });
        Self(Mutex::new(db))
    }

    fn db(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Adds or replaces the texts of a file. `copy` is the finished file, if it was just saved.
    pub fn record(&self, original: &Original, entry: &Entry, copy: Option<&Path>) -> Result<(), String> {
        let db = self.db();
        // The copy may have replaced one made from another original.
        let replaced = db.execute(
            "UPDATE entries SET copy = NULL, fresh = 0 WHERE copy = ?1 AND NOT (path = ?2 AND size = ?3)",
            params![copy.map(Path::to_string_lossy), original.path.to_string_lossy(), original.size as i64],
        );
        replaced
            .and_then(|_| db.execute(
                "INSERT INTO entries (path, size, name, kind, thumb, title, description, keywords, dateline, license,
                                      city, country, date, adobe, shutterstock, updated, copy, fresh, brands, checked, origin, person)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?17 IS NOT NULL, ?18, ?19, ?20, ?21)
                 ON CONFLICT (path, size) DO UPDATE SET
                     name = excluded.name, thumb = excluded.thumb, title = excluded.title,
                     description = excluded.description, keywords = excluded.keywords, dateline = excluded.dateline,
                     license = excluded.license, city = excluded.city, country = excluded.country,
                     date = excluded.date, adobe = excluded.adobe, shutterstock = excluded.shutterstock,
                     brands = excluded.brands, checked = excluded.checked, origin = excluded.origin, person = excluded.person,
                     updated = excluded.updated, copy = coalesce(excluded.copy, copy),
                     fresh = excluded.fresh OR (fresh AND title = excluded.title AND keywords = excluded.keywords
                         AND dateline || description = excluded.dateline || excluded.description
                         AND license = excluded.license AND adobe IS excluded.adobe
                         AND shutterstock = excluded.shutterstock)",
                params![
                    original.path.to_string_lossy(),
                    original.size as i64,
                    original.name,
                    kind_name(original.kind),
                    original.thumb,
                    entry.meta.title,
                    entry.meta.description,
                    entry.meta.keywords.join(", "),
                    entry.dateline,
                    if entry.license == License::Editorial { "editorial" } else { "commercial" },
                    entry.city,
                    entry.country,
                    entry.date,
                    entry.adobe,
                    entry.shutterstock.join(","),
                    now(),
                    copy.map(Path::to_string_lossy),
                    entry.brands.join("\n"),
                    entry.check.as_ref().and_then(|check| serde_json::to_string(check).ok()),
                    entry.origin,
                    entry.person,
                ],
            ))
            .map(|_| ())
            .map_err(|e| format!("Could not update the history: {e}"))
    }

    pub fn find(&self, path: &Path, size: u64) -> Option<Entry> {
        self.db()
            .query_row(
                &format!("SELECT {COLUMNS} FROM entries WHERE path = ?1 AND size = ?2"),
                params![path.to_string_lossy(), size as i64],
                read,
            )
            .optional()
            .ok()?
    }

    /// Newest first, with thumbnails. `search` looks in names and texts.
    pub fn page(&self, search: &str, kind: Option<Kind>, limit: usize, offset: usize) -> Result<Vec<Past>, String> {
        let list = || {
            let db = self.db();
            let mut query = db.prepare(&format!(
                "SELECT {COLUMNS}, thumb, kind, path FROM entries WHERE {FOUND} AND (?4 IS NULL OR kind = ?4)
                 ORDER BY updated DESC, id DESC LIMIT ?2 OFFSET ?3"
            ))?;
            let rows = query.query_map(params![pattern(search), limit as i64, offset as i64, kind.map(kind_name)], |row| {
                let entry = read(row)?;
                let path: String = row.get("path")?;
                let folder = path.strip_suffix(&entry.name).unwrap_or_default();
                // The root of a disk keeps its slash.
                let folder = if folder.len() > 3 { folder.trim_end_matches(['/', '\\']) } else { folder }.to_string();
                let kind = if row.get::<_, String>("kind")? == "photo" { Kind::Photo } else { Kind::Video };
                Ok(Past { entry, kind, folder, thumb: row.get("thumb")? })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        };
        list().map_err(|e| format!("Could not read the history: {e}"))
    }

    pub fn counts(&self, search: &str) -> Result<Counts, String> {
        let count = |kind| self.db().query_row(&format!("SELECT count(*) FROM entries WHERE {FOUND} AND kind = ?2"), params![pattern(search), kind_name(kind)], |row| row.get::<_, i64>(0));
        let both = count(Kind::Photo).and_then(|photo| Ok(Counts { photo: photo as usize, video: count(Kind::Video)? as usize }));
        both.map_err(|e| format!("Could not read the history: {e}"))
    }

    /// All of them or none.
    pub fn delete(&self, ids: &[i64]) -> Result<(), String> {
        let mut db = self.db();
        let mut work = || {
            let all = db.transaction()?;
            for id in ids {
                all.execute("DELETE FROM entries WHERE id = ?1", [id])?;
            }
            all.commit()
        };
        work().map_err(|e: rusqlite::Error| format!("Could not update the history: {e}"))
    }

    /// The list of folders stays.
    pub fn clear(&self) -> Result<(), String> {
        self.db().execute("DELETE FROM entries", []).map(|_| ()).map_err(|e| format!("Could not update the history: {e}"))
    }

    /// Newest first.
    pub fn folders(&self) -> Result<Vec<Folder>, String> {
        let list = || {
            let db = self.db();
            let mut query = db.prepare("SELECT path, data, shown FROM folders ORDER BY id DESC")?;
            let rows = query.query_map([], |row| Ok(Folder { path: row.get(0)?, data: row.get(1)?, shown: row.get(2)? }))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        };
        list().map_err(|e| format!("Could not read the history: {e}"))
    }

    /// Adds a folder or changes it, without moving it on the list.
    pub fn keep_folder(&self, folder: &Folder) -> Result<(), String> {
        let kept = self.db().execute(
            "INSERT INTO folders (path, data, shown) VALUES (?1, ?2, ?3)
             ON CONFLICT (path) DO UPDATE SET data = excluded.data, shown = excluded.shown",
            params![folder.path, folder.data, folder.shown],
        );
        kept.map(|_| ()).map_err(|e| format!("Could not update the history: {e}"))
    }

    /// Entries whose finished copy is still in `output`, sorted by name. `saved` holds the copy even if the texts changed later.
    pub fn saved_in(&self, output: &Path) -> Result<Vec<Entry>, String> {
        let list = || {
            let db = self.db();
            let mut query = db.prepare(&format!("SELECT {COLUMNS} FROM entries WHERE copy IS NOT NULL ORDER BY name"))?;
            let rows = query.query_map([], |row| Ok((read(row)?, PathBuf::from(row.get::<_, String>("copy")?))))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        };
        let all = list().map_err(|e| format!("Could not read the history: {e}"))?;
        Ok(all.into_iter()
            .filter(|(_, copy)| copy.starts_with(output) && copy.is_file())
            .map(|(entry, copy)| Entry { saved: Some(copy), ..entry })
            .collect())
    }
}

fn prepare(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(SCHEMA)?;
    let version: usize = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (done, step) in UPGRADES.iter().enumerate().skip(version.saturating_sub(1)) {
        db.execute_batch(&format!("BEGIN; {step}; PRAGMA user_version = {}; COMMIT;", done + 2))?;
    }
    Ok(())
}

fn read(row: &Row) -> rusqlite::Result<Entry> {
    let list = |text: String| -> Vec<String> {
        text.split(',').map(str::trim).filter(|word| !word.is_empty()).map(String::from).collect()
    };
    let copy: Option<String> = row.get("copy")?;
    let check: Option<String> = row.get("checked")?;
    let fresh: bool = row.get("fresh")?;
    Ok(Entry {
        id: row.get("id")?,
        name: row.get("name")?,
        meta: Metadata {
            title: row.get("title")?,
            description: row.get("description")?,
            keywords: list(row.get("keywords")?),
        },
        dateline: row.get("dateline")?,
        license: if row.get::<_, String>("license")? == "editorial" { License::Editorial } else { License::Commercial },
        city: row.get("city")?,
        country: row.get("country")?,
        date: row.get("date")?,
        adobe: row.get("adobe")?,
        shutterstock: list(row.get("shutterstock")?),
        brands: row.get::<_, String>("brands")?.lines().map(String::from).collect(),
        person: row.get("person")?,
        check: check.and_then(|text| serde_json::from_str(&text).ok()),
        origin: row.get("origin")?,
        updated: row.get("updated")?,
        saved: copy.filter(|_| fresh).map(PathBuf::from),
    })
}

fn kind_name(kind: Kind) -> &'static str {
    if kind == Kind::Photo { "photo" } else { "video" }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn original<'a>(path: &'a Path, name: &'a str) -> Original<'a> {
        Original { path, size: 10, name, kind: Kind::Photo, thumb: b"jpeg" }
    }

    fn entry(title: &str) -> Entry {
        let keywords = vec!["sea".into(), "blue sky".into()];
        let meta = Metadata { title: title.into(), description: "100% calm sea.".into(), keywords };
        let shutterstock = vec!["Nature".into(), "Parks/Outdoor".into()];
        Entry { meta, adobe: Some(11), shutterstock, brands: vec!["Logo, on a cup".into()], check: Some(Check { clean: Some((2.5, 9.0)) }), origin: "Long, clip.mp4".into(), person: true, ..Entry::default() }
    }

    #[test]
    fn remembers_edits_and_finished_copies() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("deep/history.db");
        let (source, output) = (Path::new("/in/Żuk.jpg"), dir.path().join("out"));
        std::fs::create_dir(&output).unwrap();
        let copy = output.join("Żuk.jpg");
        std::fs::write(&copy, "x").unwrap();

        let history = History::open(&file);
        history.record(&original(source, "Żuk.jpg"), &entry("First"), None).unwrap();
        history.record(&original(source, "Żuk.jpg"), &entry("Second"), Some(&copy)).unwrap();
        drop(history);

        let history = History::open(&file);
        let found = history.find(source, 10).unwrap();
        assert_eq!((found.meta.clone(), found.adobe, &found.shutterstock), (entry("Second").meta, Some(11), &entry("").shutterstock));
        assert_eq!((found.brands, found.check, found.origin, found.person), (entry("").brands, entry("").check, entry("").origin, true));
        assert_eq!(found.saved.as_deref(), Some(copy.as_path()));
        assert!(history.find(source, 11).is_none(), "another size means another file");
        assert_eq!(history.saved_in(&output).unwrap().len(), 1);
        assert!(history.saved_in(Path::new("/elsewhere")).unwrap().is_empty());

        let checked = Entry { brands: vec![], ..entry("Second") };
        history.record(&original(source, "Żuk.jpg"), &checked, None).unwrap();
        assert!(history.find(source, 10).unwrap().saved.is_some(), "brands are not in the copy");
        history.record(&original(source, "Żuk.jpg"), &entry("Third"), None).unwrap();
        assert_eq!(history.find(source, 10).unwrap().saved, None, "edited after saving");
        assert_eq!(history.saved_in(&output).unwrap()[0].meta.title, "Third");

        let other = Path::new("/in/other/Żuk.jpg");
        history.record(&original(other, "other/Żuk.jpg"), &entry("Fourth"), Some(&copy)).unwrap();
        let saved = history.saved_in(&output).unwrap();
        assert_eq!((saved.len(), saved[0].meta.title.as_str()), (1, "Fourth"), "one row for one copy");
        std::fs::remove_file(&copy).unwrap();
        assert!(history.saved_in(&output).unwrap().is_empty());
    }

    #[test]
    fn folders_keep_their_place_and_data() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.db");
        let folder = |path: &str, data: &str, shown| Folder { path: path.into(), data: data.into(), shown };
        let history = History::open(&file);
        history.keep_folder(&folder("D:\\Łeba", "{}", true)).unwrap();
        history.keep_folder(&folder("D:\\Tatry", "{}", true)).unwrap();
        history.keep_folder(&folder("D:\\Łeba", r#"{"note":"drone"}"#, false)).unwrap();
        drop(history);
        let found = History::open(&file).folders().unwrap();
        assert_eq!(found, [folder("D:\\Tatry", "{}", true), folder("D:\\Łeba", r#"{"note":"drone"}"#, false)]);
    }

    #[test]
    fn searches_pages_and_deletes() {
        let dir = tempfile::tempdir().unwrap();
        let history = History::open(&dir.path().join("history.db"));
        for i in 0..5 {
            let name = format!("{i}.jpg");
            history.record(&original(Path::new(&name), &name), &entry(&format!("Title {i}")), None).unwrap();
        }
        let page = history.page("", None, 2, 2).unwrap();
        assert_eq!(page.iter().map(|past| past.entry.name.as_str()).collect::<Vec<_>>(), ["2.jpg", "1.jpg"]);
        assert_eq!(page[0].thumb, b"jpeg");
        assert_eq!(history.page("title 3", None, 9, 0).unwrap().len(), 1);
        assert_eq!(history.page("100%", None, 9, 0).unwrap().len(), 5);
        assert_eq!(history.page("1%calm", None, 9, 0).unwrap().len(), 0);
        history.delete(&[page[0].entry.id, page[1].entry.id]).unwrap();
        assert_eq!(history.page("", None, 9, 0).unwrap().len(), 3);
        let counts = history.counts("").unwrap();
        assert_eq!(counts.photo + counts.video, 3);
        assert_eq!(history.page("", Some(Kind::Photo), 9, 0).unwrap().len(), counts.photo);
        assert_eq!(history.page("", Some(Kind::Video), 9, 0).unwrap().len(), counts.video);
        history.clear().unwrap();
        assert_eq!(history.counts("").unwrap(), Counts::default());
    }

    #[test]
    fn history_from_version_0_3_0_still_opens() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.db");
        let old = Connection::open(&file).unwrap();
        old.execute_batch(SCHEMA).unwrap();
        old.execute_batch(
            "PRAGMA user_version = 1;
             INSERT INTO entries (path, size, name, kind, thumb, title, description, keywords, dateline, license, city,
                                  country, date, shutterstock, updated, fresh)
             VALUES ('/in/a.jpg', 10, 'a.jpg', 'photo', x'00', 'Old', 'Text.', 'sea', '', 'commercial', '', '', '', '', 1, 0)",
        )
        .unwrap();
        drop(old);
        for _ in 0..2 {
            let found = History::open(&file).find(Path::new("/in/a.jpg"), 10).unwrap();
            assert_eq!((found.meta.title.as_str(), found.brands.len()), ("Old", 0));
        }
        assert!(!dir.path().join("history.damaged.db").exists());
    }

    #[test]
    fn damaged_file_does_not_stop_the_app() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("history.db");
        std::fs::write(&file, "this is not a database, just some text that is long enough").unwrap();
        let history = History::open(&file);
        history.record(&original(Path::new("a"), "a"), &entry("A"), None).unwrap();
        assert!(dir.path().join("history.damaged.db").exists());
    }
}
