use std::io::Write;

use super::*;

fn word(text: &str, start: f32, end: f32, join: bool) -> Word {
    Word {
        text: text.into(),
        start,
        end,
        join,
    }
}

#[test]
fn pieces_become_one_text_with_each_sentences_and_words_times() {
    let heard = transcript(&[
        vec![
            word("ابعت", 0.5, 0.9, false),
            word("الـ", 0.9, 1.0, false),
            word("file", 1.0, 1.4, true),
        ],
        vec![],
        vec![word("شكرا.", 3.25, 3.75, false)],
    ]);
    assert_eq!(heard.text, "ابعت الـfile شكرا.");
    let times = |spans: &[TranscriptSegment]| {
        spans
            .iter()
            .map(|span| (span.start_ms, span.end_ms, span.text.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        times(&heard.segments),
        [
            (500, 1_400, "ابعت الـfile".to_owned()),
            (3_250, 3_750, "شكرا.".to_owned()),
        ]
    );
    assert_eq!(
        times(&heard.words),
        [
            (500, 900, "ابعت".to_owned()),
            (900, 1_000, "الـ".to_owned()),
            (1_000, 1_400, "file".to_owned()),
            (3_250, 3_750, "شكرا.".to_owned()),
        ]
    );
}

#[test]
fn nothing_heard_is_an_empty_transcript() {
    let heard = transcript(&[]);
    assert_eq!(heard.text, "");
    assert!(heard.segments.is_empty() && heard.words.is_empty());
}

#[test]
fn a_time_never_ends_before_it_starts() {
    let span = span(1.0, 0.5, "x".into());
    assert_eq!((span.start_ms, span.end_ms), (1_000, 1_000));
}

fn packed(bytes: &[u8]) -> Vec<u8> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(bytes).unwrap();
    gz.finish().unwrap()
}

#[test]
fn a_gz_file_is_unpacked_and_a_broken_one_is_refused() {
    let mut file = packed(b"a made-up pack");
    assert_eq!(unpacked(&file, 1_000).unwrap(), b"a made-up pack");

    // The gzip checksum, eight bytes from the end, no longer matches.
    let checksum = file.len() - 8;
    file[checksum] ^= 1;
    let error = unpacked(&file, 1_000).unwrap_err();
    assert!(error.to_string().contains("could not unpack"), "{error}");
}

#[test]
fn a_gz_file_that_unpacks_to_too_much_is_refused() {
    let file = packed(&[0; 10_000]);
    assert!(file.len() < 100, "{}", file.len());
    assert_eq!(unpacked(&file, 10_000).unwrap().len(), 10_000);
    let error = unpacked(&file, 9_999).unwrap_err().to_string();
    assert!(error.contains("more than 9999 bytes"), "{error}");
}

#[test]
fn only_the_fastest_kind_of_core_counts_and_once_each() {
    let core = |threads: &str, clock| (threads.to_owned(), clock);
    // Two fast cores of two threads, whose top clocks differ a little, and
    // two slow ones.
    let hybrid = vec![
        core("0-1", 5_000_000),
        core("2-3", 4_900_000),
        core("0-1", 5_000_000),
        core("2-3", 4_900_000),
        core("4", 3_800_000),
        core("5", 3_800_000),
    ];
    assert_eq!(fastest(hybrid), Some(2));
    assert_eq!(fastest(vec![core("0", 1), core("1", 1)]), Some(2));
    assert_eq!(fastest(Vec::new()), None);
}

#[test]
fn this_machine_has_cores_to_run_on() {
    let threads = std::thread::available_parallelism().unwrap().get();
    assert!((1..=threads).contains(&performance_cores()));
}

/// Transcribes `ENBATE7_CLIP`, any audio file, with the downloaded model, so
/// only when asked for:
/// `ENBATE7_CLIP=clip.wav cargo test --bin enbate7 -- --ignored --nocapture live_tiny_asr`.
#[test]
#[ignore = "runs the downloaded model"]
fn live_tiny_asr_transcribes_a_clip() {
    let clip = std::env::var_os("ENBATE7_CLIP").expect("set ENBATE7_CLIP to an audio file");
    let mut pieces = crate::transcription::pieces::Pieces::open(Path::new(&clip)).unwrap();
    let mut samples = Vec::new();
    while let Some(piece) = pieces.next().unwrap() {
        samples.extend(piece);
    }
    let started = Instant::now();
    let selection = TranscriptionSelection {
        model: TranscriptionModelId::TinyAsrArabic,
        language: "ar".into(),
    };
    let mut model = TinyAsr::load(&selection).unwrap();
    println!("loaded in {} ms", started.elapsed().as_millis());
    for dialect in crate::app_settings::ArabicDialect::ALL {
        assert!(
            model.models.langs().contains(&dialect.code()),
            "{dialect:?}"
        );
    }
    let started = Instant::now();
    let heard = model.transcribe(&samples).unwrap();
    println!(
        "{:.1} s of audio in {} ms: {}",
        samples.len() as f64 / 16_000.0,
        started.elapsed().as_millis(),
        heard.text
    );
    assert!(!heard.text.is_empty());
    assert!(!heard.words.is_empty());
    assert!(
        heard
            .words
            .windows(2)
            .all(|pair| pair[0].start_ms <= pair[1].start_ms)
    );

    // A panic in the library's work fails that run alone, and the next one has
    // threads again.
    model
        .models
        .set_parallel_for(2, |_, _| panic!("what somebody said"));
    let stopped = model.transcribe(&samples).unwrap_err().to_string();
    assert_eq!(stopped, "TinyASR stopped unexpectedly");
    assert_eq!(model.transcribe(&samples).unwrap().text, heard.text);

    // The engine a dictation goes through loads it, says it holds it, offers
    // no live stream, and hears the same.
    #[cfg(target_os = "macos")]
    {
        use crate::transcription::WarmTranscriber;
        use crate::transcription::engine::TranscriptionEngine;

        let engine = TranscriptionEngine::start(WarmTranscriber::default()).unwrap();
        let wanted = selection.clone();
        let text = engine
            .finish_with(
                None,
                samples,
                Box::new(move |model, samples| {
                    let text = model
                        .activate(&wanted)
                        .and_then(|model| model.transcribe_with_language(samples))
                        .map_err(|error| format!("{error:#}"))?;
                    assert_eq!(model.own_selection(), Some(&wanted));
                    Ok(text)
                }),
            )
            .unwrap()
            .wait()
            .unwrap()
            .text;
        assert_eq!(text, heard.text);
        assert!(!engine.streams());
        assert!(engine.begin().is_none());
    }
}
