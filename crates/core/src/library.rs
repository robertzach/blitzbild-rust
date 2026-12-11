//! Bildordner mit Auswahl, Best Shot, Aussortieren, Büchern und KI-Sperre.
//! Jede Änderung wird sofort gespeichert.

use crate::catalog::file_name;
use crate::state::{BookEntry, FolderState, ORIGINAL_BOOK, SelectionState, Store, Undo};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub type Book = BookEntry;

pub struct Library {
    store: Store,
    folder: Option<PathBuf>,
    files: Vec<PathBuf>,
    by_name: HashMap<String, usize>,
    state: FolderState,
    pick_pos: HashMap<String, usize>,
    rejected_set: HashSet<String>,
    private_set: HashSet<String>,
    pub last_error: Option<String>,
}

impl Library {
    pub fn new(store: Store) -> Self {
        Self {
            store,
            folder: None,
            files: Vec::new(),
            by_name: HashMap::new(),
            state: FolderState::default(),
            pick_pos: HashMap::new(),
            rejected_set: HashSet::new(),
            private_set: HashSet::new(),
            last_error: None,
        }
    }

    /// Öffnet einen Ordner mit bereits gelesener Dateiliste (siehe [`crate::catalog`]).
    pub fn open(&mut self, folder: &Path, files: Vec<PathBuf>) {
        self.folder = Some(folder.to_path_buf());
        self.by_name = files
            .iter()
            .enumerate()
            .map(|(i, p)| (file_name(p), i))
            .collect();
        self.files = files;
        self.state = self.store.load(folder);
        self.reindex();
    }

    pub fn close(&mut self) {
        self.folder = None;
        self.files.clear();
        self.by_name.clear();
        self.state = FolderState::default();
        self.reindex();
    }

