# Notes on how Enbate7 works

Start with [`../README.md`](../README.md) to install or build it. These notes
explain parts of the code:

- [`windows.md`](windows.md) and [`linux.md`](linux.md): what each system needs,
  and how the app behaves there.
- [`design-system.md`](design-system.md): the window's shared pieces, and
  drawing a page without opening the app.
- [`cli.md`](cli.md) and [`transcript-cli.md`](transcript-cli.md): the command
  line.
- [`streams.md`](streams.md): transcribing pushed audio.
- [`remote-dictation.md`](remote-dictation.md) and
  [`opencode-compatibility.md`](opencode-compatibility.md): models outside this
  computer. Enbate7 leaves the first out.
- [`hex-annotation.md`](hex-annotation.md): the files Annotate saves.
- [`local-model.md`](local-model.md): Gemma 4, the English written on this
  computer.
- [`tinyasr.md`](tinyasr.md): TinyASR Arabic, the small speech model.
- [`cleanup-v3-runtime.md`](cleanup-v3-runtime.md): "Clean up what I say".
- [`perf.md`](perf.md): the benchmarks.

They cover parts of the code that Enbate7 hides, such as Meetings and Labs. The
program is `enbate7` in the Mac app and in the downloads, and `target/*/enbate7` when
cargo builds it.
