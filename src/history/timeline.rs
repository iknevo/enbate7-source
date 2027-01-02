//! A projection, not a payload store. The archive has more identities than
//! the paste command can accept. A library path is deliberately not a receipt.
use super::{History, HistoryEntry, paste_source as words};
use crate::capture_host::paste_source::{self as scrawls, Scope};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum PasteId {
    Capture(scrawls::Id),
    Dictation(words::Id),
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum Owner {
    File(PathBuf),
    Words(u64),
    Paste(PasteId),
}

#[derive(Clone)]
pub(crate) struct Row<I = PasteId> {
    pub ready_at: u64,
    pub id: I,
    pub preview: String,
}
impl Row<Owner> {
    pub fn words(e: &HistoryEntry, pasteable: bool) -> Self {
        Self {
            ready_at: e.timestamp_ms,
            id: if pasteable {
                Owner::Paste(PasteId::Dictation(words::Id::Retained(e.id)))
            } else {
                Owner::Words(e.id)
            },
            preview: e.final_text.chars().take(100).collect(),
        }
    }
    pub fn file(at: u64, path: &Path, receipt: Option<&scrawls::Id>) -> Self {
        Self {
            ready_at: at,
            id: receipt
                .map(|id| Owner::Paste(PasteId::Capture(id.clone())))
                .unwrap_or_else(|| Owner::File(path.into())),
            preview: String::new(),
        }
    }
    fn into_paste(self) -> Option<Row> {
        let Owner::Paste(id) = self.id else {
            return None;
        };
        Some(Row {
            id,
            ready_at: self.ready_at,
            preview: self.preview,
        })
    }
}
impl<I: Ord> Row<I> {
    pub fn order(&self, other: &Self) -> std::cmp::Ordering {
        other
            .ready_at
            .cmp(&self.ready_at)
            .then_with(|| other.id.cmp(&self.id))
    }
}

pub(crate) const MAX_MARKED: usize = 500;

pub fn marked(scope: &Scope<'_>, limit: usize, now: u64) -> impl Iterator<Item = Row<Owner>> {
    scope
        .rows(limit.min(MAX_MARKED), now)
        .into_iter()
        .map(|(id, ready_at, preview)| Row {
            id: Owner::Paste(PasteId::Capture(id)),
            ready_at,
            preview,
        })
}

/// The newest `limit` outputs that can be pasted again.
pub(crate) fn snapshot(
    history: &History,
    scope: Option<&Scope<'_>>,
    limit: usize,
    now: u64,
) -> Vec<Row> {
    if limit == 0 {
        return Vec::new();
    }
    let mut rows = history
        .paste_rows(limit, now)
        .into_iter()
        .map(|r| Row {
            id: Owner::Paste(PasteId::Dictation(r.id)),
            ready_at: r.ready_at,
            preview: r.preview,
        })
        .collect::<Vec<_>>();
    if let Some(scope) = scope {
        rows.extend(marked(scope, limit, now));
    }
    rows.sort_unstable_by(Row::order);
    rows.into_iter()
        .take(limit)
        .filter_map(Row::into_paste)
        .collect()
}
pub(crate) fn latest(history: &History, scope: Option<&Scope<'_>>, now: u64) -> Option<PasteId> {
    snapshot(history, scope, 1, now).pop().map(|r| r.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{HistoryRetention, HistoryStore, now_ms};
    #[test]
    fn paste_last_offers_the_newest_until_it_expires_or_history_is_off_or_cleared() {
        use crate::history::{HistoryDraft, HistoryKind};
        let root =
            std::env::temp_dir().join(format!("hex-timeline-{}-{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(&root).unwrap();
        let base = now_ms().saturating_sub(10_000);
        let mut store = HistoryStore::open(root.join("history.json"), HistoryRetention::Day, base);
        for i in 0..100u64 {
            store
                .record(
                    HistoryDraft {
                        kind: HistoryKind::Dictation,
                        raw_text: format!("entry {i}"),
                        final_text: format!("entry {i}"),
                        application: None,
                        processing: None,
                        audio_ms: 100,
                        inference_ms: 10,
                        total_ms: 20,
                        model: None,
                    },
                    base + i,
                )
                .unwrap();
        }
        let history = History::new(store);
        let now = now_ms();
        assert_eq!(snapshot(&history, None, 8, now).len(), 8);
        let Some(PasteId::Dictation(newest)) = latest(&history, None, now) else {
            panic!("the newest dictation pastes again");
        };
        let pastes = |at| history.resolve_paste(newest, at);
        assert_eq!(pastes(now).as_deref(), Some("entry 99"));
        assert!(pastes(now + 86_400_001).is_none());
        history.set_retention(HistoryRetention::Off).unwrap();
        assert!(pastes(now).is_none());
        history.set_retention(HistoryRetention::Day).unwrap();
        assert!(pastes(now).is_some());
        history.clear().unwrap();
        assert!(pastes(now).is_none());
        drop(history);
        std::fs::remove_dir_all(root).unwrap();
    }
}
