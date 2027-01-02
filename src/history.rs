//! Retained dictation history: an owner-only, bounded, crash-safe store of
//! successful dictation results.
//!
//! History is a product record, deliberately separate from the diagnostic
//! Activity event stream. Entries hold text and bounded metadata, never
//! audio. Every retention choice remains subject to hard entry and byte caps,
//! writes are atomic, and files are owner-only.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

#[cfg(hex_capture)]
pub mod annotations;
#[cfg(hex_capture)]
pub(crate) mod paste_source;
mod persistence;
pub mod search;
#[cfg(hex_capture)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) mod timeline;
pub mod versions;
mod worker;
#[cfg(test)]
mod worker_tests;
pub use worker::History;

pub use versions::HistoryVersion;

const VERSION: u32 = 1;
const MAX_ENTRIES: usize = 10_000;
const MAX_TEXT_BYTES: usize = 16 * 1024;
const MAX_LABEL_BYTES: usize = 256;
const MAX_FALLBACK_BYTES: usize = 1_024;
const MAX_TOTAL_TEXT_BYTES: usize = 16 * 1024 * 1024;
const PRUNE_INTERVAL: Duration = Duration::from_secs(60);
pub const MAX_SEARCH_RESULTS: usize = 200;

/// How long successful results remain in retained history.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryRetention {
    Off,
    Day,
    #[default]
    Week,
    Month,
    Forever,
}

impl HistoryRetention {
    /// Entries exactly at the cutoff remain visible. Off preserves old entries.
    pub fn cutoff(self, now_ms: u64) -> Option<u64> {
        self.max_age_ms().map(|age| now_ms.saturating_sub(age))
    }
    pub const ALL: [Self; 5] = [Self::Off, Self::Day, Self::Week, Self::Month, Self::Forever];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Day => "24 hours",
            Self::Week => "7 days",
            Self::Month => "30 days",
            Self::Forever => "Forever",
        }
    }

    pub const fn is_off(self) -> bool {
        matches!(self, Self::Off)
    }

    pub const fn max_age_ms(self) -> Option<u64> {
        const HOUR_MS: u64 = 60 * 60 * 1_000;
        match self {
            Self::Off | Self::Forever => None,
            Self::Day => Some(24 * HOUR_MS),
            Self::Week => Some(7 * 24 * HOUR_MS),
            Self::Month => Some(30 * 24 * HOUR_MS),
        }
    }
}

/// Which successful output produced an entry.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryKind {
    Dictation,
    VoiceAction,
    /// `enbate7 dictation stop --print`: never pasted, so Paste Last skips it.
    Printed,
    /// Dictate without processing: pasted as heard, with no step run.
    Raw,
}

impl HistoryKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Dictation => "Dictation",
            Self::VoiceAction => "Voice Action",
            Self::Printed => "Printed",
            Self::Raw => "Raw",
        }
    }
}

/// Bounded record of the post-processing that shaped the final text.
pub type HistoryProcessing = crate::desktop::events::DictationProcessing;

/// One retained successful result.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HistoryEntry {
    pub id: u64,
    pub timestamp_ms: u64,
    pub kind: HistoryKind,
    /// Corrected local transcript before mode processing.
    pub raw_text: String,
    /// Text that was actually inserted.
    pub final_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub application: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processing: Option<HistoryProcessing>,
    #[serde(default)]
    pub audio_ms: u64,
    #[serde(default)]
    pub inference_ms: u64,
    #[serde(default)]
    pub total_ms: u64,
    /// The speech model that made the text, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// When the text was made, if not when the entry was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_ms: Option<u64>,
    /// Earlier texts, newest first ([`versions`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub versions: Vec<HistoryVersion>,
}

impl HistoryEntry {
    fn text_bytes(&self) -> usize {
        self.raw_text.len()
            + self.final_text.len()
            + self
                .versions
                .iter()
                .map(HistoryVersion::text_bytes)
                .sum::<usize>()
    }

    /// Whether any searched field contains `needle` (already lowercased).
    /// `scratch` is reused across a whole search so plain-ASCII fields,
    /// almost all of them, are lowercased without a new allocation.
    fn matches(&self, needle: &str, scratch: &mut String) -> bool {
        let mut matches_field = |field: &str| field_contains(field, needle, scratch);
        (self.raw_text != self.final_text && matches_field(&self.raw_text))
            || matches_field(&self.final_text)
            || self.application.as_deref().is_some_and(&mut matches_field)
            || self.model.as_deref().is_some_and(&mut matches_field)
            || self
                .processing
                .as_ref()
                .is_some_and(|processing| matches_field(&processing.profile))
    }
}

/// `field.to_lowercase().contains(needle)`, lowercasing an ASCII field
/// into `scratch` instead of a new string.
fn field_contains(field: &str, needle: &str, scratch: &mut String) -> bool {
    if field.is_ascii() {
        if field.len() < needle.len() {
            return false;
        }
        scratch.clear();
        scratch.extend(field.chars().map(|c| c.to_ascii_lowercase()));
        scratch.contains(needle)
    } else {
        field.to_lowercase().contains(needle)
    }
}

/// A successful result awaiting a history identity.
#[derive(Clone, Debug)]
pub struct HistoryDraft {
    pub kind: HistoryKind,
    pub raw_text: String,
    pub final_text: String,
    pub application: Option<String>,
    pub processing: Option<HistoryProcessing>,
    pub audio_ms: u64,
    pub inference_ms: u64,
    pub total_ms: u64,
    /// The speech model that transcribed it ([`dictation_model`]).
    pub model: Option<String>,
}

/// The name of the speech model dictation runs: the one the engine holds,
/// else the saved one.
pub fn dictation_model() -> Option<String> {
    let selection = crate::transcription::engine::TranscriptionEngine::shared()
        .and_then(|engine| engine.held_selection())
        .unwrap_or_else(|| crate::app_settings::transcription_selection().1);
    Some(
        crate::transcription::models::definition(selection.model)
            .name
            .to_string(),
    )
}

