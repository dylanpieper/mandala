//! When each stone note was created, kept in `.mandala/created.json` (path to
//! time) so it travels with the vault. A note set in stone brings its grain's
//! `created` here; a move or rename carries it, as `order.json` does. A stone
//! note Mandala never saw as sand falls back to its file's times, the earliest
//! of creation and modification (`created_estimate`). File times alone are not
//! enough: iCloud can set them to when it downloaded the file.

use crate::fsx::write_atomic;
use crate::lifespan::Place;
use crate::vault::{Note, Vault, DOT};
use anyhow::Result;
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

type Times = BTreeMap<String, DateTime<Utc>>;

impl Vault {
    fn created_path(&self) -> PathBuf {
        self.root().join(DOT).join("created.json")
    }

    /// The saved created times of stone notes. Empty if none was ever saved.
    pub fn created_times(&self) -> Result<Times> {
        match fs::read(self.created_path()) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Times::new()),
            Err(e) => Err(e.into()),
        }
    }

    fn save_created(&self, times: &Times) -> Result<()> {
        fs::create_dir_all(self.root().join(DOT))?;
        write_atomic(&self.created_path(), &serde_json::to_vec_pretty(times)?)
    }

    pub(crate) fn set_created(&self, rel: &str, at: DateTime<Utc>) -> Result<()> {
        let mut times = self.created_times()?;
        times.insert(rel.to_string(), at);
        self.save_created(&times)
    }

    /// Take a note's created time out, when it leaves stone.
    pub(crate) fn take_created(&self, rel: &str) -> Result<Option<DateTime<Utc>>> {
        let mut times = self.created_times()?;
        let at = times.remove(rel);
        if at.is_some() {
            self.save_created(&times)?;
        }
        Ok(at)
    }

    /// After a move or rename: the note keeps its created time under its new
    /// path. On a fresh move (`fresh`), one with no time of its own takes none
    /// from a note once there. A rename finished again at open is not fresh:
    /// its time may already have been carried.
    pub(crate) fn carry_created(&self, from: &str, to: &str, fresh: bool) -> Result<()> {
        let mut times = self.created_times()?;
        let changed = match times.remove(from) {
            Some(at) => times.insert(to.to_string(), at) != Some(at),
            None => fresh && times.remove(to).is_some(),
        };
        if changed {
            self.save_created(&times)?;
        }
        Ok(())
    }

    /// A note let go for good: its time goes, unless another note now lives there.
    pub(crate) fn forget_created(&self, rel: &str) -> Result<()> {
        if !self.path(rel)?.exists() {
            self.take_created(rel)?;
        }
        Ok(())
    }

    /// Give each stone note its saved created time, over the one its file gives.
    pub fn date_notes(&self, notes: &mut [Note]) -> Result<()> {
        let times = self.created_times()?;
        for n in notes.iter_mut().filter(|n| n.place == Place::Stone) {
            if let Some(at) = times.get(&n.rel) {
                n.created = *at;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::lifespan::Life;
    use crate::vault::testing::*;
    use chrono::{Duration, Utc};

    fn created_of(f: &Fixture, rel: &str) -> chrono::DateTime<Utc> {
        let mut notes = f.vault.notes().unwrap();
        f.vault.date_notes(&mut notes).unwrap();
        notes.into_iter().find(|n| n.rel == rel).unwrap().created
    }

    #[test]
    fn a_kept_note_keeps_the_time_it_was_created() {
        let f = arranged();
        let then = at(2026, 3, 1);
        let rel = f.vault.new_sand("Seed", Life::Full, then).unwrap();
        let kept = f.vault.keep(&rel, "Garden", None, Utc::now()).unwrap();
        assert_eq!(created_of(&f, &kept), then);
    }

    #[test]
    fn a_move_or_rename_carries_it() {
        let f = arranged();
        let then = at(2026, 3, 1);
        let rel = f.vault.new_sand("Seed", Life::Full, then).unwrap();
        let kept = f.vault.keep(&rel, "", None, Utc::now()).unwrap();
        let moved = f.vault.move_stone(&kept, "Garden").unwrap();
        let renamed = f.vault.rename_note(&moved, "Sprout").unwrap().to;
        assert_eq!(renamed, "stone/Garden/Sprout.md");
        assert_eq!(created_of(&f, &renamed), then);
        assert_eq!(f.vault.created_times().unwrap().len(), 1, "no stale path is left");
    }

    /// A stone note kept at `stone/Plan.md`, created at `then`, then let go.
    fn plan_let_go(f: &Fixture, then: chrono::DateTime<Utc>) {
        let rel = f.vault.new_sand("Plan", Life::Full, then).unwrap();
        let kept = f.vault.keep(&rel, "", None, Utc::now()).unwrap();
        f.vault.delete(&kept, Utc::now()).unwrap();
    }

    #[test]
    fn a_note_renamed_onto_an_old_path_does_not_take_its_date() {
        let f = arranged();
        let then = at(2026, 3, 1);
        plan_let_go(&f, then);
        put(&f.vault, "stone/Other.md", "o");
        let to = f.vault.rename_note("stone/Other.md", "Plan").unwrap().to;
        assert_eq!(to, "stone/Plan.md");
        assert_ne!(created_of(&f, &to), then);
    }

    #[test]
    fn a_note_let_go_for_good_takes_its_date_with_it() {
        let f = arranged();
        let then = at(2026, 3, 1);
        plan_let_go(&f, then);
        f.vault.purge(later(2)).unwrap();
        assert!(f.vault.created_times().unwrap().is_empty());
        put(&f.vault, "stone/Plan.md", "new");
        assert_ne!(created_of(&f, "stone/Plan.md"), then);
    }

    #[test]
    fn a_rename_finished_twice_keeps_the_date() {
        let f = arranged();
        let then = at(2026, 3, 1);
        let rel = f.vault.new_sand("Seed", Life::Full, then).unwrap();
        let kept = f.vault.keep(&rel, "", None, Utc::now()).unwrap();
        f.vault.carry_created(&kept, "stone/Sprout.md", true).unwrap();
        f.vault.carry_created(&kept, "stone/Sprout.md", false).unwrap();
        assert_eq!(f.vault.created_times().unwrap().get("stone/Sprout.md"), Some(&then));
    }

    #[test]
    fn a_note_never_seen_as_sand_falls_back_to_its_file() {
        let f = arranged();
        put(&f.vault, "stone/Old.md", "o");
        let created = created_of(&f, "stone/Old.md");
        assert!(created <= Utc::now() && created > Utc::now() - Duration::minutes(5));
    }

    #[test]
    fn a_note_back_in_sand_keeps_its_created_time_and_its_clock_starts_now() {
        let f = arranged();
        let then = at(2026, 3, 1);
        let rel = f.vault.new_sand("Seed", Life::Full, then).unwrap();
        let kept = f.vault.keep(&rel, "", None, Utc::now()).unwrap();
        let now = Utc::now();
        let back = f.vault.return_to_sand(&kept, Life::Sun, now).unwrap();
        let g = &f.vault.load_clock().unwrap().grains[&back];
        assert_eq!(g.created, then);
        assert_eq!(g.dissolves, Some(now + Duration::hours(24)));
        assert!(f.vault.created_times().unwrap().is_empty());
    }
}
