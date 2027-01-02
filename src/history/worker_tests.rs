//! Exercise the real shared handle while the I/O lane is deliberately wedged.
use super::*;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;

fn draft(text: &str) -> HistoryDraft {
    HistoryDraft {
        kind: HistoryKind::Dictation,
        raw_text: text.into(),
        final_text: text.into(),
        application: None,
        processing: None,
        audio_ms: 100,
        inference_ms: 1,
        total_ms: 2,
        model: None,
    }
}

fn store(name: &str) -> HistoryStore {
    let path = std::env::temp_dir()
        .join(format!("hex-history-worker-{}-{name}", std::process::id()))
        .join("history.json");
    let _ = fs::remove_dir_all(path.parent().unwrap());
    HistoryStore::open(path, HistoryRetention::Forever, now_ms())
}

// A dropped pause always releases its hook, including an assertion's unwind.
struct Pause {
    arrived: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
}

impl Pause {
    fn new() -> (Self, Arc<dyn Fn() + Send + Sync>) {
        let (entered, arrived) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let resume = Mutex::new(resume);
        let once = std::sync::atomic::AtomicBool::new(false);
        let hook = Arc::new(move || {
            if !once.swap(true, std::sync::atomic::Ordering::SeqCst) {
                entered.send(()).unwrap();
                resume
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap();
            }
        });
        (Self { arrived, release }, hook)
    }

    fn wait(&self) {
        self.arrived.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}

impl Drop for Pause {
    fn drop(&mut self) {
        let _ = self.release.send(());
    }
}

#[test]
fn stalled_persist_does_not_block_records_or_reads_and_flushes_newer_revision() {
    let mut store = store("stalled-persist");
    let path = store.path.clone();
    let (pause, hook) = Pause::new();
    store.persist_hook = Some(hook);
    let history = History::new(store);
    history.record(draft("first")).unwrap();
    pause.wait();

    let flushing = history.clone();
    let flush = std::thread::spawn(move || flushing.flush());
    let other = history.clone();
    let (sent, result) = mpsc::channel();
    let task = std::thread::spawn(move || {
        let started = Instant::now();
        let id = other.record(draft("second")).unwrap().unwrap();
        let entries = other.search("");
        sent.send((id, entries.len(), started.elapsed())).unwrap();
    });
    // Release before assertions so the old locking bug fails rather than hanging Drop.
    let answer = result.recv_timeout(Duration::from_millis(50));
    drop(pause);
    task.join().unwrap();
    flush.join().unwrap();
    let (_, entries, elapsed) = answer.expect("record/read waited for disk I/O");
    assert_eq!(entries, 2);
    assert!(elapsed < Duration::from_millis(50));
    history.flush();
    let entries = read_snapshot(&path).unwrap();
    assert_eq!(
        entries
            .iter()
            .map(|e| e.final_text.as_str())
            .collect::<Vec<_>>(),
        ["first", "second"]
    );
    assert!(!history.store.lock().unwrap().unsaved);
}

#[test]
fn deferred_record_does_not_resurrect_an_external_deletion() {
    let mut original = store("external-delete");
    let path = original.path.clone();
    let old = original.record(draft("old"), now_ms()).unwrap().unwrap();
    let history = History::new(original);
    let mut other = HistoryStore::open(path.clone(), HistoryRetention::Forever, now_ms());
    other.delete(old).unwrap();
    let new = history.record(draft("new")).unwrap().unwrap();
    history.flush();
    let entries = read_snapshot(&path).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, new);
    assert_eq!(history.search("").len(), 1);
}

#[test]
fn shared_reads_pick_up_external_edits_when_idle() {
    let mut original = store("external-read");
    let path = original.path.clone();
    let old = original.record(draft("old"), now_ms()).unwrap().unwrap();
    let history = History::new(original);
    let mut other = HistoryStore::open(path, HistoryRetention::Forever, now_ms());
    other.delete(old).unwrap();
    assert!(history.search("").is_empty());
}

#[test]
fn open_shares_entries_with_disk_snapshot_until_mutated() {
    let mut initial = store("cow-open");
    let path = initial.path.clone();
    let now = now_ms();
    initial.record(draft("first"), now).unwrap();
    initial.record(draft("second"), now + 1).unwrap();
    drop(initial);

    let mut reopened = HistoryStore::open(path, HistoryRetention::Forever, now + 2);
    assert!(
        Arc::ptr_eq(&reopened.entries, &reopened.disk_entries),
        "loading should share one Arc between entries and disk_entries"
    );
    assert!(!reopened.prune(now + 3));
    assert!(
        Arc::ptr_eq(&reopened.entries, &reopened.disk_entries),
        "no-op prune must not clone entries"
    );
    assert_eq!(reopened.delete_many(&[999]).unwrap(), 0);
    assert!(
        Arc::ptr_eq(&reopened.entries, &reopened.disk_entries),
        "no-op delete_many must not clone entries"
    );

    reopened.defer_saves = true;
    reopened.record(draft("third"), now + 4).unwrap();
    assert!(!Arc::ptr_eq(&reopened.entries, &reopened.disk_entries));
    assert_eq!(reopened.disk_entries.len(), 2);
    assert_eq!(reopened.entries.len(), 3);
}

#[test]
fn open_async_loads_off_thread_and_blocks_early_callers_without_losing_entries() {
    let base_now = now_ms();
    let day_ms = 86_400_000_u64;
    let mut seed = store("async-open");
    let path = seed.path.clone();
    seed.record(draft("expired"), base_now.saturating_sub(2 * day_ms))
        .unwrap();
    let kept_id = seed
        .record(draft("existing"), base_now.saturating_sub(1_000))
        .unwrap()
        .unwrap();
    drop(seed);

    let (pause, hook) = Pause::new();
    let history = History::open_async(
        path.clone(),
        HistoryRetention::Day,
        PRUNE_INTERVAL,
        move || {
            hook();
            base_now
        },
    );
    pause.wait();

    // Concurrent Paste Last / read and record join the in-flight load cleanly.
    let reader_history = history.clone();
    let reader = std::thread::spawn(move || reader_history.search(""));
    let writer_history = history.clone();
    let writer = std::thread::spawn(move || writer_history.record(draft("fresh")).unwrap());

    drop(pause);

    let new_id = writer.join().unwrap().unwrap();
    let seen = reader.join().unwrap();
    assert!(
        new_id > kept_id,
        "new entry must not collide with loaded ids"
    );
    assert!(seen.iter().any(|entry| entry.final_text == "existing"));
    assert!(seen.iter().all(|entry| entry.final_text != "expired"));

    history.flush();
    let saved = read_snapshot(&path).unwrap();
    let texts: Vec<_> = saved
        .iter()
        .map(|entry| entry.final_text.as_str())
        .collect();
    assert_eq!(texts, ["existing", "fresh"]);
}
