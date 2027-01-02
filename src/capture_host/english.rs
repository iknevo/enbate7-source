//! Enbate7: an annotation's words in English. Once it is written, and before it
//! is copied or sent, the same AI step dictations use rewrites what was said
//! over each picture. What was heard stays beside it in `heard.json`, and an
//! annotation whose rewrite fails keeps the words as they were heard.

use std::path::Path;

use annotate_capture::bundle::{MANIFEST, load_bundle_in, manifest_name, publish, replace_private};
use annotate_capture::model::{AnnotationBundle, TranscriptData, TranscriptSegment, WordTiming};
use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

/// The transcript before the AI wrote it.
const HEARD: &str = "heard.json";

/// What [`HEARD`] holds.
#[derive(Serialize, Deserialize)]
struct Heard {
    #[serde(flatten)]
    transcript: TranscriptData,
    /// What was heard over each picture. Worked out from the times instead, a
    /// sentence could move to a picture nobody spoke over. Files written
    /// by earlier versions don't have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    said: Option<Vec<Option<String>>>,
}

/// Writes the annotation at `bundle` in English, when dictations are too.
pub(super) fn write(bundle: &Path) {
    if !crate::app_paths::is_enbate7() {
        return;
    }
    let profiles = match profiles() {
        Ok(profiles) if profiles.rewrites() => profiles,
        Ok(_) => return,
        Err(error) => {
            tracing::warn!(
                error = format!("{error:#}"),
                "the annotation keeps its words as they were heard"
            );
            return;
        }
    };
    if let Err(error) = write_with(bundle, |parts| profiles.rewrite_parts(parts)) {
        tracing::warn!(
            error = crate::dictation::claude_code::for_log(&format!("{error:#}")),
            "the annotation keeps its words as they were heard"
        );
    }
}

/// The same AI settings dictations use.
#[cfg(target_os = "macos")]
#[allow(clippy::unnecessary_wraps)]
fn profiles() -> color_eyre::Result<crate::dictation::processor::Profiles> {
    Ok(crate::dictation::config::dictation_profiles())
}

/// The same AI settings dictations use. The listener owns the live ones on
/// Windows and Linux, so this reads the saved ones.
#[cfg(not(target_os = "macos"))]
fn profiles() -> color_eyre::Result<crate::dictation::processor::Profiles> {
    let settings = crate::app_settings::AppSettings::load()?;
    Ok(crate::dictation::processor::Profiles::from_settings(
        &settings.dictation_processing,
    ))
}

fn write_with(
    bundle: &Path,
    rewrite: impl FnOnce(&[String]) -> Result<Vec<String>, String>,
) -> Result<()> {
    if manifest_name(bundle) != Some(MANIFEST) {
        return Ok(());
    }
    let (dir, loaded) = load_bundle_in(None, bundle)?;
    write_loaded(&dir, loaded, rewrite)
}

fn write_loaded(
    dir: &Path,
    mut loaded: AnnotationBundle,
    rewrite: impl FnOnce(&[String]) -> Result<Vec<String>, String>,
) -> Result<()> {
    let parts = parts(&loaded);
    if parts.is_empty() {
        return Ok(());
    }
    let written = rewrite(&parts).map_err(anyhow::Error::msg)?;
    anyhow::ensure!(written.len() == parts.len(), "a part is missing");
    anyhow::ensure!(
        written.iter().any(|part| !part.trim().is_empty()),
        "nothing was written"
    );
    keep_heard(dir, &loaded)?;
    set_parts(&mut loaded, written);
    save(dir, &loaded)
}

/// Writes the words of `bundle`, and which picture each is under, as heard.
fn keep_heard(dir: &Path, bundle: &AnnotationBundle) -> Result<()> {
    let heard = Heard {
        transcript: bundle.transcript.clone(),
        said: Some(bundle.keyframes.iter().map(|f| f.said.clone()).collect()),
    };
    replace_private(&dir.join(HEARD), &serde_json::to_vec(&heard)?)
}

fn read_heard(bundle: &Path) -> Option<Heard> {
    serde_json::from_slice(&std::fs::read(bundle.join(HEARD)).ok()?).ok()
}

