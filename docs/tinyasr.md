# TinyASR Arabic

The first run and General › Speech model offer TinyASR Arabic beside QwenCleo,
which stays the default for Arabic. It is a 33 MB download that runs on the processor and needs
no graphics card. `src/transcription/tiny_asr.rs` runs it, on whole clips: there
is no live text. The library finds the sentences itself, so a silent clip gives
no text.

- **Model files.** Telegram's Arabic model and the Silero speech detector, from
  https://huggingface.co/TelegramMessenger/TinyASR. Both are pinned to one commit
  and checked by SHA-256 (`TINYASR_ARABIC_FILES` in
  `src/transcription/artifacts.rs`), when they are downloaded and again each time
  the model loads, and kept in `models` in the data folder. They are
  pinned on Hugging Face because that is where Enbate7 downloads every model from.
  The project's GitHub repository has the same speech detector file. Its
  `ar.tzf.gz` unpacks to the same bytes but is gzipped differently, so its size
  and SHA-256 don't match.
- **Library.** https://github.com/dkaraush/tinyasr, copied into `vendor/tinyasr`.
- **Dialect.** General › **Dialect**, under Language, is there only while this
  model is chosen. It has 12 choices, Egyptian by default
  (`src/app_settings/arabic_dialect.rs`), and a change counts from the next
  dictation.
- **English words.** It writes them in Arabic letters: "basket" comes out as
  "باسكت". The English is put right by the AI model that writes the final text,
  so with that off they stay in Arabic letters. See below for what was tried in
  the prompt.
- **Vocabulary.** It leans toward the first 64 terms, which come out in the
  letters they are saved in, and then swaps "sounds like" spellings for their
  terms.

## The first run

The first run asks which of the two to download, with QwenCleo selected, and
downloads nothing until Continue (`beside` in `src/rune_ui/found_choice.rs`).
Models already on the computer are listed after them.

- The choice is kept in `onboarding-model` in the data folder until the run is
  finished, so a run quit during the download goes on with the same model.
- Back changes it. What was downloaded of the other model is kept until the run is
  finished, in case the person changes back, and then an unfinished file is
  deleted. A finished one stays.
- Whoever already has the selected model, or has finished the first run, is not
  asked.

## Vocabulary

Tried on the 60 clips described below:

- With the list empty, all 60 come out as they did before it read the list.
- With five terms it had got wrong (BYD, Solid Power, EDA, Sports Posts, New
  Adaption), all five came out right, some in lower case. Two other clips changed
  too: one in its spelling, one in its words.
- Many terms did not help: VO2 Max, Little Ice Age, WrestleMania and nine others
  stayed wrong.
- Terms saved in Arabic letters helped less than the same ones in Latin letters,
  and changed more clips that don't hold them.
- **Strong** is the same as **Normal**, the library's own strength. From about a
  quarter harder, it began to write terms nobody said.

## Moving to a newer version

`vendor/tinyasr/VENDORED.md` says how to replace the library. For the model,
change `TINYASR_REVISION`, and each file's size and SHA-256 beside it, then the
commit in `THIRD_PARTY_NOTICES.md`. The library must be a version that reads the
new files. Then, with the model downloaded, run it on a clip of your own, which
also checks that it still knows every dialect:

```sh
ENBATE7_CLIP=clip.wav cargo test --bin enbate7 -- --ignored --nocapture live_tiny_asr
```

## Linux and Windows

The model is offered on both, and the code is the same. So far it has only been
type-checked and linted for them: nobody has run it on either. It was run on an
M2 Mac.

## How good it is

Measured on 1 January 2027 on 60 public clips of Egyptian Arabic mixed with
English, from the Hugging Face dataset
`MohamedRashad/arabic-english-code-switching`. They are not real dictation.

| | TinyASR Arabic | QwenCleo |
| --- | --- | --- |
| Words wrong, 15 clips with no English | 18.3% | 23.2% |
| Words wrong, 45 mixed clips | 43.6% | 35.3% |
| English words the speech model spelled right, in Latin letters | 0 of 107 | 78 of 107 |
| English words that reach the final English, through Gemma 4 | 68 of 113 | 87 of 113 |

On the mixed clips every English word counts as wrong for TinyASR, because the
reference spells it in Latin letters. One clip that was almost all English came
back empty from it.

Five wordings of a line telling Gemma 4 that English words may arrive in Arabic
letters were tried, and none is in the prompt. They gave 65 to 68 of 113 for
TinyASR and 86 or 87 of 113 for QwenCleo. Gemma 4 already turns such words into
English. The ones it misses were mostly misheard, or not in the transcript at
all. Claude was not tried.