    fn reindex(&mut self) {
        let sel = self
            .state
            .selections
            .get(&self.state.book_id)
            .cloned()
            .unwrap_or_default();
        self.pick_pos = sel
            .picks
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), i))
            .collect();
        self.rejected_set = sel.rejected.iter().cloned().collect();
        self.private_set = self.state.private.iter().cloned().collect();
    }

    fn sel(&self) -> Option<&SelectionState> {
        self.state.selections.get(&self.state.book_id)
    }

    fn sel_mut(&mut self) -> &mut SelectionState {
        let id = self.state.book_id.clone();
        self.state.selections.entry(id).or_default()
    }

    fn save(&mut self) {
        self.reindex();
        if let Some(folder) = &self.folder
            && let Err(e) = self.store.save(folder, &self.state)
        {
            self.last_error = Some(format!("Auswahl konnte nicht gespeichert werden: {e}"));
        }
    }

    // --- Lesen

    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub fn path_of(&self, name: &str) -> Option<&PathBuf> {
        self.by_name.get(name).map(|&i| &self.files[i])
    }

    pub fn contains(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// Alle Dateinamen ohne aussortierte, in Katalogreihenfolge.
    pub fn visible(&self) -> Vec<String> {
        self.files
            .iter()
            .map(|p| file_name(p))
            .filter(|n| !self.rejected_set.contains(n))
            .collect()
    }

    pub fn visible_count(&self) -> usize {
        self.files.len()
            - self
                .files
                .iter()
                .filter(|p| self.rejected_set.contains(&file_name(p)))
                .count()
    }

    /// Ausgewählte Bilder in Buchreihenfolge (nur vorhandene Dateien).
    pub fn picks(&self) -> Vec<String> {
        self.sel()
            .map(|s| {
                s.picks
                    .iter()
                    .filter(|n| self.contains(n))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn pick_position(&self, name: &str) -> Option<usize> {
        if !self.contains(name) {
            return None;
        }
        self.pick_pos.get(name).map(|&raw| {
            // Position unter den vorhandenen Dateien
            self.sel().unwrap().picks[..raw]
                .iter()
                .filter(|n| self.contains(n))
                .count()
        })
    }

    pub fn is_picked(&self, name: &str) -> bool {
        self.pick_pos.contains_key(name) && self.contains(name)
    }

    pub fn best(&self) -> Option<&str> {
        self.sel()
            .and_then(|s| s.best.as_deref())
            .filter(|n| self.contains(n))
    }

    pub fn rejected(&self) -> &[String] {
        self.sel().map(|s| s.rejected.as_slice()).unwrap_or(&[])
    }

    pub fn is_rejected(&self, name: &str) -> bool {
        self.rejected_set.contains(name)
    }

    pub fn is_private(&self, name: &str) -> bool {
        self.private_set.contains(name)
    }

    pub fn private_names(&self) -> &HashSet<String> {
        &self.private_set
    }

    /// Bilder, die an eine KI gehen dürfen: sichtbar und nicht gesperrt.
    pub fn allowed(&self, names: &[String]) -> Vec<String> {
        names
            .iter()
            .filter(|n| {
                self.contains(n)
                    && !self.rejected_set.contains(*n)
                    && !self.private_set.contains(*n)
            })
            .cloned()
            .collect()
    }

    pub fn books(&self) -> &[Book] {
        &self.state.books
    }

    pub fn book_id(&self) -> &str {
        &self.state.book_id
    }

    pub fn book(&self) -> Option<&Book> {
        self.state.books.iter().find(|b| b.id == self.state.book_id)
    }

    pub fn export_folder(&self) -> Option<PathBuf> {
        self.sel()
            .and_then(|s| s.export.clone())
            .filter(|p| p.is_dir())
    }

    pub fn mode(&self) -> Option<&str> {
        self.sel().and_then(|s| s.mode.as_deref())
    }

    // --- Ändern

    pub fn toggle(&mut self, name: &str) {
        if !self.contains(name) {
            return;
        }
        let sel = self.sel_mut();
        sel.auto.retain(|n| n != name);
        if let Some(i) = sel.picks.iter().position(|n| n == name) {
            sel.picks.remove(i);
            if sel.best.as_deref() == Some(name) {
                sel.best = None;
            }
            if !sel.manual_off.iter().any(|n| n == name) {
                sel.manual_off.push(name.to_string());
            }
        } else {
            sel.picks.push(name.to_string());
            sel.manual_off.retain(|n| n != name);
        }
        self.save();
    }

    pub fn is_auto(&self, name: &str) -> bool {
        self.sel().is_some_and(|s| s.auto.iter().any(|n| n == name))
    }

    /// Schwellwert-Markierung: Bilder mit `score >= threshold` bekommen ein X, frühere
    /// automatische X darunter verschwinden. Von Hand gesetzte oder entfernte X bleiben
    /// unberührt. `None` entfernt alle automatischen X. Gibt (neu, entfernt) zurück.
    pub fn apply_threshold(
        &mut self,
        scores: &HashMap<String, i32>,
        threshold: Option<i32>,
    ) -> (usize, usize) {
        let visible: HashSet<String> = self.visible().into_iter().collect();
        let picked: HashSet<String> = self.picks().into_iter().collect();
        let sel = self.sel_mut();
        let qualifies = |n: &str| threshold.is_some_and(|t| scores.get(n).is_some_and(|s| *s >= t));
        let (mut added, mut removed) = (0, 0);
        let before = sel.auto.clone();
        for n in &before {
            if !qualifies(n) {
                sel.auto.retain(|a| a != n);
                if let Some(i) = sel.picks.iter().position(|p| p == n) {
                    sel.picks.remove(i);
                    if sel.best.as_deref() == Some(n.as_str()) {
                        sel.best = None;
                    }
                    removed += 1;
                }
            }
        }
        if threshold.is_some() {
            let mut names: Vec<&String> = scores.keys().collect();
            names.sort_by(|a, b| scores[*b].cmp(&scores[*a]).then(a.cmp(b)));
            for n in names {
                if qualifies(n)
                    && visible.contains(n)
                    && !picked.contains(n)
                    && !sel.picks.contains(n)
                    && !sel.manual_off.contains(n)
                {
                    sel.picks.push(n.clone());
                    sel.auto.push(n.clone());
                    added += 1;
                }
            }
        }
        if added + removed > 0 || before != self.sel().map(|s| s.auto.clone()).unwrap_or_default() {
            self.save();
        }
        (added, removed)
    }

    /// Fügt hinzu, falls noch nicht ausgewählt.
    pub fn pick(&mut self, name: &str) {
        if !self.is_picked(name) {
            self.toggle(name);
        }
    }

    pub fn best_shot(&mut self, name: &str) {
        if !self.contains(name) {
            return;
        }
        let sel = self.sel_mut();
        if sel.best.as_deref() == Some(name) {
            sel.best = None;
        } else {
            sel.best = Some(name.to_string());
            sel.auto.retain(|n| n != name);
            sel.manual_off.retain(|n| n != name);
            if !sel.picks.iter().any(|n| n == name) {
                sel.picks.push(name.to_string());
            }
        }
        self.save();
    }

    pub fn reject(&mut self, name: &str) {
        if !self.contains(name) || self.rejected_set.contains(name) {
            return;
        }
        let sel = self.sel_mut();
        let position = sel.picks.iter().position(|n| n == name);
        let was_best = sel.best.as_deref() == Some(name);
        sel.undo.insert(
            name.to_string(),
            Undo {
                position,
                best: was_best,
            },
        );
        sel.rejected.push(name.to_string());
        sel.auto.retain(|n| n != name);
        if let Some(i) = position {
            sel.picks.remove(i);
        }
        if was_best {
            sel.best = None;
        }
        self.save();
    }

    /// Holt das zuletzt aussortierte Bild zurück, inklusive Auswahlposition und Best Shot.
    pub fn restore_last(&mut self) -> Option<String> {
        let sel = self.sel_mut();
        let name = sel.rejected.pop()?;
        if let Some(undo) = sel.undo.remove(&name)
            && let Some(pos) = undo.position
            && !sel.picks.contains(&name)
        {
            let at = pos.min(sel.picks.len());
            sel.picks.insert(at, name.clone());
            if sel.best.is_none() && undo.best {
                sel.best = Some(name.clone());
            }
        }
        self.save();
        self.contains(&name).then_some(name)
    }

    pub fn toggle_private(&mut self, name: &str) {
        if let Some(i) = self.state.private.iter().position(|n| n == name) {
            self.state.private.remove(i);
        } else {
            self.state.private.push(name.to_string());
        }
        self.save();
    }

    /// Verschiebt ein ausgewähltes Bild an die Position eines anderen (Drag & Drop).
    pub fn move_pick(&mut self, name: &str, to_name: &str) -> bool {
        let sel = self.sel_mut();
        let (Some(from), Some(to)) = (
            sel.picks.iter().position(|n| n == name),
            sel.picks.iter().position(|n| n == to_name),
        ) else {
            return false;
        };
        if from == to {
            return false;
        }
        let item = sel.picks.remove(from);
        sel.picks.insert(to, item);
        self.save();
        true
    }

    /// Ein Bild in der Buchreihenfolge um `delta` verschieben.
    pub fn shift_pick(&mut self, name: &str, delta: isize) -> bool {
        let sel = self.sel_mut();
        let Some(i) = sel.picks.iter().position(|n| n == name) else {
            return false;
        };
        let j = i as isize + delta;
        if j < 0 || j as usize >= sel.picks.len() {
            return false;
        }
        sel.picks.swap(i, j as usize);
        self.save();
        true
    }

    pub fn set_mode(&mut self, mode: &str) {
        self.sel_mut().mode = Some(mode.to_string());
        self.save();
    }

    pub fn remember_export(&mut self, book_id: &str, destination: PathBuf) {
        self.state
            .selections
            .entry(book_id.to_string())
            .or_default()
            .export = Some(destination);
        self.save();
    }

    /// Legt ein Buch an oder ändert es; wechselt zu diesem Buch.
    /// Gibt `true` zurück, wenn das aktive Buch gewechselt hat.
    pub fn save_book(&mut self, id: &str, name: &str, goal: &str) -> bool {
        let entry = Book {
            id: id.to_string(),
            name: name.trim().to_string(),
            goal: goal.trim().to_string(),
        };
        if let Some(b) = self.state.books.iter_mut().find(|b| b.id == id) {
            *b = entry;
        } else {
            self.state.books.push(entry);
        }
        let changed = self.state.book_id != id;
        self.state.book_id = id.to_string();
        self.save();
        changed
    }

    pub fn switch_book(&mut self, id: &str) -> bool {
        if self.state.book_id == id || !self.state.books.iter().any(|b| b.id == id) {
            return false;
        }
        self.state.book_id = id.to_string();
        self.save();
        true
    }

    pub fn delete_book(&mut self, id: &str) -> bool {
        if id == ORIGINAL_BOOK {
            return false;
        }
        let before = self.state.books.len();
        self.state.books.retain(|b| b.id != id);
        self.state.selections.remove(id);
        if self.state.book_id == id {
            self.state.book_id = ORIGINAL_BOOK.into();
        }
        self.save();
        before != self.state.books.len()
    }

    pub fn new_book_id() -> String {
        uuid::Uuid::new_v4().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(names: &[&str]) -> (tempfile::TempDir, tempfile::TempDir, Library) {
        let data = tempfile::tempdir().unwrap();
        let photos = tempfile::tempdir().unwrap();
        for n in names {
            std::fs::write(photos.path().join(n), b"x").unwrap();
        }
        let mut lib = Library::new(Store::new(data.path()));
        let files = crate::catalog(photos.path()).unwrap();
        lib.open(photos.path(), files);
        (data, photos, lib)
    }

    #[test]
    fn pick_best_and_persist() {
        let (data, photos, mut lib) = setup(&["a.jpg", "b.jpg", "c.jpg"]);
        lib.toggle("b.jpg");
        lib.best_shot("c.jpg");
        assert_eq!(lib.picks(), vec!["b.jpg", "c.jpg"]);
        assert_eq!(lib.best(), Some("c.jpg"));
        let mut again = Library::new(Store::new(data.path()));
        again.open(photos.path(), crate::catalog(photos.path()).unwrap());
        assert_eq!(again.picks(), vec!["b.jpg", "c.jpg"]);
        assert_eq!(again.best(), Some("c.jpg"));
        again.toggle("c.jpg");
        assert_eq!(again.best(), None);
    }

    #[test]
    fn threshold_keeps_manual_marks() {
        let (_data, _photos, mut lib) = setup(&["a.jpg", "b.jpg", "c.jpg", "d.jpg"]);
        let scores: HashMap<String, i32> =
            [("a.jpg", 90), ("b.jpg", 70), ("c.jpg", 40), ("d.jpg", 80)]
                .into_iter()
                .map(|(n, s)| (n.to_string(), s))
                .collect();
        lib.toggle("c.jpg"); // manuell X
        lib.toggle("d.jpg");
        lib.toggle("d.jpg"); // manuell abgewählt
        assert_eq!(lib.apply_threshold(&scores, Some(60)), (2, 0));
        assert!(lib.is_picked("a.jpg") && lib.is_picked("b.jpg") && lib.is_picked("c.jpg"));
        assert!(!lib.is_picked("d.jpg"));
        assert_eq!(lib.apply_threshold(&scores, Some(80)), (0, 1));
        assert!(!lib.is_picked("b.jpg") && lib.is_picked("c.jpg"));
        lib.toggle("a.jpg"); // automatisches X von Hand entfernt
        assert_eq!(lib.apply_threshold(&scores, Some(10)), (1, 0)); // nur b
        assert!(!lib.is_picked("a.jpg"));
        assert_eq!(lib.apply_threshold(&scores, None), (0, 1));
        assert!(lib.is_picked("c.jpg"));
    }

    #[test]
    fn reject_and_restore_keeps_position_and_best() {
        let (_d, _p, mut lib) = setup(&["a.jpg", "b.jpg", "c.jpg"]);
        lib.toggle("a.jpg");
        lib.toggle("b.jpg");
        lib.toggle("c.jpg");
        lib.best_shot("b.jpg");
        lib.reject("b.jpg");
        assert_eq!(lib.picks(), vec!["a.jpg", "c.jpg"]);
        assert_eq!(lib.best(), None);
        assert_eq!(lib.visible(), vec!["a.jpg", "c.jpg"]);
        assert_eq!(lib.restore_last().as_deref(), Some("b.jpg"));
        assert_eq!(lib.picks(), vec!["a.jpg", "b.jpg", "c.jpg"]);
        assert_eq!(lib.best(), Some("b.jpg"));
        assert_eq!(lib.restore_last(), None);
    }

    #[test]
    fn books_have_own_selection() {
        let (_d, _p, mut lib) = setup(&["a.jpg", "b.jpg"]);
        lib.toggle("a.jpg");
        let id = Library::new_book_id();
        assert!(lib.save_book(&id, "Sommer", "Leichtigkeit"));
        assert!(lib.picks().is_empty());
        lib.toggle("b.jpg");
        assert!(lib.switch_book("original"));
        assert_eq!(lib.picks(), vec!["a.jpg"]);
        assert_eq!(lib.books().len(), 2);
    }

    #[test]
    fn private_and_allowed() {
        let (_d, _p, mut lib) = setup(&["a.jpg", "b.jpg", "c.jpg"]);
        lib.toggle_private("a.jpg");
        lib.reject("c.jpg");
        let all: Vec<String> = ["a.jpg", "b.jpg", "c.jpg"].map(String::from).to_vec();
        assert_eq!(lib.allowed(&all), vec!["b.jpg"]);
    }

    #[test]
    fn reorder() {
        let (_d, _p, mut lib) = setup(&["a.jpg", "b.jpg", "c.jpg"]);
        for n in ["a.jpg", "b.jpg", "c.jpg"] {
            lib.toggle(n);
        }
        assert!(lib.move_pick("c.jpg", "a.jpg"));
        assert_eq!(lib.picks(), vec!["c.jpg", "a.jpg", "b.jpg"]);
        assert!(lib.shift_pick("c.jpg", 1));
        assert_eq!(lib.picks(), vec!["a.jpg", "c.jpg", "b.jpg"]);
        assert_eq!(lib.pick_position("b.jpg"), Some(2));
    }
}
