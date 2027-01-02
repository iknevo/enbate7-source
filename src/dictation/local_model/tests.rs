use super::*;
use crate::dictation::claude_code::ENGLISH_PROMPT;

const DICTATION: &str = "Foreground application: Notes\nBrowser host: none\n\nRaw transcript:\n<transcript>\nالسعر خمستاشر جنيه\n</transcript>";

#[test]
fn only_the_spoken_words_get_their_numbers_in_digits() {
    let vocabulary = "Vocabulary: خمستاشر\n\n";
    let written = with_digits(&format!("{vocabulary}{DICTATION}"));
    assert!(written.starts_with(vocabulary));
    assert!(written.ends_with("<transcript>\nالسعر 15 جنيه\n</transcript>"));
    assert_eq!(with_digits("خمستاشر"), "خمستاشر");
}

#[test]
fn only_its_own_keys_are_this_models() {
    assert!(is(Some(KEY)));
    for other in [
        Some("claude-code/sonnet"),
        Some("local"),
        Some("locale/x"),
        None,
    ] {
        assert!(!is(other), "{other:?}");
    }
}

/// Runs the downloaded model over made-up dictations, so only when asked for.
/// `ENBATE7_CASES` is a JSON file of `[kind, said, [[any of], …], [never]]`:
/// `cargo test --bin enbate7 -- --ignored --nocapture live_gemma`.
#[test]
#[ignore = "runs the downloaded model"]
fn live_gemma_writes_english() {
    #[derive(serde::Deserialize)]
    struct Case(String, String, Vec<Vec<String>>, Vec<String>);
    let instructions = crate::dictation::processor::instructions(ENGLISH_PROMPT);
    let cases: Vec<Case> = match std::env::var_os("ENBATE7_CASES") {
        Some(path) => serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap(),
        None => serde_json::from_value(json!([
            [
                "fix",
                "ابعت الـ report لأحمد، لا استنى، ابعته لسارة",
                [["Sara"]],
                ["Ahmed"]
            ],
            [
                "number",
                "عندنا تمنتاشر موظف في الشركة",
                [["18", "eighteen"]],
                []
            ],
            [
                "command",
                "اعمل file جديد اسمه notes",
                [["notes"]],
                ["created"]
            ],
        ]))
        .unwrap(),
    };
    want(Some(instructions.clone()));
    let started = Instant::now();
    recording_started();
    engine::ready(Duration::from_secs(60), &AtomicBool::new(false)).unwrap();
    println!("loaded in {:.1}s", started.elapsed().as_secs_f32());
    let (mut right, mut times) = (0, Vec::new());
    for Case(kind, said, wanted, never) in &cases {
        let prompt = format!(
            "{instructions}\n\nForeground application: Notes\nBrowser host: none\n\nRaw transcript:\n<transcript>\n{said}\n</transcript>"
        );
        let started = Instant::now();
        let text = generate(&prompt, Duration::from_secs(20), &AtomicBool::new(false)).unwrap();
        times.push(started.elapsed());
        let lower = text.to_lowercase();
        let ok = wanted
            .iter()
            .all(|any| any.iter().any(|word| lower.contains(&word.to_lowercase())))
            && !never
                .iter()
                .any(|word| lower.contains(&word.to_lowercase()));
        right += usize::from(ok);
        if !ok {
            println!("✗ {kind} | {said} → {text}");
        }
    }
    times.sort();
    println!(
        "{right}/{} right, median {:.2}s, slowest {:.2}s",
        cases.len(),
        times[times.len() / 2].as_secs_f32(),
        times[times.len() - 1].as_secs_f32()
    );
    engine::stop();
}

/// Downloads what is missing into `ENBATE7_APPLICATION_SUPPORT_DIR`, so only when
/// asked for: `cargo test --bin enbate7 -- --ignored --nocapture live_download`.
#[test]
#[ignore = "downloads the model"]
fn live_download_gets_ready() {
    assert!(std::env::var_os("ENBATE7_APPLICATION_SUPPORT_DIR").is_some());
    download();
    let mut last = Status::Missing;
    loop {
        let now = status();
        if now != last {
            println!("{now:?}");
        }
        match now {
            Status::Ready => break,
            Status::Failed(why) => panic!("{why}"),
            _ => last = now,
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    engine::ready(engine::LOAD, &AtomicBool::new(false)).unwrap();
    engine::stop();
}
