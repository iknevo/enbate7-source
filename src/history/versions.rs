//! An entry's earlier texts: Fix a word keeps the text it changes, newest
//! first and at most [`MAX_VERSIONS`], so the fix can be undone. Versions live
//! in the entry, so they count toward History's text cap and leave with it.

use serde::{Deserialize, Serialize};

use super::{HistoryEntry, HistoryProcessing, MAX_TEXT_BYTES, truncated};

/// How many earlier transcripts an entry keeps.
pub const MAX_VERSIONS: usize = 5;

/// One earlier transcript of an entry.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct HistoryVersion {
    pub raw_text: String,
    pub final_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub processing: Option<HistoryProcessing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// When this transcript was made.
    pub timestamp_ms: u64,
}

impl HistoryVersion {
    pub(super) fn text_bytes(&self) -> usize {
        self.raw_text.len() + self.final_text.len()
    }
}

impl HistoryEntry {
    /// The entry's current transcript as a version.
    fn current(&self) -> HistoryVersion {
        HistoryVersion {
            raw_text: self.raw_text.clone(),
            final_text: self.final_text.clone(),
            processing: self.processing.clone(),
            model: self.model.clone(),
            timestamp_ms: self.text_ms.unwrap_or(self.timestamp_ms),
        }
    }

    fn adopt(&mut self, version: HistoryVersion) {
        self.raw_text = version.raw_text;
        self.final_text = version.final_text;
        self.processing = version.processing;
        self.model = version.model;
        self.text_ms = (version.timestamp_ms != self.timestamp_ms).then_some(version.timestamp_ms);
    }

    fn push(&mut self, version: HistoryVersion) {
        self.versions.insert(0, version);
        self.versions.truncate(MAX_VERSIONS);
    }

    /// A word was fixed in `raw` or `text`; what they were becomes the newest
    /// version. The same models made them, so their records stay. False when
    /// neither changed.
    pub fn fix(&mut self, raw: &str, text: &str, now_ms: u64) -> bool {
        let raw = truncated(raw, MAX_TEXT_BYTES);
        let text = truncated(text, MAX_TEXT_BYTES);
        if raw == self.raw_text && text == self.final_text {
            return false;
        }
        let previous = self.current();
        self.push(previous);
        self.raw_text = raw;
        self.final_text = text;
        self.text_ms = Some(now_ms);
        true
    }

