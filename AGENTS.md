# Working on Enbate7

Enbate7 is dictation for macOS, Windows and Linux: Egyptian Arabic mixed with
English in, clean English out. [README.md](README.md) says what it does and how
to build it; [docs/README.md](docs/README.md) lists the notes on the code.

## Rules

- Only macOS, Windows and Linux. There are no phone apps.
- `app_paths::is_enbate7()` is true in every build and false in unit tests, many
  of which still describe the app this was forked from. Window code reads flags
  set from it (`ui.pared_down`, `ui.output.english`, `ui.history.words`), so a
  test can turn them on.
- The window shows General, Output, History and Annotate. Labs is hidden: don't
  add to it or bring it back. Meetings, the call recorder the original app had,
  is gone: don't bring it back either.
- Audio never leaves the computer. Dictated text goes only to the AI model the
  person chose, and never into logs, tests or commits.
- Annotations are only copied, never sent to a coding agent.
- Enbate7 was first called Oolha. What an installed copy already uses keeps
  that name: the app ID, the data folder and the signing keys. Everything else
  says Enbate7, which `code_shape_tests.rs` checks.
- It was forked from Hex, and Annotate from Scrawl. New names say Enbate7 or
  Annotate. The old ones stay where something outside the code uses them: saved
  files (`.hexannotation`, `.scrawl`), settings migrations, GNOME shortcut IDs,
  control messages (`scrawl-capture`), the cleanup model's download, and the
  Hex and Scrawl apps themselves.
- For anything a user would notice, add a bullet under `## Next` at the top of
  [RELEASE_NOTES.md](RELEASE_NOTES.md), in the form that file describes.
- Keep `LICENSE` and `THIRD_PARTY_NOTICES.md`: the MIT licence requires them.

## Checking a change

```sh
scripts/check                   # format, lint, code shape, notes and every test
scripts/check rune_ui::output   # no lint, and only the matching tests
cargo run -- app -- --snap /tmp/output.png --scene output-english --theme dark
```

The last line draws a page without starting the app; scenes are in
`src/rune_ui/scenes.rs`. On GitHub, every pull request and every push to main
runs **Check Enbate7**: `scripts/check` on macOS, and the lint on Linux and
Windows. The Linux tests run only when **Check Enbate7** is started by hand. The
apps for Windows and Linux are built by the **Build Enbate7** action, which is
also started by hand.

## Where things are

- `src/dictation`, `src/recognition`, `src/paste`: from the shortcut to the text.
  `src/dictation/claude_code.rs` writes the English with Claude Code, and
  `src/dictation/local_model` with Gemma 4 on this computer (not on Windows
  yet).
- `src/transcription`: the speech models.
- `src/rune_ui`: the window. Its colours are in `theme.rs`, and
  [DESIGN.md](DESIGN.md) says how to use them. Enbate7's own parts are
  `output/english.rs`, `output/spoken.rs` and `history/words.rs`, with tests in
  `enbate7_tests.rs`.
- `src/capture_host`, `crates/{capture,capture-core,router}`: Annotate.
- `src/{macos_rune,windows,linux}`: each system.
- `app/enbate7/draw.swift`: writes every icon from the pixel art beside it, and
  the gradient.
- `site`: the web page.
