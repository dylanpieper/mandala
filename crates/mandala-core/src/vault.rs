//! The vault: an Obsidian vault on disk, edited in place.

use crate::clock::{Clock, Grain};
use crate::fsx::{rel_of, write_atomic};
use crate::lifespan::{place_of, Place};
use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Mandala's folder inside the vault. Obsidian hides folders that start with a dot.
pub const DOT: &str = ".mandala";

/// A stone folder renamed: its new name, and each note's path before and after.
#[derive(Debug, Serialize)]
pub struct FolderRenamed {
    pub name: String,
    pub moved: Vec<(String, String)>,
}

pub struct Vault {
    root: PathBuf,
    /// Outside iCloud (Application Support): what must not sync, such as the
    /// last-seen copy of each note used as the base for merges.
    state: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
pub struct Note {
    pub rel: String,
    pub title: String,
    pub place: Place,
    /// For stone, from `created.json` once `date_notes` has run; else the file's own time.
    pub created: DateTime<Utc>,
    pub updated: DateTime<Utc>,
}

impl Vault {
    pub fn open(root: impl Into<PathBuf>, state: impl Into<PathBuf>) -> Result<Vault> {
        let root = root.into();
        let state = state.into();
        if !root.is_dir() {
            bail!("{} is not a folder", root.display());
        }
        fs::create_dir_all(&state)?;
        Ok(Vault { root, state })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn state_dir(&self) -> &Path {
        &self.state
    }

    pub(crate) fn dot(&self) -> PathBuf {
        self.root.join(DOT)
    }

    /// The absolute path of a note, refusing anything that leaves the vault.
    pub fn path(&self, rel: &str) -> Result<PathBuf> {
        let p = Path::new(rel);
        if rel.is_empty() || p.is_absolute() || p.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            bail!("not a path inside the vault: {rel}");
        }
        Ok(self.root.join(p))
    }

    pub fn is_arranged(&self) -> bool {
        self.root.join("stone").is_dir() && self.root.join("sand").is_dir()
    }

    pub fn clock_path(&self) -> PathBuf {
        self.dot().join("life.json")
    }

    pub fn load_clock(&self) -> Result<Clock> {
        Clock::load(&self.clock_path())
    }

    pub fn save_clock(&self, clock: &Clock) -> Result<()> {
        clock.save(&self.clock_path())
    }

    /// The folders directly inside `stone/`, sorted, empty ones included, so
    /// a folder stays a place to move notes into after its last note leaves.
    pub fn stone_folders(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        let Ok(entries) = fs::read_dir(self.root.join("stone")) else { return Ok(out) };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type()?.is_dir() && !name.starts_with('.') {
                out.push(name);
            }
        }
        out.sort();
        Ok(out)
    }

    /// Make an empty folder in `stone/` and give back its name. A name with a
    /// slash, a leading dot, or that is taken (in any case) is refused, each
    /// with a short reason the window shows as it is.
    pub fn new_folder(&self, name: &str) -> Result<String> {
        let (name, path) = self.free_folder_name(name, None)?;
        fs::create_dir_all(self.root.join("stone"))?;
        match fs::create_dir(&path) {
            Ok(()) => {
                self.reorder_folder(None, Some(name))?;
                Ok(name.to_string())
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => bail!("There is already something named {name}."),
            Err(_) => bail!("That folder could not be made."),
        }
    }

    /// A name a stone folder may take, trimmed, and where it would be. `except`
    /// is the folder being renamed: it may keep its own name in another case.
    fn free_folder_name<'a>(&self, name: &'a str, except: Option<&str>) -> Result<(&'a str, PathBuf)> {
        let name = name.trim();
        if name.is_empty() {
            bail!("A folder needs a name.");
        }
        if name.contains(['/', '\\']) || name.starts_with('.') {
            bail!("A folder name can't have a slash or start with a dot.");
        }
        if name.chars().any(char::is_control) {
            bail!("A folder name can't hold a control character.");
        }
        if name.len() > 255 {
            bail!("That name is too long.");
        }
        let lower = name.to_lowercase();
        let own = except.is_some_and(|e| e.to_lowercase() == lower);
        if !own && self.stone_folders()?.iter().any(|f| f.to_lowercase() == lower) {
            bail!("There is already a folder named {name}.");
        }
        let path = self.path(&format!("stone/{name}"))?;
        // The disk answers for what the list cannot: a file of that name, or
        // the same name with its accents stored another way.
        if !own && path.exists() {
            bail!("There is already something named {name}.");
        }
        Ok((name, path))
    }

