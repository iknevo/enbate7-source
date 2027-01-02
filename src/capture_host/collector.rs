//! The capture collector: audio stays independent of transcription work.

use super::*;

/// One capture's audio thread: starts the engine, collects until the sink
/// closes, then, as sealed, stops the capture at once and queues it for the
/// finisher, or cancels it. If the engine cannot start, it removes the
/// bundle and settles the failure; dropping `chunks` closes the sink.
#[expect(clippy::too_many_arguments, reason = "one thread's whole context")]
pub(super) fn collect(
    engine: &dyn CaptureEngine,
    start: anyhow::Result<Start>,
    bundle: &Path,
    chunks: Receiver<CaptureAudio>,
    sealed: Receiver<Seal>,
    jobs: &SyncSender<FinishJob>,
    outcomes: &SharedOutcomes,
    input: &LiveInput,
    words_cancel: transcribe_cpp::CancelToken,
) {
    let bundle = bundle.to_path_buf();
    let capture = start.and_then(|start| {
        let t0 = CaptureInstant::from_nanos(start.t0_boot_ns);
        let capture = engine.start(start)?;
        if let Some(sink) = capture.input() {
            let mods = annotate_capture::capture::held_modifiers();
            let shift = drawing::await_shift_on_attach(mods);
            input.attach(&bundle, sink, t0, shift, outcomes);
        }
        Ok((capture, t0))
    });
    let (capture, t0) = match capture {
        Ok(started) => started,
        Err(error) => {
            let error = format!("{error:#}");
            tracing::error!(error, "could not start the capture");
            drop(chunks);
            remove_bundle(&bundle);
            lock(outcomes).settle(bundle, CaptureEnd::Failed(error));
            return;
        }
    };
    let mut timeline = Timeline::new(t0, bundle.join("audio.wav"));
    timeline.roll_words(words_cancel);
    let mut checked = Instant::now();
    loop {
        let chunk = match chunks.recv_timeout(SCREEN_CHECK) {
            Ok(chunk) => Some(chunk),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        match chunk {
            Some(CaptureAudio::Samples {
                samples,
                sample_rate,
                captured_through,
            }) => timeline.push(&samples, sample_rate, captured_through),
            Some(CaptureAudio::Gap { from, through }) => timeline.gap(from, through),
            None => {}
        }
        // A screen source that gave up (the portal's picker cancelled) ends
        // the capture, as an engine that never started does: the listener's
        // next reap clears it, so dictation and the shortcut work again.
        if checked.elapsed() >= SCREEN_CHECK {
            checked = Instant::now();
            if let Some(error) = capture.failure() {
                tracing::error!(error, "the capture's screen source failed");
                input.detach(&bundle);
                drop(chunks);
                // Close and remove the partial audio before the bundle is removed.
                timeline.discard();
                capture.cancel();
                remove_bundle(&bundle);
                lock(outcomes).settle(bundle, CaptureEnd::Failed(error));
                return;
            }
        }
    }
    input.detach(&bundle);
    match sealed.recv() {
        Ok(Seal::Finish { through, closed }) => {
            // The screen stops now, not when the finisher gets to it.
            let mut capture = capture.stop();
            capture.set_transcriber(ChosenTranscriber::arc());
            let (audio, words) = timeline.finish_with_words(through, closed);
            if let Some(words) = words {
                capture.set_transcriber(words);
            }
            // Starts are refused while the queue is full, so it has room
            // unless Enbate7 is stopping.
            let job = FinishJob {
                bundle: bundle.clone(),
                capture,
                audio,
            };
            match jobs.try_send(job) {
                Ok(()) => return,
                Err(TrySendError::Full(job) | TrySendError::Disconnected(job)) => {
                    discard_finished(bundle, job, outcomes);
                    return;
                }
            }
        }
        Ok(Seal::Cancel) | Err(_) => {
            // Close and remove the partial audio before the bundle is removed.
            timeline.discard();
            capture.cancel();
        }
    }
    lock(outcomes).settle(bundle, CaptureEnd::Cancelled);
}

/// A stopped capture that could not be queued for writing: cancel it and
/// settle a visible failure.
fn discard_finished(bundle: PathBuf, job: FinishJob, outcomes: &SharedOutcomes) {
    tracing::warn!("no room to write the capture; discarding it");
    job.capture.cancel();
    lock(outcomes).settle(
        bundle,
        CaptureEnd::Failed("no room to write the capture".into()),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    struct CancellingSealed(Arc<AtomicBool>);

    impl Sealed for CancellingSealed {
        fn cancel(self: Box<Self>) {
            self.0.store(true, Ordering::SeqCst);
        }

        fn finish(self: Box<Self>, _: RecordedAudio) -> anyhow::Result<Written> {
            unreachable!("a discarded finish is never written")
        }
    }

    #[test]
    fn a_finish_that_cannot_be_queued_settles_failed_and_cancels_the_capture() {
        let outcomes = SharedOutcomes::default();
        let bundle = PathBuf::from("/tmp/unsendable-finish.scrawl");
        let cancelled = Arc::new(AtomicBool::new(false));
        let job = FinishJob {
            bundle: bundle.clone(),
            capture: Box::new(CancellingSealed(Arc::clone(&cancelled))),
            audio: RecordedAudio::new(Vec::new(), SAMPLE_RATE, 0, Vec::new()),
        };
        discard_finished(bundle.clone(), job, &outcomes);
        assert!(cancelled.load(Ordering::SeqCst));
        let outcomes = lock(&outcomes);
        let last = outcomes.last.as_ref().expect("failed outcome settled");
        assert_eq!(last.bundle, bundle);
        assert_eq!(last.stage, Stage::Failed);
        assert_eq!(last.error.as_deref(), Some("no room to write the capture"));
    }
}