#[derive(Serialize)]
struct SavedHistory<'a> {
    version: u32,
    next_id: u64,
    entries: &'a [HistoryEntry],
}

#[derive(Deserialize)]
struct LoadedHistory {
    version: u32,
    next_id: u64,
    entries: Vec<HistoryEntry>,
}

/// Read one atomic file snapshot without recovery, pruning writes, or workers.
/// Opening once pins the old or new inode while the app replaces the file.
pub fn read_snapshot(path: &std::path::Path) -> io::Result<Vec<HistoryEntry>> {
    use std::io::Read;
    // Text can expand sixfold when JSON-escaped, plus bounded metadata.
    const MAX_FILE_BYTES: u64 = (MAX_TOTAL_TEXT_BYTES * 6
        + MAX_ENTRIES * (6 * (2 * MAX_LABEL_BYTES + MAX_FALLBACK_BYTES) + 1_024))
        as u64;
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err(io::Error::other("history file exceeds the read limit"));
    }
    let loaded: LoadedHistory = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    if loaded.version != VERSION {
        return Err(io::Error::other("unsupported history version"));
    }
    Ok(loaded.entries)
}

/// Owner-only bounded history store. Entries are held oldest-first.
pub struct HistoryStore {
    #[cfg(hex_capture)]
    recovery: Option<paste_source::Recovery>,
    path: PathBuf,
    /// Copy-on-write with `disk_entries` and in-flight save snapshots so loading
    /// and snapshotting do not duplicate up to 16 MiB of retained history.
    entries: std::sync::Arc<Vec<HistoryEntry>>,
    next_id: u64,
    retention: HistoryRetention,
    prune_pending: bool,
    prune_error_reported: bool,
    /// The file as this store last read or wrote it. Linux runs the
    /// listener and the History pane in separate processes, so each store
    /// rereads the file when another process changed it.
    file_state: Option<(SystemTime, u64)>,
    /// Last disk snapshot, for merging external edits with deferred local records.
    disk_entries: std::sync::Arc<Vec<HistoryEntry>>,
    /// Changes whenever what a search could return may have changed: a
    /// record, delete, edit, clear, prune, retention change, or a reread of
    /// another process's write. The History pane searches again only then.
    revision: u64,
    /// Whether mutations wait for the history worker to save them, so a
    /// paste never waits on the file ([`History`] sets it once its worker runs).
    defer_saves: bool,
    /// Deferred changes not yet on disk.
    unsaved: bool,
    #[cfg(test)]
    persist_hook: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
}

fn file_state(path: &std::path::Path) -> Option<(SystemTime, u64)> {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.modified().ok()?, metadata.len()))
}

impl HistoryStore {
    pub(super) fn empty(path: PathBuf, retention: HistoryRetention) -> Self {
        Self {
            #[cfg(hex_capture)]
            recovery: None,
            path,
            entries: Default::default(),
            next_id: 1,
            retention,
            prune_pending: false,
            prune_error_reported: false,
            file_state: None,
            disk_entries: Default::default(),
            revision: 0,
            defer_saves: false,
            unsaved: false,
            #[cfg(test)]
            persist_hook: None,
        }
    }

    pub(super) fn entries_mut(&mut self) -> &mut Vec<HistoryEntry> {
        std::sync::Arc::make_mut(&mut self.entries)
    }

