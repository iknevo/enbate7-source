# Enbate7 Annotation v1

A capture is a directory package, not a ZIP and not an entry in a database. The writer allocates a fresh `<unix-ms>-<128 random bits>.hexannotation` under `Enbate7/annotations` in the system's application data folder (`~/Library/Application Support/Enbate7/annotations` on macOS, `~/.local/share/enbate7/annotations` on Linux, and `%LOCALAPPDATA%\Enbate7\annotations` on Windows so screen recordings stay machine-local out of Roaming Profiles), `<ENBATE7_APPLICATION_SUPPORT_DIR>/annotations` when that is set, or the explicit `capture.folder`. Earlier versions used `annotations` in the `oolha` data folder by default; with no explicit folder, captures there are still listed and expire there, and they are never moved. It never renames an existing capture. On Unix the package is `0700` and its completed files are `0600`; Windows uses inherited directory ACLs. Choose a private location, particularly on Windows: a shared volume may have different ACLs.

```text
chart-note.hexannotation/
  annotation.json        published last, by a same-directory atomic rename
  summary.md             human-readable handoff, not the source of truth
  frames/                preview keyframes; frames-full/ or frames-clean/ when available
  contact-sheet.png
  recording.mp4          optional; retention can prune this and audio.wav
  audio.wav
  capture.json           recorder metadata, not the annotation manifest
```

`annotation.json` is `{"formatVersion":1,"annotation":{…}}`. The annotation payload is the full capture model, not a list projection: its `id`, `createdAtMs`, target and duration; transcript segments and word times; normalized vector `strokes`, mark geometry and keyframe associations; events and cursor; contact sheet and relative media paths (`video`, `audio`, `autocrop`, optional `cleanFrames` for un-inked keyframe plates); audio stop, and video offset. An older file's `destination` is kept as it is. Unknown additive fields on both the outer `Package` envelope and `annotation` round-trip intact through `publish` updates (`transcribe_again`), leaving room for v1.x non-destructive ink edit layers without a `formatVersion: 2` break. [A synthetic v1 payload](../tests/fixtures/annotations/marked-v1.json) illustrates these fields. Times are milliseconds on the capture clock; subtract `videoOffsetMs` to seek in the movie. Readers must not invent a new completion time from file modification time or import time. The folder name is a locator; moving a package keeps its manifest identity.

## Opening old files doesn't claim them

`enbate7 annotate show <path>` reads this package or an existing `.scrawl/scrawl.json` in place. Captures, Unified History, Paste Last and `enbate7 annotate list` search the write root and, with no custom root, the old default folder if present. Redirecting Enbate7's data root or running a test build disables that implicit legacy search. Both formats can coexist in a custom folder. A duplicate ID is listed once (prefer Enbate7 format, then a deterministic path); a full path still selects the particular copy. Missing, oversized (>64 MiB), invalid and future manifests are not completed annotations. Missing movies leave the words, marks and remaining stills; showing or editing a picture does not reconstruct a movie. Discovery runs no helper, renderer or migration. There is no bulk import. The standalone Scrawl app does not read `.hexannotation`.

The capture retention worker and delayed speech re-transcription consider only published Enbate7 v1 packages, use separate staging, and ignore partial, future and legacy packages. A user's explicit Trash action in Captures is separate from discovery.

## History, Paste Last, Helper, and Packaging Boundaries

- **History & Paste Last:** `capture_host/paste_source.rs` issues `.hex-annotate-v1` receipts bound with SHA-256 to the canonical package path, directory `(dev, ino)`, random generation, `ready_at`, and manifest `(id, createdAtMs)`. Legitimate in-place updates (`transcribe_again`) stay valid, while copying or moving a package invalidates the receipt. Pre-cutover two-field receipts on `.scrawl` packages remain accepted in their original location when `<stem> == id` and any `summary.md` locator matches. Unified History merges display rows across `annotation_roots()` by `manifest_id` without promoting unmarked or copied packages into pasteable receipts.
- **Helper:** Enbate7 builds and signs the in-repo Swift `enbate7-helper` alongside its executable. Keyframes, movie checks and iPhone mirroring use it; these are not helper-free. Linux has FFmpeg/portal dependencies; Windows has its native media adapter.
- **Shared state:** the standalone Scrawl app's folder and unfinished media stay untouched. While that app (`dev.kitlangton.scrawl`) runs, the shortcut and retention wait. Enbate7 does not launch the legacy recovery worker.
- **Packaging:** macOS declares `io.github.iknevo.oolha.annotation` as `com.apple.package`, not as a handler for `.scrawl`. No Finder double-click / Windows Explorer / Linux file-manager open association is claimed until a document-open handler exists.
- **History:** opening a capture row opens the annotation's `recording.mp4` (or its picture once retention removed the movie) in the default app. An annotation with neither opens nothing rather than its package folder.
- **Handoff:** the same manifest reader feeds clipboard and Paste Last. The crate `crates/router` holds the package, its manifest and the folders.

`bash scripts/test-annotation-files.sh` runs named fixture tests with a temporary `HOME`, isolated application data and nonexistent helper paths.