    /// Rename a folder in `stone/`. Each note in it keeps its place in the
    /// order, its carving and Mandala's last-seen copy, under its new path.
    pub fn rename_folder(&self, from: &str, to: &str) -> Result<FolderRenamed> {
        if !self.stone_folders()?.iter().any(|f| f == from) {
            bail!("There is no folder named {from}.");
        }
        if to.trim() == from {
            return Ok(FolderRenamed { name: from.to_string(), moved: Vec::new() });
        }
        let (name, to_path) = self.free_folder_name(to, Some(from))?;
        let from_path = self.path(&format!("stone/{from}"))?;
        let old = format!("stone/{from}/");
        let new = format!("stone/{name}/");
        let inside: Vec<String> = self.notes()?.into_iter().map(|n| n.rel).filter(|r| r.starts_with(&old)).collect();
        let done = if name.eq_ignore_ascii_case(from) {
            // Only the case changes: through a passing name, so a disk that ignores case takes it.
            let passing = from_path.with_extension("renaming");
            fs::rename(&from_path, &passing).and_then(|()| fs::rename(&passing, &to_path))
        } else {
            fs::rename(&from_path, &to_path)
        };
        if done.is_err() {
            bail!("That folder could not be renamed.");
        }
        self.reorder_folder(Some(from), Some(name))?;
        let mut moved = Vec::new();
        for rel in inside {
            let to = format!("{new}{}", &rel[old.len()..]);
            self.reorder_moved(&rel, &to)?;
            self.carry_carving(&rel, &to)?;
            self.remember(&to, &self.read(&to)?)?;
            moved.push((rel, to));
        }
        Ok(FolderRenamed { name: name.to_string(), moved })
    }

    /// The folders in `stone/` that hold nothing, sorted. Finder's `.DS_Store`
    /// does not count; anything else does, an iCloud placeholder too.
    pub fn empty_stone_folders(&self) -> Result<Vec<String>> {
        let mut out = Vec::new();
        for name in self.stone_folders()? {
            if is_empty_folder(&self.root.join("stone").join(&name))? {
                out.push(name);
            }
        }
        Ok(out)
    }

    /// Take away an empty folder in `stone/`. A folder with anything in it
    /// stays, so no note is ever lost this way.
    pub fn remove_folder(&self, name: &str) -> Result<()> {
        if !self.stone_folders()?.iter().any(|f| f == name) {
            bail!("There is no folder named {name}.");
        }
        let path = self.path(&format!("stone/{name}"))?;
        if !is_empty_folder(&path)? {
            bail!("Only an empty folder can be removed.");
        }
        let litter = path.join(".DS_Store");
        if litter.exists() {
            fs::remove_file(&litter)?;
        }
        // `remove_dir` refuses a folder that is not empty, so a note that
        // arrived since the check above stays where it is.
        match fs::remove_dir(&path) {
            Ok(()) => self.reorder_folder(Some(name), None),
            Err(e) if e.kind() == std::io::ErrorKind::DirectoryNotEmpty => bail!("Only an empty folder can be removed."),
            Err(_) => bail!("That folder could not be removed."),
        }
    }