    fn load_from_disk(&mut self) {
        self.file_state = file_state(&self.path);
        match fs::read(&self.path) {
            Ok(bytes) => match serde_json::from_slice::<LoadedHistory>(&bytes) {
                Ok(mut loaded) if loaded.version == VERSION => {
                    let max_entry_id = loaded.entries.iter().map(|entry| entry.id).max();
                    self.next_id = loaded
                        .next_id
                        .max(max_entry_id.map_or(1, |id| id.saturating_add(1)));
                    loaded.entries.sort_by_key(|entry| entry.id);
                    let shared = std::sync::Arc::new(loaded.entries);
                    self.disk_entries = std::sync::Arc::clone(&shared);
                    self.entries = shared;
                }
                Ok(loaded) => {
                    tracing::warn!(version = loaded.version, "unsupported history version");
                    self.preserve_corrupt();
                }
                Err(error) => {
                    tracing::warn!(%error, path = %self.path.display(), "history file is malformed");
                    self.preserve_corrupt();
                }
            },
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(%error, path = %self.path.display(), "could not read history");
            }
        }
    }

    /// Open the store, recover from unreadable content, and prune expired
    /// entries. A malformed file is preserved beside the store instead of
    /// being silently destroyed.
    pub fn open(path: PathBuf, retention: HistoryRetention, now_ms: u64) -> Self {
        let mut store = Self::empty(path, retention);
        store.load_from_disk();
        store.expire(now_ms);
        store
    }

    /// Open and prune in memory with deferred saves enabled so the background
    /// worker can expose loaded entries immediately before flushing any prune.
    pub(super) fn open_deferred(path: PathBuf, retention: HistoryRetention, now_ms: u64) -> Self {
        let mut store = Self::empty(path, retention);
        store.load_from_disk();
        store.defer_saves = true;
        store.prune(now_ms);
        store
    }

    /// Rereads the file if another process wrote it since this store last
    /// read or wrote it. An unreadable file keeps the entries in memory.
    pub fn sync(&mut self) {
        // A deferred record stays in memory until the background worker writes
        // it, so reads never serialize or fsync on the UI thread and a reread
        // never drops an unsaved record.
        if self.unsaved || self.defer_saves {
            return;
        }
        self.sync_from_disk();
    }

    /// Read-only sync for UI polls and queries: while a deferred dictation
    /// record is queued for the background worker, serve the in-memory state
    /// without running a synchronous `sync_all` + rename on the UI thread.
    #[cfg(test)]
    fn sync_for_read(&mut self) {
        if self.unsaved || self.defer_saves {
            return;
        }
        self.sync_from_disk();
    }

    fn sync_from_disk(&mut self) {
        let current = file_state(&self.path);
        if current == self.file_state {
            return;
        }
        self.file_state = current;
        let loaded = match fs::read(&self.path) {
            Ok(bytes) => serde_json::from_slice::<LoadedHistory>(&bytes)
                .ok()
                .filter(|loaded| loaded.version == VERSION),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Some(LoadedHistory {
                version: VERSION,
                next_id: self.next_id,
                entries: Vec::new(),
            }),
            Err(_) => None,
        };
        let Some(mut loaded) = loaded else {
            tracing::warn!(path = %self.path.display(), "could not reread the changed history");
            return;
        };
        let max_entry_id = loaded.entries.iter().map(|entry| entry.id).max();
        self.next_id = self
            .next_id
            .max(loaded.next_id)
            .max(max_entry_id.map_or(1, |id| id.saturating_add(1)));
        loaded.entries.sort_by_key(|entry| entry.id);
        let shared = std::sync::Arc::new(loaded.entries);
        self.disk_entries = std::sync::Arc::clone(&shared);
        self.entries = shared;
        self.touch();
    }

    fn touch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    /// The store's revision, which moves whenever a search could answer
    /// differently. An oldest
    /// entry past retention is pruned in memory first, so the revision also
    /// moves when time expires one; the idle worker saves that prune.
    pub fn revision(&mut self, now_ms: u64) -> u64 {
        if let Some(cutoff) = self.retention.cutoff(now_ms)
            && self
                .entries
                .first()
                .is_some_and(|entry| entry.timestamp_ms < cutoff)
        {
            self.prune(now_ms);
        }
        self.revision
    }

    /// Record one successful result. Returns the stable entry ID, or `None`
    /// while retention is off.
    pub fn record(&mut self, draft: HistoryDraft, now_ms: u64) -> io::Result<Option<u64>> {
        if self.retention.is_off() {
            return Ok(None);
        }
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.entries_mut().push(HistoryEntry {
            id,
            timestamp_ms: now_ms,
            kind: draft.kind,
            raw_text: truncated(&draft.raw_text, MAX_TEXT_BYTES),
            final_text: truncated(&draft.final_text, MAX_TEXT_BYTES),
            application: draft
                .application
                .map(|application| truncated(&application, MAX_LABEL_BYTES)),
            processing: draft.processing.map(|processing| HistoryProcessing {
                profile: truncated(&processing.profile, MAX_LABEL_BYTES),
                latency_ms: processing.latency_ms,
                model: processing
                    .model
                    .map(|model| truncated(&model, MAX_LABEL_BYTES)),
                fallback: processing
                    .fallback
                    .map(|fallback| truncated(&fallback, MAX_FALLBACK_BYTES)),
            }),
            audio_ms: draft.audio_ms,
            inference_ms: draft.inference_ms,
            total_ms: draft.total_ms,
            model: draft.model.map(|model| truncated(&model, MAX_LABEL_BYTES)),
            text_ms: None,
            versions: Vec::new(),
        });
        self.prune(now_ms);
        self.save_record()?;
        #[cfg(hex_capture)]
        if self
            .entries
            .last()
            .is_some_and(|e| e.id == id && self.reusable(e, now_ms))
        {
            self.recovery = None;
        }
        Ok(Some(id))
    }

    /// Delete one entry. Returns whether it existed.
    /// A failed save keeps the entry, so the deletion can be retried.
    pub fn delete(&mut self, id: u64) -> io::Result<bool> {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return Ok(false);
        };
        let removed = self.entries_mut().remove(index);
        if let Err(error) = self.persist() {
            self.entries_mut().insert(index, removed);
            return Err(error);
        }
        Ok(true)
    }

    /// Delete every entry in `ids` with one save. Returns how many existed;
    /// unknown ids are ignored. A failed save restores every removed entry
    /// where it was, so the deletion can be retried.
    pub fn delete_many(&mut self, ids: &[u64]) -> io::Result<usize> {
        let drop_ids: std::collections::HashSet<u64> = ids.iter().copied().collect();
        if !self
            .entries
            .iter()
            .any(|entry| drop_ids.contains(&entry.id))
        {
            return Ok(0);
        }
        let mut removed = Vec::new();
        let mut kept = Vec::with_capacity(self.entries.len());
        let previous = std::mem::take(self.entries_mut());
        for (index, entry) in previous.into_iter().enumerate() {
            if drop_ids.contains(&entry.id) {
                removed.push((index, entry));
            } else {
                kept.push(entry);
            }
        }
        self.entries = std::sync::Arc::new(kept);
        let count = removed.len();
        if let Err(error) = self.persist() {
            let entries = self.entries_mut();
            for (index, entry) in removed {
                let at = index.min(entries.len());
                entries.insert(at, entry);
            }
            return Err(error);
        }
        Ok(count)
    }

    /// Writes entry `id`'s transcript and inserted text after a word in
    /// either was fixed, keeping what they were as its newest version. Returns
    /// whether either changed.
    pub fn fix_text(&mut self, id: u64, raw: &str, text: &str, now_ms: u64) -> io::Result<bool> {
        self.change(id, |entry| entry.fix(raw, text, now_ms))
    }

    /// Takes back the fix that left entry `id` the transcript `raw`
    /// ([`HistoryEntry::undo_fix`]). Returns whether it still had it.
    pub fn undo_fix(&mut self, id: u64, raw: &str) -> io::Result<bool> {
        self.change(id, |entry| entry.undo_fix(raw))
    }

    /// Writes `text` as entry `id`'s inserted text, made from the transcript
    /// `raw`. Returns whether it still has that transcript. It follows a fix,
    /// which kept the text from before both, so this keeps no version.
    pub fn rewrite_text(&mut self, id: u64, raw: &str, text: &str) -> io::Result<bool> {
        self.change(id, |entry| {
            let current = entry.raw_text == raw;
            if current {
                entry.final_text = truncated(text, MAX_TEXT_BYTES);
            }
            current
        })
    }

    /// Changes entry `id` and saves; a failed save keeps it as it was.
    fn change(
        &mut self,
        id: u64,
        change: impl FnOnce(&mut HistoryEntry) -> bool,
    ) -> io::Result<bool> {
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return Ok(false);
        };
        let mut updated = self.entries[index].clone();
        if !change(&mut updated) {
            return Ok(false);
        }
        let previous = std::mem::replace(&mut self.entries_mut()[index], updated);
        if let Err(error) = self.persist() {
            self.entries_mut()[index] = previous;
            return Err(error);
        }
        Ok(true)
    }

    /// Delete every entry. A failed save keeps the entries, so the clear can be
    /// retried.
    pub fn clear(&mut self) -> io::Result<()> {
        #[cfg(hex_capture)]
        {
            self.recovery = None;
        }
        if !self.entries.is_empty() || self.prune_pending {
            let entries = std::mem::take(&mut self.entries);
            if let Err(error) = self.persist() {
                self.entries = entries;
                return Err(error);
            }
        }
        Ok(())
    }

    /// Change retention and immediately prune to the new window. Turning
    /// history off stops recording but keeps existing entries until they are
    /// deleted explicitly.
    pub fn set_retention(&mut self, retention: HistoryRetention, now_ms: u64) -> io::Result<()> {
        if self.retention == retention {
            return Ok(());
        }
        self.retention = retention;
        #[cfg(hex_capture)]
        if retention.is_off() {
            self.recovery = None;
        }
        self.touch();
        if self.prune(now_ms) {
            self.persist()?;
        }
        Ok(())
    }

    /// All entries, newest first.
    pub fn entries(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.entries.iter().rev()
    }

    #[cfg(test)]
    pub fn entry(&self, id: u64) -> Option<&HistoryEntry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Case-insensitive substring search over text, application, and
    /// processing profile. Newest first and bounded.
    pub fn search(&self, query: &str, now_ms: u64) -> Vec<&HistoryEntry> {
        let needle = query.trim().to_lowercase();
        let cutoff = self.retention.cutoff(now_ms);
        let mut scratch = String::new();
        self.entries()
            .filter(|entry| cutoff.is_none_or(|cutoff| entry.timestamp_ms >= cutoff))
            .filter(|entry| needle.is_empty() || entry.matches(&needle, &mut scratch))
            .take(MAX_SEARCH_RESULTS)
            .collect()
    }

    /// Single source of truth for whether `entry` is reusable for Paste Last
    /// at `now_ms`.
    pub(crate) fn reusable(&self, entry: &HistoryEntry, now_ms: u64) -> bool {
        !self.retention.is_off()
            && self
                .retention
                .cutoff(now_ms)
                .is_none_or(|cutoff| entry.timestamp_ms >= cutoff)
            && matches!(entry.kind, HistoryKind::Dictation | HistoryKind::Raw)
            && !entry.final_text.trim().is_empty()
    }

    /// The idle worker's expiry: reread whatever another process wrote first,
    /// so pruning never writes a stale copy over its records or deletions.
    #[cfg(test)]
    fn expire_shared(&mut self, now_ms: u64) {
        let _ = self.save_unsaved();
        self.sync();
        self.expire(now_ms);
    }

    fn expire(&mut self, now_ms: u64) {
        self.prune(now_ms);
        if self.prune_pending
            && let Err(error) = self.persist()
        {
            if !self.prune_error_reported {
                tracing::warn!(%error, "could not persist pruned history; will retry");
            }
            self.prune_error_reported = true;
        }
    }

    fn prune(&mut self, now_ms: u64) -> bool {
        let mut changed = false;
        if let Some(cutoff) = self.retention.cutoff(now_ms)
            && self.entries.iter().any(|entry| entry.timestamp_ms < cutoff)
        {
            self.entries_mut()
                .retain(|entry| entry.timestamp_ms >= cutoff);
            changed = true;
        }
        if self.entries.len() > MAX_ENTRIES {
            let excess = self.entries.len() - MAX_ENTRIES;
            self.entries_mut().drain(..excess);
            changed = true;
        }
        let mut total: usize = self.entries.iter().map(HistoryEntry::text_bytes).sum();
        let mut remove = 0;
        while total > MAX_TOTAL_TEXT_BYTES && remove + 1 < self.entries.len() {
            total -= self.entries[remove].text_bytes();
            remove += 1;
        }
        if remove > 0 {
            self.entries_mut().drain(..remove);
            changed = true;
        }
        self.prune_pending |= changed;
        if self.defer_saves && changed {
            self.unsaved = true;
        }
        if changed {
            self.touch();
        }
        changed
    }

    /// A record's save: left for the history worker while one runs, so the
    /// paste that recorded it never waits on the file; saved now otherwise.
    fn save_record(&mut self) -> io::Result<()> {
        if !self.defer_saves {
            return self.persist();
        }
        self.touch();
        self.unsaved = true;
        Ok(())
    }

    fn preserve_corrupt(&self) {
        let backup = self.path.with_extension("json.corrupt");
        if let Err(error) = fs::rename(&self.path, &backup) {
            tracing::warn!(%error, "could not preserve the malformed history file");
        }
    }
}