    /// Takes the last [`fix`](Self::fix) back: the version it kept becomes the
    /// text again. It keeps no version of the text that goes, which was never
    /// wanted and would take the place of an older one. `raw` is the transcript the fix left: false, and nothing
    /// changes, when another has replaced it.
    pub fn undo_fix(&mut self, raw: &str) -> bool {
        if self.versions.is_empty() || self.raw_text != truncated(raw, MAX_TEXT_BYTES) {
            return false;
        }
        let before = self.versions.remove(0);
        self.adopt(before);
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;
    use crate::history::{History, HistoryDraft, HistoryKind, HistoryRetention, HistoryStore};

    fn store(name: &str) -> (std::path::PathBuf, HistoryStore) {
        let directory = std::env::temp_dir().join(format!(
            "hex-history-versions-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("history.json");
        let store = HistoryStore::open(path.clone(), HistoryRetention::Week, 0);
        (path, store)
    }

    fn draft(text: &str) -> HistoryDraft {
        HistoryDraft {
            kind: HistoryKind::Dictation,
            raw_text: format!("raw {text}"),
            final_text: text.into(),
            application: None,
            processing: None,
            audio_ms: 900,
            inference_ms: 80,
            total_ms: 1_100,
            model: Some("Parakeet v3".into()),
        }
    }

    #[test]
    fn a_fixed_word_and_the_sentence_made_from_it_keep_one_version_to_go_back_to() {
        let (_, mut store) = store("fix");
        // History reads the real clock, so the entry is from now.
        let now = crate::history::now_ms();
        let id = store.record(draft("first"), now).unwrap().unwrap();
        let history = History::new(store);
        let entry = || history.search("").remove(0);
        let before = entry();

        // A fix, the sentence written again from it, then Try again.
        let rewrite = |text: &str, cancelled: bool| {
            let cancelled = AtomicBool::new(cancelled);
            history.rewrite_text(id, "raw fixed", text, &cancelled)
        };
        assert!(history.fix_text(id, "raw fixed", "first").unwrap());
        assert!(rewrite("fixed", false).unwrap());
        assert!(rewrite("fixed again", false).unwrap());
        assert!(!rewrite("too late", true).unwrap());
        let after = entry();
        assert_eq!(after.final_text, "fixed again");
        assert_eq!(after.model, before.model, "the same model heard it");
        let earlier: Vec<_> = after
            .versions
            .iter()
            .map(|version| (version.raw_text.as_str(), version.final_text.as_str()))
            .collect();
        assert_eq!(earlier, [("raw first", "first")]);

        // One that changes nothing leaves nothing to go back to.
        assert!(!history.fix_text(id, "raw fixed", "fixed again").unwrap());
        assert_eq!(entry().versions.len(), 1);

        assert!(history.undo_fix(id, "raw fixed").unwrap());
        assert_eq!(entry(), before);

        for n in 0..MAX_VERSIONS + 2 {
            history.fix_text(id, "raw", &format!("fix {n}")).unwrap();
        }
        assert_eq!(entry().versions.len(), MAX_VERSIONS);
    }

    #[test]
    fn an_undone_fix_leaves_no_version_of_itself() {
        let (_, mut store) = store("undo");
        let now = crate::history::now_ms();
        let id = store.record(draft("first"), now).unwrap().unwrap();
        let history = History::new(store);
        let entry = || history.entry(id).unwrap();
        assert!(
            !history.undo_fix(id, "raw first").unwrap(),
            "nothing to undo"
        );

        history.fix_text(id, "raw once", "once").unwrap();
        let once = entry();
        for _ in 0..MAX_VERSIONS + 1 {
            history.fix_text(id, "raw twice", "twice").unwrap();
            assert!(history.undo_fix(id, "raw twice").unwrap());
            assert_eq!(entry(), once, "the first fix and its version stay");
        }
        // A text that has replaced the fixed one since stays.
        assert!(!history.undo_fix(id, "raw twice").unwrap());
        assert_eq!(entry(), once);
        assert!(history.undo_fix(id, "raw once").unwrap());
        assert_eq!(entry().final_text, "first");
        assert_eq!((entry().text_ms, entry().versions.len()), (None, 0));
    }

    #[test]
    fn an_entry_keeps_at_most_five_versions_and_clear_removes_them() {
        let (path, mut store) = store("bounded");
        let id = store.record(draft("v0"), 1_000).unwrap().unwrap();
        for n in 1..=MAX_VERSIONS + 2 {
            store
                .fix_text(id, "raw", &format!("v{n}"), 1_000 + n as u64)
                .unwrap();
        }
        let entry = store.entry(id).unwrap();
        assert_eq!(entry.final_text, format!("v{}", MAX_VERSIONS + 2));
        let earlier: Vec<_> = entry
            .versions
            .iter()
            .map(|version| version.final_text.clone())
            .collect();
        assert_eq!(earlier, ["v6", "v5", "v4", "v3", "v2"]);

        store.clear().unwrap();
        assert!(
            !std::fs::read_to_string(&path).unwrap().contains("versions"),
            "clearing History removes the versions"
        );
    }

    #[test]
    fn versions_count_toward_the_text_cap() {
        let (_, mut store) = store("cap");
        let id = store.record(draft("short"), 1_000).unwrap().unwrap();
        let before = store.entry(id).unwrap().text_bytes();
        let long = "x".repeat(MAX_TEXT_BYTES + 10);
        store.fix_text(id, &long, &long, 2_000).unwrap();
        let entry = store.entry(id).unwrap();
        assert_eq!(entry.final_text.len(), MAX_TEXT_BYTES);
        assert_eq!(entry.text_bytes(), 2 * MAX_TEXT_BYTES + before);
    }
}
