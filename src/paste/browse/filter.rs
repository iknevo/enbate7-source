//! Which rows the open picker lists: a scope (all of them, or one kind) and
//! the words typed over it.

use std::sync::Arc;

use crate::paste::recent::{Entry, Id};

/// A kind of row the picker can narrow to.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Scope {
    #[default]
    All,
    Dictations,
    Annotations,
}

impl Scope {
    pub(crate) fn keeps(self, entry: &Entry) -> bool {
        let capture = matches!(entry.row.id, Id::Capture(_));
        match self {
            Self::All => true,
            Self::Dictations => !capture,
            Self::Annotations => capture,
        }
    }
}

/// The scopes worth offering for `rows`: All and Dictations always, then
/// Annotations while any row is one, so the filter never offers a kind with
/// nothing in it.
pub(crate) fn scopes(rows: &[Entry]) -> Arc<[Scope]> {
    let annotated = rows.iter().any(|entry| Scope::Annotations.keeps(entry));
    [Scope::All, Scope::Dictations]
        .into_iter()
        .chain(annotated.then_some(Scope::Annotations))
        .collect()
}

/// Whether `entry` holds every word of `query`, ignoring case: in its text
/// (either version) or the app it went to. An empty query keeps every row.
pub(crate) fn matches(entry: &Entry, query: &str) -> bool {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return true;
    }
    let detail = &entry.detail;
    let haystack = [
        Some(detail.text.as_str()),
        Some(entry.row.preview.as_str()),
        detail.raw_text.as_deref(),
        detail.application.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("\n")
    .to_lowercase();
    words.iter().all(|word| haystack.contains(word.as_str()))
}

/// The rows of `rows` that `scope` and `query` keep, in order.
pub(crate) fn keep(rows: &[Entry], scope: Scope, query: &str) -> Vec<Entry> {
    rows.iter()
        .filter(|entry| scope.keeps(entry) && matches(entry, query))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::paste_source;
    use crate::paste::recent::{Detail, Row};

    fn dictation(id: u64, text: &str, app: Option<&str>) -> Entry {
        Entry {
            row: Row {
                id: Id::Dictation(paste_source::Id::Retained(id)),
                preview: text.chars().take(100).collect(),
                ready_at: id,
            },
            detail: Detail {
                text: text.into(),
                application: app.map(str::to_owned),
                ..Detail::default()
            },
        }
    }

    /// Every word must match, in any case, anywhere in the text, either
    /// version, or the app's name.
    #[test]
    fn every_typed_word_matches_the_text_its_raw_version_or_its_app() {
        let mut entry = dictation(1, "Move the Launch review", Some("Slack"));
        entry.detail.raw_text = Some("um move the launch review uh".into());
        assert!(matches(&entry, ""));
        assert!(matches(&entry, "  "));
        assert!(matches(&entry, "launch"));
        assert!(matches(&entry, "REVIEW move"));
        assert!(matches(&entry, "slack launch"));
        assert!(matches(&entry, "uh"), "the raw transcript counts");
        assert!(!matches(&entry, "launch friday"));
    }

    /// Scopes split annotations from dictations, and only kinds the list
    /// holds are offered.
    #[test]
    fn scopes_offer_only_the_kinds_the_list_holds() {
        let rows = [
            dictation(3, "one", None),
            Entry::from(Row {
                id: Id::Capture(crate::capture_host::paste_source::Id::fixture(2)),
                preview: "two".into(),
                ready_at: 2,
            }),
        ];
        assert_eq!(
            &*scopes(&rows),
            [Scope::All, Scope::Dictations, Scope::Annotations]
        );
        assert_eq!(keep(&rows, Scope::Dictations, "").len(), 1);
        assert_eq!(keep(&rows, Scope::Annotations, "")[0].detail.text, "two");
        assert_eq!(keep(&rows, Scope::All, "o").len(), 2);
        assert_eq!(&*scopes(&rows[..1]), [Scope::All, Scope::Dictations]);
    }
}