    /// Every markdown note, skipping dot folders (`.obsidian`, `.mandala`, iCloud placeholders).
    pub fn notes(&self) -> Result<Vec<Note>> {
        let mut notes = Vec::new();
        let walker = walkdir::WalkDir::new(&self.root)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'));
        for entry in walker {
            let entry = entry?;
            if !entry.file_type().is_file() || entry.path().extension().is_none_or(|e| e != "md") {
                continue;
            }
            let rel = rel_of(&self.root, entry.path()).context("note outside vault")?;
            let meta = entry.metadata()?;
            let updated = meta.modified()?.into();
            let created = created_estimate(&meta, Utc::now());
            notes.push(Note { title: title_of(&rel), place: place_of(&rel), created, updated, rel });
        }
        notes.sort_by(|a, b| a.rel.cmp(&b.rel));
        Ok(notes)
    }

    pub fn read(&self, rel: &str) -> Result<String> {
        let p = self.path(rel)?;
        fs::read_to_string(&p).with_context(|| format!("reading {rel}"))
    }

    pub fn write(&self, rel: &str, text: &str) -> Result<()> {
        write_atomic(&self.path(rel)?, text.as_bytes())?;
        self.remember(rel, text)
    }

    /// Reconcile and save: call whenever the watcher says the vault changed.
    /// Saves only when something changed, so a refresh never wakes the
    /// watcher by itself (that loop froze the window).
    pub fn refresh(&self, now: DateTime<Utc>) -> Result<Clock> {
        let before = self.load_clock()?;
        let mut clock = before.clone();
        self.reconcile(&mut clock, now)?;
        if clock != before {
            self.save_clock(&clock)?;
        }
        Ok(clock)
    }

    /// Bring the clock up to date with the sand on disk: new notes get a
    /// "created" time, moved notes keep theirs (followed by inode), and notes
    /// that are gone are forgotten.
    pub fn reconcile(&self, clock: &mut Clock, now: DateTime<Utc>) -> Result<()> {
        let old = std::mem::take(&mut clock.grains);
        let by_ino: HashMap<u64, &Grain> = old.values().filter_map(|g| g.ino.map(|i| (i, g))).collect();
        for note in self.notes()? {
            let Place::Sand(life) = note.place else { continue };
            let path = self.path(&note.rel)?;
            let meta = fs::metadata(&path)?;
            let ino = inode(&path);
            let mut grain = match (old.get(&note.rel), ino.and_then(|i| by_ino.get(&i))) {
                (Some(g), _) if g.life == life => g.clone(),
                (Some(g), _) => g.relife(life),
                (None, Some(g)) => g.relife(life),
                // A sync copy of sand keeps its note's clock: no extra life.
                (None, None) => match self.copy_of(&note.rel)?.and_then(|o| old.get(&o)) {
                    Some(g) => g.relife(life),
                    None => Grain::new(life, created_estimate(&meta, now), clock.visit, ino),
                },
            };
            grain.ino = ino;
            clock.grains.insert(note.rel, grain);
        }
        Ok(())
    }
}

pub fn title_of(rel: &str) -> String {
    let name = rel.rsplit('/').next().unwrap_or(rel);
    name.strip_suffix(".md").unwrap_or(name).to_string()
}

/// A folder with nothing in it but Finder's `.DS_Store`.
fn is_empty_folder(path: &Path) -> Result<bool> {
    for entry in fs::read_dir(path)? {
        if entry?.file_name() != ".DS_Store" {
            return Ok(false);
        }
    }
    Ok(true)
}

/// When a note was created, as best the file can say. iCloud may set the
/// creation time to when it downloaded the file, so the earliest of creation
/// and modification wins.
pub(crate) fn created_estimate(meta: &fs::Metadata, now: DateTime<Utc>) -> DateTime<Utc> {
    let mut t = now;
    if let Ok(c) = meta.created() {
        t = t.min(c.into());
    }
    if let Ok(m) = meta.modified() {
        t = t.min(m.into());
    }
    t
}

/// The file's identity on its disk, which stays the same when it is renamed
/// or moved on that disk: the inode on a Mac, the file index on Windows.
#[cfg(unix)]
pub(crate) fn inode(path: &Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).ok().map(|m| m.ino())
}

