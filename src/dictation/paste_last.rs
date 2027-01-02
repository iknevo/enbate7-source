//! The last completed dictation Paste Last reinserts.
//!
//! A dictation History kept also remembers its entry, so a Replace or Use
//! this version on that entry changes what Paste Last reinserts, as the
//! macOS picker does.

/// The last completed dictation Paste Last can reinsert.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LastDictation {
    text: String,
    /// The History entry that kept this dictation, if one did.
    entry: Option<u64>,
}

impl LastDictation {
    pub fn new(text: String) -> Self {
        Self { text, entry: None }
    }

    /// The same dictation, kept by History entry `entry`.
    pub fn kept_as(mut self, entry: Option<u64>) -> Self {
        self.entry = entry;
        self
    }

    /// The History entry that kept this dictation, if one did.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn entry(&self) -> Option<u64> {
        self.entry
    }

    /// What to reinsert once History's entry reads `current`: its text when
    /// a Replace or Use this version changed it, else what was kept.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn following(&self, current: Option<&str>) -> Self {
        match current {
            Some(current) if current != self.text => Self {
                text: current.to_owned(),
                entry: self.entry,
            },
            _ => self.clone(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_replaced_entry_reinserts_its_new_text() {
        let last = LastDictation::new("we ship friday".to_owned()).kept_as(Some(7));
        let replaced = last.following(Some("we ship Thursday"));
        assert_eq!(replaced.text(), "we ship Thursday");
        assert_eq!(replaced.entry(), Some(7));
        // Use this version back to the original pastes what was kept,
        // and an entry History no longer has changes nothing.
        assert_eq!(last.following(Some(last.text())), last);
        assert_eq!(last.following(None), last);
    }
}