pub use crate::desktop::events::now_ms;

fn truncated(text: &str, max_bytes: usize) -> String {
    text[..text.floor_char_boundary(max_bytes)].to_string()
}

#[cfg(unix)]
fn restrict_to_owner(file: &fs::File) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    file.set_permissions(fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn restrict_to_owner(_file: &fs::File) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::{Arc, mpsc};
    use std::time::UNIX_EPOCH;

    fn temp_path(name: &str) -> PathBuf {
        let directory =
            std::env::temp_dir().join(format!("hex-history-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory.join("history.json")
    }

    fn draft(text: &str) -> HistoryDraft {
        HistoryDraft {
            kind: HistoryKind::Dictation,
            raw_text: format!("raw {text}"),
            final_text: text.to_string(),
            application: Some("Zed".into()),
            processing: Some(HistoryProcessing {
                profile: "Messages".into(),
                latency_ms: 120,
                model: Some("anthropic/claude-haiku-4-5".into()),
                fallback: None,
            }),
            audio_ms: 900,
            inference_ms: 80,
            total_ms: 1_100,
            model: None,
        }
    }

    #[test]
    fn field_matching_agrees_with_full_lowercasing() {
        let fields = [
            "",
            "Hello World",
            "HELLO",
            "Zed",
            "Straße",
            "İstanbul",
            "ÉCOLE normale",
            "mixed ASCII then Ω",
        ];
        let queries = [
            "", "hello", "world", "o w", "ss", "straße", "i̇", "école", "ω", "zed!",
        ];
        let mut scratch = String::new();
        for field in fields {
            for query in queries {
                let needle = query.to_lowercase();
                assert_eq!(
                    field_contains(field, &needle, &mut scratch),
                    field.to_lowercase().contains(&needle),
                    "{field:?} / {query:?}"
                );
            }
        }
    }

    #[test]
    fn search_still_finds_raw_text_that_differs_from_the_final_text() {
        let path = temp_path("search-raw");
        let mut store = HistoryStore::open(path, HistoryRetention::Week, 0);
        let mut same = draft("Same Words");
        same.raw_text = same.final_text.clone();
        let same = store.record(same, 1_000).unwrap().unwrap();
        let rewritten = store.record(draft("Rewritten"), 2_000).unwrap().unwrap();
        let ids = |query: &str| -> Vec<u64> {
            store
                .search(query, 3_000)
                .iter()
                .map(|entry| entry.id)
                .collect()
        };
        assert_eq!(ids("same words"), [same]);
        assert_eq!(ids("RAW rewritten"), [rewritten]);
        assert_eq!(ids("no such phrase"), Vec::<u64>::new());
    }

    #[test]
    fn stores_in_two_processes_see_each_others_writes() {
        let path = temp_path("two-processes");
        let mut listener = HistoryStore::open(path.clone(), HistoryRetention::Week, 1_000);
        let mut window = HistoryStore::open(path.clone(), HistoryRetention::Week, 1_000);
        let first = listener.record(draft("first"), 1_000).unwrap().unwrap();

        window.sync();
        assert!(window.entry(first).is_some());
        window.delete(first).unwrap();

        listener.sync();
        let second = listener.record(draft("second"), 2_000).unwrap().unwrap();
        assert!(second > first);
        window.sync();
        assert!(window.entry(first).is_none(), "a deletion is never undone");
        assert!(window.entry(second).is_some());
    }

    #[test]
    fn expiry_in_a_stale_process_keeps_the_other_processes_writes() {
        let path = temp_path("stale-expiry");
        let day_ms = HistoryRetention::Day.max_age_ms().unwrap();
        let mut listener = HistoryStore::open(path.clone(), HistoryRetention::Day, 0);
        listener.record(draft("old"), 1_000).unwrap();
        listener.record(draft("kept"), 2_000).unwrap();
        let mut window = HistoryStore::open(path.clone(), HistoryRetention::Day, 2_000);
        let newer = listener.record(draft("newer"), 3_000).unwrap().unwrap();

        window.expire_shared(day_ms + 1_001);
        let saved = read_snapshot(&path).unwrap();
        let texts: Vec<_> = saved
            .iter()
            .map(|entry| entry.final_text.as_str())
            .collect();
        assert_eq!(texts, ["kept", "newer"]);
        assert!(window.entry(newer).is_some());

        window.clear().unwrap();
        listener.expire_shared(day_ms + 2_001);
        assert!(
            read_snapshot(&path).unwrap().is_empty(),
            "a clear stays cleared"
        );
    }

    #[test]
    fn revision_read_does_not_flush_a_deferred_save_on_the_caller_thread() {
        let path = temp_path("deferred-read");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Forever, 0);
        store.defer_saves = true;
        store.record(draft("fresh dictation"), 1_000).unwrap();
        assert!(
            store.unsaved,
            "record should remain deferred for the worker"
        );
        assert!(
            !path.exists(),
            "deferred record must not have written history.json yet"
        );
        store.sync_for_read();
        assert!(
            store.unsaved && !path.exists(),
            "UI read sync must not synchronously persist deferred records"
        );
        let revision = store.revision(1_000);
        assert!(revision > 0);
        assert!(store.unsaved && !path.exists());
    }

    #[test]
    fn the_revision_moves_only_when_a_search_could_change() {
        let path = temp_path("revision");
        let day_ms = HistoryRetention::Day.max_age_ms().unwrap();
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Day, 0);
        let moved = |store: &mut HistoryStore, now: u64, last: &mut u64| {
            let revision = store.revision(now);
            let changed = revision != *last;
            *last = revision;
            changed
        };
        let mut last = store.revision(0);
        assert!(!moved(&mut store, 0, &mut last), "nothing changed");

        let old = store.record(draft("old"), 1_000).unwrap().unwrap();
        assert!(moved(&mut store, 1_000, &mut last), "a record");
        store.record(draft("fresh"), 2_000).unwrap();
        assert!(moved(&mut store, 2_000, &mut last));
        assert!(!moved(&mut store, day_ms + 1_000, &mut last));

        assert!(
            moved(&mut store, day_ms + 1_001, &mut last),
            "time expired the oldest"
        );
        assert!(store.entry(old).is_none());

        let mut other = HistoryStore::open(path, HistoryRetention::Day, day_ms + 1_001);
        other.record(draft("elsewhere"), day_ms + 1_002).unwrap();
        store.sync();
        assert!(
            moved(&mut store, day_ms + 1_002, &mut last),
            "another process"
        );

        store
            .set_retention(HistoryRetention::Forever, day_ms + 1_002)
            .unwrap();
        assert!(moved(&mut store, day_ms + 1_002, &mut last), "retention");
        let id = store.entries().next().unwrap().id;
        store.delete(id).unwrap();
        assert!(moved(&mut store, day_ms + 1_002, &mut last), "a delete");
        assert!(!moved(&mut store, day_ms + 1_002, &mut last));
    }

    #[test]
    fn records_survive_reopen_with_monotonic_ids() {
        let path = temp_path("reopen");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Week, 1_000);
        let first = store.record(draft("first"), 1_000).unwrap().unwrap();
        let second = store.record(draft("second"), 2_000).unwrap().unwrap();
        assert!(second > first);
        store.delete(second).unwrap();

        let mut reopened = HistoryStore::open(path, HistoryRetention::Week, 2_500);
        assert_eq!(reopened.len(), 1);
        let third = reopened.record(draft("third"), 3_000).unwrap().unwrap();
        assert!(third > second, "deleted IDs are never reused");
        let texts: Vec<_> = reopened
            .entries()
            .map(|entry| entry.final_text.as_str())
            .collect();
        assert_eq!(texts, ["third", "first"]);
    }

    #[test]
    fn retention_prunes_expired_entries_on_open_and_write() {
        let path = temp_path("retention");
        let day_ms = 24 * 60 * 60 * 1_000;
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Day, 0);
        store.record(draft("old"), 1_000).unwrap();
        store.record(draft("fresh"), day_ms).unwrap();

        // A write one day later prunes the first entry exactly at the cutoff.
        store.record(draft("newest"), day_ms + 1_001).unwrap();
        let texts: Vec<_> = store
            .entries()
            .map(|entry| entry.final_text.as_str())
            .collect();
        assert_eq!(texts, ["newest", "fresh"]);

        let reopened = HistoryStore::open(path, HistoryRetention::Day, 2 * day_ms + 500);
        let texts: Vec<_> = reopened
            .entries()
            .map(|entry| entry.final_text.as_str())
            .collect();
        assert_eq!(texts, ["newest"]);
    }

    #[test]
    fn search_hides_expired_entries_before_the_next_idle_prune() {
        let path = temp_path("search-expiry");
        let day_ms = HistoryRetention::Day.max_age_ms().unwrap();
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Day, 0);
        store.record(draft("old"), 1_000).unwrap();
        store.record(draft("fresh"), 2_000).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(UNIX_EPOCH)
            .unwrap();

        assert_eq!(store.search("", day_ms + 1_000).len(), 2);
        assert!(store.search("old", day_ms + 1_001).is_empty());
        let matches = store.search("", day_ms + 1_001);
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].final_text, "fresh");
        assert_eq!(
            store.len(),
            2,
            "reads filter without writing on the UI thread"
        );
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), UNIX_EPOCH);
    }

    #[test]
    fn idle_worker_expires_entries_on_disk_without_recording_or_reading() {
        use std::sync::atomic::{AtomicU64, Ordering};

        let path = temp_path("idle-expiry");
        let day_ms = HistoryRetention::Day.max_age_ms().unwrap();
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Day, 0);
        store.record(draft("old"), 1_000).unwrap();
        store.record(draft("fresh"), 2_000).unwrap();
        let clock = Arc::new(AtomicU64::new(2_000));
        let worker_clock = Arc::clone(&clock);
        let (ticks, ticked) = mpsc::channel();
        let history = History::with_clock(store, Duration::from_millis(10), move || {
            let now = worker_clock.load(Ordering::SeqCst);
            let _ = ticks.send(now);
            now
        });
        let tick = |now| {
            clock.store(now, Ordering::SeqCst);
            while ticked.recv_timeout(Duration::from_secs(2)).unwrap() != now {}
            // The clock is sampled under the lock; acquiring it waits for that prune.
            drop(history.synced());
            history.flush();
        };
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(UNIX_EPOCH)
            .unwrap();

        tick(day_ms + 1_000);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), UNIX_EPOCH);

        tick(day_ms + 1_001);
        let saved: LoadedHistory = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.entries.len(), 1);
        assert_eq!(saved.entries[0].final_text, "fresh");

        tick(day_ms + 2_001);
        let saved: LoadedHistory = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(saved.entries.is_empty());
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(UNIX_EPOCH)
            .unwrap();
        tick(2 * day_ms);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), UNIX_EPOCH);
    }

    #[test]
    fn failed_expiry_persistence_retries_without_new_removals() {
        let path = temp_path("expiry-retry");
        let day_ms = HistoryRetention::Day.max_age_ms().unwrap();
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Day, 0);
        store.record(draft("old"), 1_000).unwrap();
        let temporary = path.with_extension("json.tmp");
        fs::create_dir(&temporary).unwrap();

        store.expire(day_ms + 1_001);
        assert!(store.entries.is_empty());
        assert!(store.prune_pending);
        assert!(store.prune_error_reported);
        let saved: LoadedHistory = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.entries.len(), 1);
        store.expire(day_ms + 1_002);
        assert!(store.prune_pending);
        assert!(store.prune_error_reported);

        fs::remove_dir(temporary).unwrap();
        store.expire(day_ms + 1_003);
        assert!(!store.prune_pending);
        assert!(!store.prune_error_reported);
        let saved: LoadedHistory = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(saved.entries.is_empty());
    }

    #[test]
    fn idle_worker_stops_when_the_last_history_handle_is_dropped() {
        let path = temp_path("worker-lifecycle");
        let store = HistoryStore::open(path, HistoryRetention::Day, 0);
        let (alive, stopped) = mpsc::channel::<()>();
        let history = History::with_clock(store, Duration::from_secs(24 * 60 * 60), move || {
            let _alive = &alive;
            0
        });
        let clone = history.clone();
        drop(history);
        assert_eq!(stopped.try_recv(), Err(mpsc::TryRecvError::Empty));

        drop(clone);
        assert_eq!(
            stopped.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected),
            "shutdown must wake the worker rather than wait for its timer"
        );
    }

    #[test]
    fn choosing_week_retention_from_month_keeps_entries_newer_than_a_week() {
        let day_ms = 24 * 60 * 60 * 1_000;
        let now = 30 * day_ms;
        let path = temp_path("month-to-week");
        let mut store = HistoryStore::open(path, HistoryRetention::Month, 0);
        store
            .record(draft("twenty days old"), now - 20 * day_ms)
            .unwrap();
        store
            .record(draft("two days old"), now - 2 * day_ms)
            .unwrap();

        store.set_retention(HistoryRetention::Week, now).unwrap();

        let texts: Vec<_> = store
            .entries()
            .map(|entry| entry.final_text.as_str())
            .collect();
        assert_eq!(texts, ["two days old"]);
    }

    #[test]
    fn off_records_nothing_but_preserves_existing_entries() {
        let path = temp_path("off");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Week, 1_000);
        store.record(draft("kept"), 1_000).unwrap();
        store.set_retention(HistoryRetention::Off, 1_500).unwrap();
        fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(UNIX_EPOCH)
            .unwrap();

        assert_eq!(store.record(draft("dropped"), 2_000).unwrap(), None);
        let later = HistoryRetention::Month.max_age_ms().unwrap() + 2_000;
        store.expire(later);
        assert_eq!(store.len(), 1);
        assert_eq!(store.search("kept", later).len(), 1);
        assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), UNIX_EPOCH);
    }

    #[test]
    fn hard_caps_bound_entries_and_text_regardless_of_retention() {
        let path = temp_path("caps");
        let mut store = HistoryStore::open(path, HistoryRetention::Forever, 0);
        store.record(draft("entry"), 0).unwrap();
        store.entries = std::sync::Arc::new(
            (0..MAX_ENTRIES + 5)
                .map(|id| HistoryEntry {
                    id: id as u64,
                    ..store.entries[0].clone()
                })
                .collect(),
        );
        store.prune(0);
        assert_eq!(store.len(), MAX_ENTRIES);
        assert_eq!(store.entries[0].id, 5, "the oldest entries are evicted");
        store.next_id = (MAX_ENTRIES + 5) as u64;

        let oversized = "x".repeat(MAX_TEXT_BYTES + 100);
        let id = store.record(draft(&oversized), 9_999_999).unwrap().unwrap();
        assert_eq!(store.entry(id).unwrap().final_text.len(), MAX_TEXT_BYTES);
    }

    #[test]
    fn total_text_bytes_evict_oldest_entries() {
        let path = temp_path("total-bytes");
        let mut store = HistoryStore::open(path, HistoryRetention::Forever, 0);
        let big = "y".repeat(MAX_TEXT_BYTES - 10);
        let per_entry = 2 * big.len() + 8;
        let fits = MAX_TOTAL_TEXT_BYTES / per_entry;
        store.record(draft(&big), 0).unwrap();
        store.entries = std::sync::Arc::new(
            (0..fits + 3)
                .map(|id| HistoryEntry {
                    id: id as u64,
                    ..store.entries[0].clone()
                })
                .collect(),
        );
        store.prune(0);
        let total: usize = store
            .entries()
            .map(|entry| entry.raw_text.len() + entry.final_text.len())
            .sum();
        assert!(total <= MAX_TOTAL_TEXT_BYTES);
        assert!(store.len() < fits + 3);
        assert!(
            store.entries[0].id > 0,
            "byte pressure also evicts oldest first"
        );
    }

    #[test]
    fn search_is_case_insensitive_across_text_application_and_profile() {
        let path = temp_path("search");
        let mut store = HistoryStore::open(path, HistoryRetention::Week, 0);
        store.record(draft("Hello World"), 1_000).unwrap();
        store.record(draft("other text"), 2_000).unwrap();

        assert_eq!(store.search("hello world", 2_000).len(), 1);
        assert_eq!(store.search("zed", 2_000).len(), 2);
        assert_eq!(store.search("messages", 2_000).len(), 2);
        assert_eq!(store.search("absent", 2_000).len(), 0);
        assert_eq!(
            store.search("  ", 2_000).len(),
            2,
            "blank queries list everything"
        );
    }

    #[test]
    fn paste_reuse_decides_what_the_picker_offers() {
        let path = temp_path("paste-reuse");
        let now = now_ms();
        let mut store = HistoryStore::open(path, HistoryRetention::Day, now);
        let dict_id = store.record(draft("dictated"), now).unwrap().unwrap();
        let raw_id = store
            .record(
                HistoryDraft {
                    kind: HistoryKind::Raw,
                    ..draft("raw")
                },
                now + 1,
            )
            .unwrap()
            .unwrap();
        let voice_action_id = store
            .record(
                HistoryDraft {
                    kind: HistoryKind::VoiceAction,
                    ..draft("action")
                },
                now + 3,
            )
            .unwrap()
            .unwrap();
        let printed_id = store
            .record(
                HistoryDraft {
                    kind: HistoryKind::Printed,
                    ..draft("printed")
                },
                now + 4,
            )
            .unwrap()
            .unwrap();

        let check = now + 5;
        let reusable = |id| store.reusable(store.entry(id).unwrap(), check);
        assert!(reusable(dict_id) && reusable(raw_id));
        assert!(!reusable(voice_action_id) && !reusable(printed_id));

        #[cfg(target_os = "macos")]
        {
            let picker_ids: Vec<_> = store
                .paste_rows(10, check)
                .into_iter()
                .map(|row| row.id)
                .collect();
            assert_eq!(
                picker_ids,
                [
                    paste_source::Id::Retained(raw_id),
                    paste_source::Id::Retained(dict_id),
                ]
            );
            assert_eq!(
                store.resolve_paste(paste_source::Id::Retained(voice_action_id), check),
                None
            );
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn failed_paste_appears_once_and_clear_invalidates_even_a_selected_session_row() {
        let path = temp_path("paste-source");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Day, 100);
        let older = store.record(draft("older"), 100).unwrap().unwrap();
        let before = fs::read(&path).unwrap();
        store.recover_paste(
            crate::dictation::paste_last::LastDictation::new("could not insert".into()),
            101,
        );
        let rows = store.paste_rows(8, 102);
        assert_eq!(rows.len(), 2);
        assert_eq!(
            store.resolve_paste(rows[0].id, 102),
            Some("could not insert")
        );
        assert_eq!(rows[1].id, paste_source::Id::Retained(older));
        assert_eq!(fs::read(&path).unwrap(), before);
        assert_eq!(
            HistoryStore::open(path, HistoryRetention::Day, 102)
                .paste_rows(8, 102)
                .len(),
            1
        );
        store.clear().unwrap();
        assert_eq!(store.resolve_paste(rows[0].id, 102), None);
    }

    #[test]
    fn clear_removes_everything_durably() {
        let path = temp_path("clear");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        store.record(draft("one"), 1_000).unwrap();
        store.record(draft("two"), 2_000).unwrap();
        store.clear().unwrap();

        assert_eq!(store.len(), 0);
        let reopened = HistoryStore::open(path, HistoryRetention::Week, 3_000);
        assert_eq!(reopened.len(), 0);
    }

    #[test]
    fn delete_many_removes_only_the_listed_entries() {
        let path = temp_path("delete-many");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        let first = store.record(draft("one"), 1_000).unwrap().unwrap();
        let second = store.record(draft("two"), 2_000).unwrap().unwrap();
        let third = store.record(draft("three"), 3_000).unwrap().unwrap();

        assert_eq!(
            store.delete_many(&[first, third, 9_999]).unwrap(),
            2,
            "only the listed entries that exist count"
        );
        assert_eq!(store.len(), 1);
        assert!(store.entry(first).is_none());
        assert!(store.entry(second).is_some());
        assert!(store.entry(third).is_none());
        assert_eq!(store.delete_many(&[9_999]).unwrap(), 0);
        assert_eq!(store.len(), 1);

        let reopened = HistoryStore::open(path, HistoryRetention::Week, 4_000);
        assert_eq!(reopened.len(), 1);
        assert!(reopened.entry(second).is_some());
    }

    #[test]
    fn failed_clear_and_delete_keep_entries_for_a_retry() {
        let path = temp_path("failed-clear");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        let first = store.record(draft("one"), 1_000).unwrap().unwrap();
        store.record(draft("two"), 2_000).unwrap();
        let temporary = path.with_extension("json.tmp");
        fs::create_dir(&temporary).unwrap();

        assert!(store.delete(first).is_err());
        assert!(store.delete_many(&[first]).is_err());
        assert!(store.clear().is_err());
        assert_eq!(store.len(), 2, "a failed save keeps the entries");
        assert_eq!(
            store
                .entries()
                .map(|entry| entry.final_text.as_str())
                .collect::<Vec<_>>(),
            ["two", "one"],
            "a failed save puts every removed entry back in place"
        );

        fs::remove_dir(temporary).unwrap();
        store.sync();
        assert!(store.delete(first).unwrap());
        store.clear().unwrap();
        let reopened = HistoryStore::open(path, HistoryRetention::Week, 3_000);
        assert_eq!(reopened.len(), 0);
    }

    #[test]
    fn malformed_files_are_preserved_and_recovered_from() {
        let path = temp_path("malformed");
        fs::write(&path, b"{ not json").unwrap();
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        assert_eq!(store.len(), 0);
        assert!(path.with_extension("json.corrupt").exists());

        store.record(draft("fresh"), 1_000).unwrap();
        let reopened = HistoryStore::open(path, HistoryRetention::Week, 2_000);
        assert_eq!(reopened.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn history_files_are_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let path = temp_path("permissions");
        let mut store = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        store.record(draft("private"), 1_000).unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn sync_does_not_flush_deferred_records_on_ui_reads_and_worker_backs_off_write_errors() {
        let path = temp_path("sync-deferred");
        let mut raw = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        raw.defer_saves = true;
        raw.record(draft("deferred"), 1_000).unwrap();
        assert!(raw.unsaved);

        // UI-side sync() must never write or fsync a deferred record.
        raw.sync();
        assert!(raw.unsaved);
        assert!(
            !path.exists(),
            "sync() must not write history.json synchronously"
        );

        // Block writes with a directory at .json.tmp and ensure repeated reads
        // never clear or drop the deferred record, then recover via worker.
        raw.defer_saves = false;
        let store = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        let temporary = path.with_extension("json.tmp");
        fs::create_dir_all(&temporary).unwrap();
        let history = History::with_clock(store, Duration::from_millis(40), || 2_000);
        history.record(draft("first")).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        // Repeated UI reads while write fails stay O(1) and preserve the entry.
        for _ in 0..5 {
            assert_eq!(history.search("").len(), 1);
        }
        assert!(!path.exists());

        // Once disk recovers, the backoff timer flushes the record without new writes.
        fs::remove_dir_all(&temporary).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !path.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(path.exists(), "background worker flushed after backoff");
        let saved: LoadedHistory = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved.entries.len(), 1);
        assert_eq!(saved.entries[0].final_text, "first");
    }

    #[test]
    fn truncation_respects_character_boundaries() {
        let text = "é".repeat(MAX_TEXT_BYTES);
        let truncated = truncated(&text, MAX_TEXT_BYTES);
        assert!(truncated.len() <= MAX_TEXT_BYTES);
        assert!(text.starts_with(&truncated));
    }
}