#[cfg(windows)]
pub(crate) fn inode(path: &Path) -> Option<u64> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION};
    let file = fs::File::open(path).ok()?;
    // SAFETY: the handle is open for the call, and `info` is plain data.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) };
    (ok != 0).then(|| (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow))
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn inode(_path: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use chrono::TimeZone;

    pub struct Fixture {
        pub vault: Vault,
        _dirs: (tempfile::TempDir, tempfile::TempDir),
    }

    /// An arranged vault in a temp folder, with a separate state folder.
    pub fn arranged() -> Fixture {
        let root = tempfile::tempdir().unwrap();
        let state = tempfile::tempdir().unwrap();
        for d in ["stone", "sand/breath", "sand/sun", "sand/moon/quarter", "sand/moon/half", "sand/moon/full"] {
            fs::create_dir_all(root.path().join(d)).unwrap();
        }
        let vault = Vault::open(root.path(), state.path()).unwrap();
        Fixture { vault, _dirs: (root, state) }
    }

    pub fn put(v: &Vault, rel: &str, text: &str) {
        let p = v.path(rel).unwrap();
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    /// A moment far in the future, so files written now count as written before it.
    pub fn later(days: i64) -> DateTime<Utc> {
        Utc::now() + chrono::Duration::days(days)
    }

    pub fn at(y: i32, m: u32, d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;
    use crate::lifespan::Life;

    #[test]
    fn refuses_paths_that_leave_the_vault() {
        let f = arranged();
        assert!(f.vault.path("../x.md").is_err());
        assert!(f.vault.path("/etc/passwd").is_err());
        assert!(f.vault.path("stone/../../x.md").is_err());
        assert!(f.vault.path("").is_err());
        assert!(f.vault.path("stone/x.md").is_ok());
    }

    #[test]
    fn lists_notes_but_not_dot_folders() {
        let f = arranged();
        put(&f.vault, "stone/a.md", "a");
        put(&f.vault, "sand/sun/b.md", "b");
        put(&f.vault, ".obsidian/x.md", "x");
        put(&f.vault, ".mandala/settling/1/c.md", "c");
        put(&f.vault, "stone/.c.md.icloud", "");
        let rels: Vec<_> = f.vault.notes().unwrap().into_iter().map(|n| n.rel).collect();
        assert_eq!(rels, vec!["sand/sun/b.md", "stone/a.md"]);
    }

    #[test]
    fn reconcile_starts_clocks_and_forgets_the_gone() {
        let f = arranged();
        put(&f.vault, "sand/sun/a.md", "a");
        put(&f.vault, "stone/k.md", "k");
        let mut clock = Clock::default();
        f.vault.reconcile(&mut clock, later(1)).unwrap();
        assert_eq!(clock.grains.len(), 1);
        let g = &clock.grains["sand/sun/a.md"];
        assert_eq!(g.life, Life::Sun);
        assert!(g.created <= Utc::now());

        fs::remove_file(f.vault.path("sand/sun/a.md").unwrap()).unwrap();
        f.vault.reconcile(&mut clock, later(1)).unwrap();
        assert!(clock.grains.is_empty());
    }

    #[test]
    fn stone_folders_include_empty_ones() {
        let f = arranged();
        put(&f.vault, "stone/life/a.md", "a");
        fs::create_dir_all(f.vault.root().join("stone/prompts")).unwrap();
        fs::create_dir_all(f.vault.root().join("stone/.hidden")).unwrap();
        put(&f.vault, "stone/loose.md", "l");
        assert_eq!(f.vault.stone_folders().unwrap(), vec!["life", "prompts"]);
    }

    #[test]
    fn new_folder_makes_an_empty_stone_folder() {
        let f = arranged();
        assert_eq!(f.vault.new_folder("  prompts ").unwrap(), "prompts");
        assert!(f.vault.root().join("stone/prompts").is_dir());
        assert_eq!(f.vault.stone_folders().unwrap(), vec!["prompts"]);
    }

    #[test]
    fn new_folder_refuses_bad_or_taken_names() {
        let f = arranged();
        fs::create_dir_all(f.vault.root().join("stone/life")).unwrap();
        for name in ["", "  ", "a/b", "a\\b", ".hidden", "..", "life", "LIFE"] {
            assert!(f.vault.new_folder(name).is_err(), "{name:?} should be refused");
        }
    }

    #[test]
    fn new_folder_says_why_in_plain_words() {
        let f = arranged();
        put(&f.vault, "stone/notes.md", "n");
        let why = |name: &str| f.vault.new_folder(name).unwrap_err().to_string();
        assert_eq!(why("notes.md"), "There is already something named notes.md.");
        assert_eq!(why(&"a".repeat(256)), "That name is too long.");
        assert_eq!(why("a\u{0}b"), "A folder name can't hold a control character.");
        assert!(!why("a\tb").contains("os error"));
    }

    #[test]
    fn empty_stone_folders_hold_nothing_but_finder_litter() {
        let f = arranged();
        put(&f.vault, "stone/life/a.md", "a");
        fs::create_dir_all(f.vault.root().join("stone/prompts")).unwrap();
        fs::create_dir_all(f.vault.root().join("stone/litter")).unwrap();
        fs::write(f.vault.root().join("stone/litter/.DS_Store"), "x").unwrap();
        fs::create_dir_all(f.vault.root().join("stone/away")).unwrap();
        fs::write(f.vault.root().join("stone/away/.b.md.icloud"), "x").unwrap();
        fs::create_dir_all(f.vault.root().join("stone/pictures")).unwrap();
        fs::write(f.vault.root().join("stone/pictures/p.png"), "x").unwrap();
        fs::create_dir_all(f.vault.root().join("stone/deep/inner")).unwrap();
        assert_eq!(f.vault.empty_stone_folders().unwrap(), vec!["litter", "prompts"]);
    }

    #[test]
    fn remove_folder_takes_away_an_empty_stone_folder() {
        let f = arranged();
        fs::create_dir_all(f.vault.root().join("stone/prompts")).unwrap();
        fs::create_dir_all(f.vault.root().join("stone/litter")).unwrap();
        fs::write(f.vault.root().join("stone/litter/.DS_Store"), "x").unwrap();
        f.vault.remove_folder("prompts").unwrap();
        f.vault.remove_folder("litter").unwrap();
        assert!(f.vault.stone_folders().unwrap().is_empty());
    }

    #[test]
    fn remove_folder_leaves_a_folder_with_anything_in_it() {
        let f = arranged();
        put(&f.vault, "stone/life/a.md", "a");
        fs::create_dir_all(f.vault.root().join("stone/away")).unwrap();
        fs::write(f.vault.root().join("stone/away/.b.md.icloud"), "x").unwrap();
        let why = |name: &str| f.vault.remove_folder(name).unwrap_err().to_string();
        assert_eq!(why("life"), "Only an empty folder can be removed.");
        assert_eq!(why("away"), "Only an empty folder can be removed.");
        assert!(f.vault.root().join("stone/life/a.md").is_file());
        assert!(f.vault.root().join("stone/away/.b.md.icloud").is_file());
    }

    #[test]
    fn remove_folder_refuses_what_is_not_a_stone_folder() {
        let f = arranged();
        put(&f.vault, "stone/loose.md", "l");
        for name in ["", "missing", "loose.md", "../sand", "a/b", ".mandala"] {
            assert!(f.vault.remove_folder(name).is_err(), "{name:?} should be refused");
        }
        assert!(f.vault.root().join("sand").is_dir());
        assert!(f.vault.root().join("stone/loose.md").is_file());
    }

    #[test]
    fn rename_folder_moves_its_notes_and_what_mandala_keeps_of_them() {
        let f = arranged();
        put(&f.vault, "stone/Travel/a.md", "# a");
        put(&f.vault, "stone/Travel/deep/b.md", "# b");
        put(&f.vault, "stone/c.md", "# c");
        f.vault.set_order(&["stone/c.md".into(), "stone/Travel/a.md".into()]).unwrap();
        f.vault.carve("stone/Travel/a.md", "Kept for the road.", Utc::now()).unwrap();
        let r = f.vault.rename_folder("Travel", " Trips ").unwrap();
        assert_eq!(r.name, "Trips");
        assert_eq!(
            r.moved,
            vec![
                ("stone/Travel/a.md".to_string(), "stone/Trips/a.md".to_string()),
                ("stone/Travel/deep/b.md".to_string(), "stone/Trips/deep/b.md".to_string()),
            ]
        );
        assert_eq!(f.vault.stone_folders().unwrap(), vec!["Trips"]);
        assert_eq!(f.vault.read("stone/Trips/deep/b.md").unwrap(), "# b");
        assert_eq!(f.vault.order().unwrap(), vec!["stone/c.md", "stone/Trips/a.md"]);
        assert!(f.vault.carvings().unwrap().contains_key("stone/Trips/a.md"));
    }

    #[test]
    fn rename_folder_can_change_only_the_case() {
        let f = arranged();
        put(&f.vault, "stone/travel/a.md", "# a");
        let r = f.vault.rename_folder("travel", "Travel").unwrap();
        assert_eq!(r.moved, vec![("stone/travel/a.md".to_string(), "stone/Travel/a.md".to_string())]);
        assert_eq!(f.vault.stone_folders().unwrap(), vec!["Travel"]);
    }

    #[test]
    fn rename_folder_keeps_the_rules_of_a_new_folder() {
        let f = arranged();
        put(&f.vault, "stone/Travel/a.md", "# a");
        fs::create_dir_all(f.vault.root().join("stone/Work")).unwrap();
        let why = |from: &str, to: &str| f.vault.rename_folder(from, to).unwrap_err().to_string();
        assert_eq!(why("Travel", "work"), "There is already a folder named work.");
        assert_eq!(why("Travel", "a/b"), "A folder name can't have a slash or start with a dot.");
        assert_eq!(why("Travel", " "), "A folder needs a name.");
        assert_eq!(why("Gone", "New"), "There is no folder named Gone.");
        assert!(f.vault.root().join("stone/Travel/a.md").is_file());
        assert_eq!(f.vault.rename_folder("Travel", "Travel").unwrap().moved, vec![]);
    }

    #[test]
    fn refresh_writes_the_clock_only_when_it_changed() {
        let f = arranged();
        put(&f.vault, "sand/sun/a.md", "a");
        f.vault.refresh(later(1)).unwrap();
        let path = f.vault.clock_path();
        let first = fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));

        f.vault.refresh(later(2)).unwrap();
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), first, "nothing changed, nothing written");

        put(&f.vault, "sand/sun/b.md", "b");
        f.vault.refresh(later(3)).unwrap();
        assert!(f.vault.load_clock().unwrap().grains.contains_key("sand/sun/b.md"));
    }

    #[test]
    fn a_moved_note_keeps_its_clock_and_cannot_be_extended() {
        let f = arranged();
        put(&f.vault, "sand/sun/a.md", "a");
        let mut clock = Clock::default();
        f.vault.reconcile(&mut clock, Utc::now()).unwrap();
        let before = clock.grains["sand/sun/a.md"].clone();

        // Moved to a full moon, as on the phone.
        fs::rename(f.vault.path("sand/sun/a.md").unwrap(), f.vault.path("sand/moon/full/a.md").unwrap()).unwrap();
        f.vault.reconcile(&mut clock, Utc::now()).unwrap();
        let after = &clock.grains["sand/moon/full/a.md"];
        assert_eq!(after.life, Life::Full);
        assert_eq!(after.created, before.created);
        assert_eq!(after.dissolves, before.dissolves, "a move can shorten a lifespan, never extend it");
    }
}
