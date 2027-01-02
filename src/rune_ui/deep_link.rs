//! Links that open the window on a page: `hex://settings/<pane>`
//! (`hex-test://` in a test build).

use rune::Tx;

use super::{Pane, Ui};

/// Longer links are ignored: they come from outside Enbate7.
const MAX_LINK: usize = 2048;

/// The scheme this build registers: a test build's never opens the real Enbate7.
pub(crate) fn scheme() -> &'static str {
    if crate::app_paths::is_enbate7() {
        "enbate7"
    } else {
        "hex"
    }
}

fn percent_decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if bytes[i] == b'%'
            && let (Some(&high), Some(&low)) = (bytes.get(i + 1), bytes.get(i + 2))
            && let (Some(high), Some(low)) = (hex(high), hex(low))
        {
            out.push((high * 16 + low) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Where a link opens the window: a main pane, by its link name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target(String);

/// The main panes a `hex://settings/<pane>` link names.
const PANES: &[(&str, Pane)] = &[
    ("general", Pane::General),
    ("output", Pane::Output),
    ("history", Pane::History),
    #[cfg(hex_capture)]
    ("annotate", Pane::Annotate),
];

/// Reads `scheme://settings/<pane>`. `None` means it is not one of these (a story link, or not ours), for the caller
/// to read another way.
pub(crate) fn parse(link: &str, scheme: &str) -> Option<Result<Target, String>> {
    if link.len() > MAX_LINK {
        return None;
    }
    let url = url::Url::parse(link).ok()?;
    if url.scheme() != scheme {
        return None;
    }
    if url.host_str()? != "settings" {
        return None;
    }
    let segments: Option<Vec<String>> = url
        .path_segments()
        .into_iter()
        .flatten()
        .filter(|segment| !segment.is_empty())
        .map(percent_decode)
        .collect();
    let Some(segments) = segments else {
        return Some(Err("the link isn't valid UTF-8".into()));
    };
    let name = segments.join("/").to_ascii_lowercase();
    Some(if name.is_empty() {
        Err("the link names no settings pane".into())
    } else {
        Ok(Target(name))
    })
}

/// Opens the window's page for `target`; the caller brings the window forward.
pub(crate) fn open(ui: &mut Ui, target: Target, tx: &mut Tx) {
    let Target(name) = target;
    let pane = PANES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, p)| *p);
    match pane {
        Some(pane) if pane.shown(ui) => {
            super::show(ui, super::Destination::Settings, tx);
            ui.select_pane(pane, tx);
        }
        _ => {
            tracing::warn!(pane = %name, "a settings link named no pane this Enbate7 shows");
            super::show(ui, super::Destination::Settings, tx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(link: &str) -> Option<Result<Target, String>> {
        parse(link, "hex")
    }

    #[test]
    fn reads_settings_links() {
        assert_eq!(
            read("hex://settings/history"),
            Some(Ok(Target("history".into())))
        );
        assert!(matches!(read("hex://settings"), Some(Err(_))));
        assert!(matches!(read("hex://settings/%FF"), Some(Err(_))));
    }

    #[test]
    fn leaves_other_links_alone() {
        for other in [
            "hex://story/hud/processing",
            "hex-test://settings/general",
            "https://settings/general",
            "hex://elsewhere",
            "not a link",
            "",
        ] {
            assert_eq!(read(other), None, "{other}");
        }
        let long = format!("hex://settings/{}", "a".repeat(MAX_LINK));
        assert_eq!(read(&long), None);
    }

    #[cfg(hex_capture)]
    #[test]
    fn the_annotate_link_opens_its_pane() {
        let mut rt = crate::rune_ui::accessibility_tests::runtime("mac-scrawl");
        rt.update(|ui, tx| open(ui, Target("annotate".into()), tx));
        assert_eq!(rt.state.pane, Pane::Annotate);
    }

    #[test]
    fn every_pane_name_is_distinct() {
        let mut names: Vec<_> = PANES.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), PANES.len());
    }
}
