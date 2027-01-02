# English written on this computer

Output › AI model offers Gemma 4 E4B beside Claude. It is in
`src/dictation/local_model`, on Apple silicon Macs and x64 Linux. Windows still
needs the matching llama.cpp build in `files.rs`, its own way of ending the
engine with the app, and a try on a real computer.

- **Files.** One download of 4.2 GB, the model and llama.cpp's own build, each
  pinned and checked by SHA-256, in `models/translator` in the data folder. A
  stopped download goes on where it was.
- **Process.** llama.cpp's server runs as a child of the app, on 127.0.0.1, with
  a new key each time. It starts when a recording does, so it is usually loaded
  before the words are ready, and stops after 5 idle minutes. A shell around it
  ends it if the app dies. What it prints is discarded.
- **Graphics card, on Linux.** llama.cpp puts on it, through Vulkan, what fits
  beside the speech model. If its engine fails there, it starts again on the
  processor, and a file named `no-gpu` keeps it there until the next version of
  Enbate7 or a new download. General › **Speech engine** › CPU does the same.
- **Nix.** NixOS can't start a downloaded program, so `flake.nix` brings the same
  llama.cpp and names it in `ENBATE7_LLAMA_SERVER`. Only the model is downloaded.
- **Three helps for a small model.** Egyptian number words from 11 up reach it as
  digits (`numbers.rs`). When the speaker took something back ("لا لا", "قصدي"),
  a second request does only that (`corrections.rs`). An annotation's parts with
  no words may be left out of the answer.
- **Time.** Loading has its own limit, and the mode's deadline grows with the
  text, because a slow answer is still being written.

## How good it is

Measured on 31 December 2026 on an M2 with 16 GB, with made-up typed sentences,
not real speech:

| | Gemma 4 | Claude Sonnet |
| --- | --- | --- |
| 66 everyday dictations right | 65 | 65 |
| Usual wait | about 1 s | 2.4 to 2.9 s |

It also got 48 of 48 spoken numbers right. Two minutes of speech in one dictation
took 16 seconds.

With the model downloaded, run them again with your own cases, a JSON list of
`[kind, said, [[any of these], …], [none of these]]`:

```sh
ENBATE7_CASES=cases.json cargo test --bin enbate7 -- --ignored --nocapture live_gemma
```

The **Try Gemma 4 on Linux** action downloads and runs it there
(`tests/linux/gemma.sh`). Its machine has no graphics card, so it says nothing
about speed. It was also tried by hand on a Linux computer before it was
released.