/// What was heard, when the annotation says something else now.
pub(crate) fn heard(bundle: &Path) -> Option<String> {
    let heard = read_heard(bundle)?;
    let text = heard.transcript.text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// The annotation at `bundle` as it was before the AI wrote it, each picture
/// with the words heard over it.
fn as_heard(bundle: &Path) -> Result<(std::path::PathBuf, AnnotationBundle)> {
    anyhow::ensure!(
        manifest_name(bundle) == Some(MANIFEST),
        "Older annotations can't be changed"
    );
    let (dir, mut loaded) = load_bundle_in(None, bundle)?;
    let heard = read_heard(&dir).context("What was heard is gone")?;
    loaded.transcript = heard.transcript;
    let said = heard
        .said
        .filter(|said| said.len() == loaded.keyframes.len())
        .unwrap_or_else(|| {
            let times: Vec<u64> = loaded.keyframes.iter().map(|frame| frame.t).collect();
            annotate_capture::keyframes::said_per_keyframe(&times, &[], &loaded.transcript)
        });
    for (frame, said) in loaded.keyframes.iter_mut().zip(said) {
        frame.said = said;
    }
    Ok((dir, loaded))
}

/// Puts a word right wherever it was heard. [`rewrite_heard`] then writes the
/// annotation again from it.
pub(crate) fn fix_heard(bundle: &Path, replace: impl Fn(&str) -> String) -> Result<()> {
    let (dir, mut loaded) = as_heard(bundle)?;
    fix_parts(&mut loaded, replace);
    keep_heard(&dir, &loaded)?;
    // The lists read an annotation again only once its manifest is newer.
    let (dir, written) = load_bundle_in(None, bundle)?;
    save(&dir, &written)
}

/// Writes the annotation again from what was heard, and returns its words.
pub(crate) fn rewrite_heard(
    bundle: &Path,
    rewrite: impl FnOnce(&[String]) -> Result<Vec<String>, String>,
) -> Result<String> {
    let (dir, loaded) = as_heard(bundle)?;
    write_loaded(&dir, loaded, rewrite)?;
    let (_, written) = load_bundle_in(None, bundle)?;
    Ok(written.transcript.text.trim().to_owned())
}

/// Puts a word right wherever the annotation says it.
pub(crate) fn fix(bundle: &Path, replace: impl Fn(&str) -> String) -> Result<()> {
    anyhow::ensure!(
        manifest_name(bundle) == Some(MANIFEST),
        "Older annotations can't be changed"
    );
    let (dir, mut loaded) = load_bundle_in(None, bundle)?;
    if !fix_parts(&mut loaded, replace) {
        return Ok(());
    }
    save(&dir, &loaded)
}

fn save(dir: &Path, bundle: &AnnotationBundle) -> Result<()> {
    publish(dir, bundle)?;
    replace_private(
        &dir.join("summary.md"),
        annotate_capture::sketch::summary_markdown(bundle, dir).as_bytes(),
    )
}

fn spoken(said: &Option<String>) -> bool {
    said.as_deref().is_some_and(|said| !said.trim().is_empty())
}

/// What was said over each picture that has words, or all of it when no
/// picture has any.
fn parts(bundle: &AnnotationBundle) -> Vec<String> {
    let said: Vec<String> = bundle
        .keyframes
        .iter()
        .filter(|frame| spoken(&frame.said))
        .filter_map(|frame| frame.said.clone())
        .collect();
    if !said.is_empty() {
        return said;
    }
    let text = bundle.transcript.text.trim();
    if text.is_empty() {
        Vec::new()
    } else {
        vec![text.to_owned()]
    }
}

/// Puts a word right in [`parts`], and says whether any had it. The words
/// that stay keep the times they were said at.
fn fix_parts(bundle: &mut AnnotationBundle, replace: impl Fn(&str) -> String) -> bool {
    let before = parts(bundle);
    let fixed: Vec<String> = before.iter().map(|part| replace(part)).collect();
    if fixed == before {
        return false;
    }
    let heard = bundle.transcript.clone();
    let words = retimed(&heard.words, &before, &fixed);
    set_parts(bundle, fixed);
    if let Some(words) = words {
        bundle.transcript.segments = resegmented(&heard.segments, &words);
        bundle.transcript.words = words;
        bundle.transcript.estimated = heard.estimated;
    }
    true
}

/// The times of the words of `fixed`, from those of `before`, or `None`
/// when `words` aren't the words of `before`.
fn retimed(
    mut words: &[WordTiming],
    before: &[String],
    fixed: &[String],
) -> Option<Vec<WordTiming>> {
    let letters = |text: &str| text.split_whitespace().collect::<String>();
    let mut timed = Vec::new();
    for (before, fixed) in before.iter().zip(fixed) {
        let whole = letters(before);
        let (mut left, mut count) = (whole.as_str(), 0);
        while !left.is_empty() {
            left = left.strip_prefix(letters(&words.get(count)?.text).as_str())?;
            count += 1;
        }
        let (own, rest) = words.split_at(count);
        words = rest;
        timed.extend(retimed_part(own, fixed));
    }
    words
        .iter()
        .all(|word| word.text.trim().is_empty())
        .then_some(timed)
}

/// `retimed` for one part: new words take the time of those they replace.
fn retimed_part(own: &[WordTiming], fixed: &str) -> Vec<WordTiming> {
    let new: Vec<&str> = fixed.split_whitespace().collect();
    let mut timed = Vec::new();
    let (mut old_at, mut new_at) = (0, 0);
    loop {
        // The nearest word that is the same again.
        let (old_left, new_left) = (own.len() - old_at, new.len() - new_at);
        let same = (0..old_left + new_left).find_map(|away| {
            (0..=away)
                .map(|old| (old_at + old, new_at + away - old))
                .find(|&(old, to)| {
                    old < own.len() && to < new.len() && own[old].text.trim() == new[to]
                })
        });
        let (old, to) = same.unwrap_or((own.len(), new.len()));
        if new_at < to {
            let (start, end) = match &own[old_at..old] {
                [] => {
                    // A word more, in the pause between its neighbours.
                    let next = own.get(old).map(|word| word.t0);
                    let last = own[..old].last().map(|word| word.t1);
                    let start = last.or(next).unwrap_or(0);
                    (start, next.unwrap_or(start))
                }
                replaced => (replaced[0].t0, replaced[replaced.len() - 1].t1),
            };
            let words = new[new_at..to].join(" ");
            timed.extend(annotate_capture::transcribe::spread_words(&words, start, end).1);
        }
        if same.is_none() {
            return timed;
        }
        timed.push(own[old].clone());
        (old_at, new_at) = (old + 1, to + 1);
    }
}

/// `segments` where they were, each with the `words` said during it now.
fn resegmented(segments: &[TranscriptSegment], words: &[WordTiming]) -> Vec<TranscriptSegment> {
    segments
        .iter()
        .enumerate()
        .filter_map(|(index, segment)| {
            let from = if index == 0 { 0 } else { segment.t0 };
            let to = segments.get(index + 1).map_or(u64::MAX, |next| next.t0);
            let text = words
                .iter()
                .filter(|word| (from..to).contains(&word.t0))
                .map(|word| word.text.trim())
                .collect::<Vec<_>>()
                .join(" ");
            (!text.is_empty()).then(|| TranscriptSegment {
                text,
                ..segment.clone()
            })
        })
        .collect()
}

/// Replaces [`parts`], each spread over the time its own words took.
fn set_parts(bundle: &mut AnnotationBundle, parts: Vec<String>) {
    let words = &bundle.transcript.words;
    let first = words.first().map_or(0, |word| word.t0);
    let last = words.last().map_or(bundle.duration_ms, |word| word.t1);
    let mut starts: Vec<u64> = bundle
        .keyframes
        .iter()
        .filter(|frame| spoken(&frame.said))
        .map(|frame| frame.t.clamp(first, last.max(first)))
        .collect();
    if starts.is_empty() {
        starts.push(first);
    }
    starts[0] = first;
    let (mut segments, mut timed) = (Vec::new(), Vec::new());
    for (index, part) in parts.iter().enumerate() {
        // A sentence runs on over the parts left empty after it.
        let end = parts
            .iter()
            .zip(&starts)
            .skip(index + 1)
            .find(|(part, _)| !part.trim().is_empty())
            .map_or(last, |(_, start)| *start);
        let (more, words) = annotate_capture::transcribe::spread_words(part, starts[index], end);
        segments.extend(more);
        timed.extend(words);
    }
    let text = parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let frames = bundle
        .keyframes
        .iter_mut()
        .filter(|frame| spoken(&frame.said));
    for (frame, part) in frames.zip(parts) {
        frame.said = (!part.trim().is_empty()).then_some(part);
    }
    bundle.transcript.text = text;
    bundle.transcript.segments = segments;
    bundle.transcript.words = timed;
    bundle.transcript.estimated = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "enbate7-english-{name}-{}.hexannotation",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let frame = |index: usize, t: u64, said: Option<&str>| {
            serde_json::json!({"index": index, "t": t, "reason": "start",
                "file": format!("frames/{index}.png"), "event": "start", "said": said})
        };
        let word =
            |t0: u64, text: &str| serde_json::json!({"t0": t0, "t1": t0 + 500, "text": text});
        let manifest = serde_json::json!({"formatVersion": 1, "annotation": {
            "version": 1, "id": name, "createdAtMs": 1, "durationMs": 9000,
            "target": {"mode": "display", "displayId": 1, "frame": {"x": 0, "y": 0, "width": 1, "height": 1, "scale": 2}},
            "transcript": {"source": "hex", "text": "الزرار ده كبير صغره", "segments": [],
                "words": [word(1000, "الزرار"), word(2000, "ده"), word(3000, "كبير"), word(6000, "صغره")]},
            "strokes": [], "marks": [], "events": [], "contactSheet": "contact-sheet.webp",
            "keyframes": [frame(1, 0, Some("الزرار ده كبير")), frame(2, 4000, None), frame(3, 5000, Some("صغره"))]
        }});
        std::fs::write(dir.join(MANIFEST), manifest.to_string()).unwrap();
        dir
    }

    #[test]
    fn each_picture_keeps_its_own_words_in_english() {
        let dir = bundle("parts");
        write_with(&dir, |parts| {
            assert_eq!(parts, ["الزرار ده كبير", "صغره"]);
            Ok(vec![
                "This button is big.".into(),
                "Make it smaller.".into(),
            ])
        })
        .unwrap();
        let (_, written) = load_bundle_in(None, &dir).unwrap();
        assert_eq!(
            written.transcript.text,
            "This button is big. Make it smaller."
        );
        let said: Vec<_> = written
            .keyframes
            .iter()
            .map(|f| f.said.as_deref())
            .collect();
        assert_eq!(
            said,
            [Some("This button is big."), None, Some("Make it smaller.")]
        );
        let words = &written.transcript.words;
        assert_eq!((words[0].t0, words.last().unwrap().t1), (1000, 6500));
        assert_eq!(words.iter().find(|w| w.text == "Make").unwrap().t0, 5000);
        let summary = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(summary.contains("“Make it smaller.”"), "{summary}");
        assert!(!summary.contains("الزرار"), "{summary}");
        assert_eq!(heard(&dir).as_deref(), Some("الزرار ده كبير صغره"));

        fix(&dir, |part| part.replace("button", "switch")).unwrap();
        let (_, fixed) = load_bundle_in(None, &dir).unwrap();
        assert_eq!(
            fixed.transcript.text,
            "This switch is big. Make it smaller."
        );
        assert!(heard(&dir).is_some(), "what was heard stays");

        // A word heard wrong is put right there, and written again from it.
        fix_heard(&dir, |part| part.replace("كبير", "عريض")).unwrap();
        assert_eq!(heard(&dir).as_deref(), Some("الزرار ده عريض صغره"));
        let (_, kept) = load_bundle_in(None, &dir).unwrap();
        assert_eq!(kept.transcript.text, fixed.transcript.text);
        assert!(rewrite_heard(&dir, |_| Err("no answer".into())).is_err());
        let words = rewrite_heard(&dir, |parts| {
            assert_eq!(parts, ["الزرار ده عريض", "صغره"]);
            Ok(vec!["This button is wide.".into(), "Shrink it.".into()])
        })
        .unwrap();
        assert_eq!(words, "This button is wide. Shrink it.");
        assert_eq!(heard(&dir).as_deref(), Some("الزرار ده عريض صغره"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// What each picture says in the manifest at `dir`.
    fn said(dir: &Path) -> Vec<Option<String>> {
        let (_, written) = load_bundle_in(None, dir).unwrap();
        written.keyframes.into_iter().map(|f| f.said).collect()
    }

    /// The silent picture at 4 s is between two spoken ones: fixing what was
    /// heard, however often, must not hand it the first one's sentence.
    #[test]
    fn a_word_fixed_twice_stays_under_its_own_picture() {
        let dir = bundle("twice");
        let english = |first: &str| Ok(vec![first.to_owned(), "Make it smaller.".into()]);
        write_with(&dir, |_| english("This button is big.")).unwrap();
        for (from, to) in [("كبير", "عريض"), ("عريض", "واسع جدا")] {
            fix_heard(&dir, |part| part.replace(from, to)).unwrap();
            rewrite_heard(&dir, |parts| {
                assert_eq!(parts, [format!("الزرار ده {to}").as_str(), "صغره"]);
                english(to)
            })
            .unwrap();
            assert_eq!(
                said(&dir),
                [Some(to.to_owned()), None, Some("Make it smaller.".into())]
            );
        }
        let summary = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        let first = summary.find("“واسع جدا”").unwrap();
        assert!(first < summary.find("#2 (0:04)").unwrap(), "{summary}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn fixing_a_word_keeps_when_the_others_were_said() {
        let dir = bundle("times");
        let times = |dir: &Path| {
            let (_, written) = load_bundle_in(None, dir).unwrap();
            let words = written.transcript.words;
            (
                written.transcript.estimated,
                words
                    .into_iter()
                    .map(|word| (word.t0, word.t1, word.text))
                    .collect::<Vec<_>>(),
            )
        };
        let word = |t0: u64, t1: u64, text: &str| (t0, t1, text.to_owned());
        fix(&dir, |part| part.replace("ده", "دي")).unwrap();
        let (estimated, words) = times(&dir);
        assert!(!estimated);
        assert_eq!(
            words,
            [
                word(1000, 1500, "الزرار"),
                word(2000, 2500, "دي"),
                word(3000, 3500, "كبير"),
                word(6000, 6500, "صغره"),
            ]
        );
        // Two words where one was take the time it took, and a word that
        // went takes its time with it.
        fix(&dir, |part| {
            part.replace("دي", "ده كان").replace("كبير", "")
        })
        .unwrap();
        let (_, words) = times(&dir);
        assert_eq!(words[0], word(1000, 1500, "الزرار"));
        assert_eq!((words[1].0, words[2].1), (2000, 3500));
        assert_eq!(words[3], word(6000, 6500, "صغره"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A sentence cut by a click is whole in the part it starts in, lasts
    /// until the end, and the picture after it still says what was done.
    #[test]
    fn a_sentence_runs_on_over_the_next_picture() {
        let dir = bundle("whole");
        let whole = "This button is big, so make it smaller.";
        write_with(&dir, |_| Ok(vec![whole.into(), String::new()])).unwrap();
        let (_, written) = load_bundle_in(None, &dir).unwrap();
        assert_eq!(written.transcript.text, whole);
        assert_eq!(written.keyframes[0].said.as_deref(), Some(whole));
        assert_eq!(written.keyframes[2].said, None);
        assert_eq!(written.transcript.words.last().unwrap().t1, 6500);
        let summary = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(summary.contains("#3 (0:05)"), "{summary}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_rewrite_changes_nothing() {
        let dir = bundle("failed");
        let before = std::fs::read(dir.join(MANIFEST)).unwrap();
        for outcome in [Err("no answer".to_owned()), Ok(vec!["One".to_owned()])] {
            let mut asked = false;
            let written = write_with(&dir, |_| {
                asked = true;
                outcome
            });
            assert!(written.is_err() && asked);
        }
        assert_eq!(std::fs::read(dir.join(MANIFEST)).unwrap(), before);
        assert_eq!(heard(&dir), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
