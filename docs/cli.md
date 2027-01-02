# `hex` control CLI

The control commands drive the one running Enbate7: start or stop a dictation,
change any setting, switch models, open the window, quit, or read its status. They are meant for agents and scripts as much as people, so every
command takes `--json`, is idempotent, and exits with a stable code.

One command tree (`control::cli`) is compiled on macOS, Linux, and Windows,
and one versioned protocol carries it on every OS through the running Enbate7's
local API: the owner-only discovery file (`local-api.json`) and the
bearer-authenticated `POST /control` (`local_api`).

On Linux and Windows one shared host (`control::host`) carries out the
commands through each OS's thin adapter (`linux/app`, `windows/rune`); macOS's
host is `macos_rune::control`. A command the running Enbate7 can't do on its OS
answers `unsupported` at runtime (exit 1) instead of being missing from the
CLI; `enbate7 status --json` lists the OS's `capabilities`. Today that is
`typed-text` outside Linux, and the local `model` tools on macOS.

The read-only `enbate7 history` command reads files rather than the running
Enbate7; see `docs/transcript-cli.md`.

## Commands

```ts
hex
├── status                         what Enbate7 is doing (see Status below)
├── start                          open Enbate7 if it isn't running (macOS Enbate7.app, else `enbate7 app --hidden`); wait until it answers
├── quit [--force]                 refused while a dictation is active, or unconfirmed
├── restart [--force]              quit and reopen (opens Enbate7 when it isn't running)
├── dictation start|stop|toggle
│   ├── start --print              (macOS) answer with the transcript when the recording ends
│   ├── stop --print               print the transcript instead of pasting it (below)
│   ├── start|toggle --raw         paste the transcript as heard, skipping the Output steps
│   └── start|toggle --mic <name>  Labs (macOS): record this dictation from that microphone (below)
├── paste-last                     paste the last dictation (Option-Shift-V); refused while recording
├── typed-text                     Labs › Transform typed text (Linux): replace the focused field's text
├── transcribe <file> [--model <id>] [--language L]  print an audio or video file's transcript
├── settings
│   ├── list                       every setting: key, value, kind, choices, writable, about
│   ├── get <key|prefix>           one setting, or every key under a prefix (`capture`)
│   ├── set <key> <value>
│   └── apply <file|->              a JSON object of key: value, all or none
├── model
│   ├── list                       every model, its languages and size, installed or not
│   ├── use <id> [--language L]    installed models only; never downloads or repairs (L may be en,es: Auto among those, Labs)
│   ├── switch <id> [--language L] switch to an installed model, or download it first
│   ├── install [id] [--language L] download, then switch to it (default: the selected model)
│   ├── cancel                     stop a download or load in progress
│   ├── import <path> [--name N]   check and copy in a GGUF; prints its custom-… id
│   ├── rename <id> <name>         an import's picker name
│   ├── repair <id>                rehash Enbate7's copy; ready again if it still matches
│   ├── remove <id>                a downloaded model or an import (not the selected model)
│   └── status|devices|check|transcribe <wav>  Linux and Windows, run in this process
├── commands
│   ├── init                       create ~/.config/oolha (local, no running Enbate7 needed)
│   └── check                      validate ~/.config/oolha/hex.config.ts transformations
├── window
│   ├── show [settings|models|modes|history]
│   └── hide                       close the window; Enbate7 stays in the menu bar
├── onboarding reset (alias restart)  replay the first run now; every OS (below)
├── history clear --yes            delete every retained dictation
├── vocabulary                     the shared vocabulary
│   ├── list [--json]              every term and its "sounds like" spellings
│   ├── add <term> [--sounds-like a,b]  add a term, or new spellings to an existing one
│   └── remove <term>              any case
├── annotate (alias capture)       Annotate
│   ├── start|stop|cancel|status  record a capture, end or discard it, or report
│   ├── list [--limit N]           the newest captures in the captures folder
│   └── show <capture>             one capture's words and files
├── labs [on|off <feature>]       list Labs features or turn one on/off; edits settings.json
│   └── link <feature>             macOS: print hex://labs/<feature>, the link that opens Enbate7's Labs page on that lab's group
├── check-for-updates              check for an update now
├── launch-at-login [on|off]       report or change Launch at Login (macOS: installed Enbate7.app only; Windows Run key; Linux XDG autostart)
├── completions <shell>            print a completion script for hex
└── logs [--process] [-n N] [-f]   tail live.ndjson (or process.log); no running Enbate7 needed
```

`dictation start` locks the recording, as a double tap would: `dictation stop`
or the next shortcut press finishes it, and `dictation cancel` discards it.
A CLI start has no press to judge, so its recording counts as
intentional at once: the start tone plays once the microphone is open, and the
recording behavior (mute or pause media, idle-sleep prevention) and the live
stream start as they do after a held shortcut. A `stop` replies `done` only
when the clip went to transcription; a clip with no audio yet (the microphone
was still opening) or a silent one is dropped with `discarded`, and nothing
shows as transcribing.

`dictation stop --print` stops the recording at once, exactly as `stop`
does, so a following `start` isn't blocked; only this command then waits,
however long the backend takes, for the transcript and writes it to stdout
instead of pasting it. Enbate7 sets no fixed deadline for that wait, so a remote
request may take as long as the provider needs, and a caller's own client or
runtime may give up first. The text gets the same processing as a paste
(global replacements, the mode's corrections, rewriting, and
transformations). History keeps it as `printed`, and Paste Last skips it. No
speech (nothing recorded yet, a silent clip, or an empty transcript) exits 4
with code `no-speech` and prints nothing; with nothing recording it refuses
with `not-recording`. A failure prints nothing, exits 1, and never falls back
to pasting. `--print` with `toggle` or `cancel` is a usage error
(exit 2). The command is the same on Linux and Windows, where `enbate7 dictation`
and `enbate7 paste-last` reach the listener's own queue as its shortcut would;
Linux's `enbate7 typed-text` does too.

`dictation start --print` (macOS) records a dictation that belongs to the
command instead of the person's focused app: the command blocks and answers only when the recording ends,
however it ends, with the transcript (`transcript`, exit 0) instead of pasting
or copying it. It starts exactly as `start` does and locks the recording; the
shortcut press that finishes it, `dictation stop`, `dictation toggle`, and a
microphone loss that keeps the audio all hand the text to that command, never
to whatever app has focus. A discarded or silent clip answers `no-speech`
(exit 4), a cancel (`dictation cancel` or the Cancel binding) answers
`failed` (exit 1), and any other end, such as a microphone loss with no kept
audio or suspended shortcuts, answers `failed` too, so the command never
hangs. A printing `start` while the listener already records is refused with
`busy`: it never takes over an active recording or a programmatic capture.
A plain `dictation stop` of a print-only recording answers as any plain stop
does (`done`, or `discarded` for no audio or silence) and the transcript still
goes to the start; `stop --print` of it answers `done` too, and both commands
wait for the one transcript. On Linux and Windows it answers `unsupported`.
The text gets the same
processing as a paste and History keeps it as `printed`, as `stop --print`
does; Paste Last skips it. A printing start waits at most 31 minutes, its
recording cap; if it gives up, the recording stays print-only and is never
pasted. `--raw` is
allowed: the transcript comes back as heard. `--print` with `toggle` or
`cancel` is a usage error (exit 2).

`dictation start --raw` and `toggle --raw` start a dictation that pastes the
transcript as heard, skipping the Output pane's steps, as the Dictate without
processing shortcut (`raw_dictation_hotkey`) does. History keeps it as `raw`,
and Paste Last pastes it. `--raw` with `stop` is a usage error
(exit 2); `stop --print` of a raw dictation prints the transcript as heard.

On macOS 26 or later, dev builds only: `enbate7 labs on translate` enables
**Translate**. Assign its hold shortcut in Enbate7 and choose a target language.
Download both languages under System Settings → General → Language &
Region → Translation Languages.
Hold the shortcut to speak and release to see the original and translation.
Enbate7 uses the dictation model's language, or identifies it from the transcript
when set to Auto. Escape dismisses the result and stops speech. Only Copy
changes the clipboard. Translations stay out of History and Paste Last, and
`dictation stop --print` cannot read them.

`dictation start --mic <name>` and `toggle --mic <name>` (macOS, Labs › Pick
the microphone from the CLI, off by default: `enbate7 labs on dictation-mic`)
record the dictation they start from that connected microphone, without
changing the
saved `microphone` setting: the next dictation records from the saved one
again. The name matches an input as Settings lists it, exactly, then in any
case, then as the only input whose name contains it (`--mic shure` picks
"Shure MV7"). A name that matches nothing answers `not-found` and one that
matches several `invalid-value`; both list the inputs, and nothing records.
The microphone is used as named, like `enbate7 app --device`: never passed over
for being Bluetooth, and a route change doesn't move it while it records. When
another microphone was open, it closes and the named one opens for the
recording, as a press does with the microphone released while idle: the
recording starts and the start tone plays once its first audio arrives. If
the microphone goes away while it records, the recording is lost as with
`--device`. `--mic` combines with `--print` and `--raw`; with `stop` or
`cancel` it is a usage error (exit 2), and a `toggle` that stops ignores it.
A start answers `Recording from <microphone>; …`; an older running Enbate7
ignores `--mic` and answers without the name. With the lab off it answers
`disabled` and nothing records; on Linux and Windows it answers `unsupported`.

A USB foot pedal can drive dictation two ways. Set the pedal (in its own
software, Karabiner-Elements, or similar) to send a key nothing else uses,
such as F18, and make it the shortcut (`enbate7 settings set dictation_hotkey
f18`): with `shortcut_mode` `hold` the recording lasts while the pedal is
down. To also pick the microphone, turn on the lab and have the pedal run `enbate7 dictation start
--mic <name>` when pressed and `enbate7 dictation stop` when released, or
`enbate7 dictation toggle --mic <name>` on each press.

`dictation cancel` discards the recording in any shortcut mode: nothing is
transcribed, pasted, or saved to History, and dictations already transcribing
finish. With nothing recording it answers `unchanged`. In Toggle mode the
cancel shortcut (`cancel_hotkey`, Escape by default) does the same; on Wayland,
bind `enbate7 dictation cancel` to a key in the desktop instead (#786, #1022).

`onboarding reset` (or `onboarding restart`) opens the window on the
first-run onboarding at once, as on a new install, for trying it again, on
macOS, Linux, and Windows. It removes only the onboarding markers (`onboarding-complete`, `onboarding-step`,
`onboarding-relaunch`, `onboarding-model`) from the data folder. Settings, history, models, and
permissions are untouched, so the run finds them ready: the download passes at
once and the permission step is skipped. Labs' Run setup again row does the
same.

`paste-last` needs a listening Enbate7 (`not-ready` during setup) and is refused
with `busy` while anything records or a shortcut gesture is in progress. The
menu bar's Paste Last Dictation does nothing in that case.

On a Mac, the same command immediately pastes the newest eligible dictation or
Annotate capture. It does not open a picker or send the capture anywhere. Its
reply acknowledges queue admission, not receipt by the focused app.

`typed-text` (Linux) runs the same job as Labs › Transform typed text's
shortcut, for desktops without the shortcuts portal. It needs a listening Enbate7
and the lab on (`disabled` when it is off), and refuses while Terminal paste
shortcut is on (`disabled`), because its Ctrl+V would become Ctrl+Shift+V. It
sends Ctrl+A and Ctrl+C, so it is not meant for terminals. While a capture
records or finishes, it answers done but the listener drops the job.

`transcribe <file>` prints a recording's transcript to stdout with the
selected dictation model, or the one `--model` names; `--language` picks a
language the model supports. It reads WAV, AIFF, CAF, FLAC, MP3, Ogg (Vorbis
and Opus), WebM/Matroska audio, and MP4/M4A/MOV audio (AAC-LC, HE-AAC, ALAC),
from audio files or a video's soundtrack, decoded in this process with no
external tool. The file is opened and its first audio decoded before anything
else runs, so a file Enbate7 can't read is refused with `unsupported`. A
recording of any length is decoded and sent in pieces of at most 30 seconds,
so Enbate7 holds about one piece rather than the whole file; the pieces' text is
joined with one space.

Each piece goes to the local API's `POST /transcriptions` with that model
named. File transcription and this route always stay local, even while Remote
Dictation is active. With Enbate7 running, that is the app's own API: a piece that short runs
on Enbate7's dictation engine when it already holds that model, so no second copy
loads and dictation can run between pieces. With Enbate7 stopped, the command
starts its own `hex service --embedded` (the TypeScript SDK's direct child),
uses it for every piece, and ends it on every exit; it never publishes it or
starts a second service beside a running Enbate7. A model whose file is here
but whose record of its check is out of date (a backup or a sync tool can round
file times) is checked again, without a download. A model that isn't downloaded
is offered once, `Download <model> (<size>)? [Y/n]`, only when stdin and
stderr are terminals and `--json` is off; yes downloads, verifies, and loads
it, then the piece is tried again. One that is here with a damaged or missing
file is offered the same way, and the question says so. Otherwise the command
answers `model-unavailable`, says which of the two it is, and names
`enbate7 model install`, which fixes both.

The service skips silence (a piece the speech detector hears nothing in, once
it is installed, unless a second of it rises clearly over a steady background
noise such as a fan; a stock phrase like "Thank you." decoded from such a piece
is dropped), and only a file with no speech at all answers `no-speech`
(exit 4). stdout carries only the transcript or the `--json` reply (the same
`transcript` status `dictation stop --print` uses); a progress line goes to
stderr only when it is a terminal. Ctrl-C ends the command and its service,
printing nothing, with exit 130. It never pastes, records History, runs mode
processing, or logs the transcript.

`completions <shell>` prints a completion script for `hex` to stdout and
nothing else. The script is
generated at runtime from the same clap definitions every command parses, so
a new command or flag is in it without anyone writing the script out again;
`bash`, `zsh`, `fish`, `elvish`, and `powershell` are the shells.

```sh
enbate7 completions bash > ~/.local/share/bash-completion/completions/hex
mkdir -p ~/.zfunc && enbate7 completions zsh > ~/.zfunc/_hex
enbate7 completions fish > ~/.config/fish/completions/hex.fish
```

For zsh, put `~/.zfunc` on `fpath` before `compinit` runs, in `~/.zshrc`:
`fpath=(~/.zfunc $fpath)`. Elsewhere, write the script into a directory
already on `fpath`.

`model import`, `rename`, `repair`, and `remove` run in this process on every
OS; `hex models` is an alias for `enbate7 model`. An import's id is `custom-` and
the first 16 hex digits of its SHA-256, and every model command takes it. One
that is missing or changed answers `model-unavailable` with the reason.
An import offers the languages its `general.languages` declares (`nb` is
Norwegian Bokmål); a Parakeet whose header carries a language prompt
(`stt.parakeet.prompt.dictionary.locales`) or a GigaAM whose header carries a
language table (`stt.gigaam.language.codes`, GigaAM Multilingual) is given the
selected language.
Importing the same file again rereads what its header declares.
`model list` also looks in the Hugging Face cache and says where each model
comes from (`download`, `hex`, `imported`, or `found: owner/name@abcdef1`); a
compatible file there that isn't a catalog model is listed as `custom-<first 16
hex of its blob>` `(not tested by Enbate7)`, and `model use` with that id checks it
in full and uses it where it is. `remove` deletes a downloaded catalog model
(or Enbate7's copy of an import) as the picker's Delete does, and refuses the
selected model; on a found file it only forgets it (see [Speech models](../README.md#speech-models)).
`model list --json` also gives each model `supports_language_detection`
(it offers `auto`), `accepts_language_hint` (whether the selected language
reaches transcription; `false` for models that transcribe every language they
know whatever is selected), `realtime` (seconds of speech per second of
transcription, `~33x` → `33`; `null` where Enbate7 has no figure, as for imports),
and `architecture` (`parakeet`, `whisper`, `qwen3_asr`, `cohere_asr`,
`cohere_v2`, `gigaam`, `sensevoice`, `granite_speech5_ctc`, or `voxtral`). A
found file Enbate7 hasn't checked reports `null` for the first three and the
architecture its header declares. All four are optional, so a reply from an
older Enbate7 reads without them.

`tinyasr_arabic` (TinyASR Arabic) is a small second choice for Arabic beside
`qwencleo_asr_1_7b`, which stays the default: two files, 33 MB together, that
always run on the CPU. It isn't a GGUF, so it has no `architecture`.

`model use` switches only to a downloaded model and checks it on disk; it never
downloads or repairs one (`model install` does). It keeps that model's own
remembered language, as the menu bar does; `--language`
overrides only the language, and must be one the model supports.
With Labs › Only my languages on, `--language` also takes a comma list such
as `en,es`: the model is set to Auto and `labs.auto_languages` to that list, so
a dictation is transcribed only in those languages. Every listed language must
be one the model supports, and the model's Auto must be one the lab can limit
(Whisper, Qwen3-ASR, and Cohere Transcribe 2 pick among the languages;
Parakeet v3, its kin, Nemotron 3.5, and Granite block alphabets none of them
use);
otherwise it answers `invalid-value`, and with the lab off `disabled`. The
list is shared by every model, and `enbate7 settings set labs.auto_languages
en,es` (or a JSON list; `[]` clears it) sets it alone.

`model switch` asks the running Enbate7 to swap the dictation model and
language with the other choice Labs › Model switch shortcut saved
(`model_switch_other`), exactly as its key does, through the same
installed-only preparation as `model use`. It answers `busy` while Enbate7
records or has accepted dictation jobs pending, and once the new model loads
both selections are saved together;
a failed preparation keeps the active model and the saved choice. Pressing
the key again, or running it again, swaps back. It never downloads: an other
model that isn't installed answers `not-installed`, a current model that
can't be the saved other choice answers `unavailable`, the selection already
running answers `changed: false`, and with the Lab off it answers
`unavailable`.

`vocabulary` edits the shared vocabulary through the
running Enbate7, which saves settings and reloads them as a window edit would.
Terms match in any case; `add` of a term already listed only merges new
spellings, and replies `changed: false` when there are none.

`quit` and `restart` without `--force` are refused with `busy` when the
listener doesn't answer whether it's recording; no listener, or one waiting for
setup, counts as idle. On Linux an Enbate7 its systemd unit runs restarts through
the unit (after writing this desktop's `session.env`); elsewhere `restart`
waits for the old Enbate7 to drain and exit, then runs `enbate7 start`.

On Linux, an older Enbate7 an update left running (from before `hex` commands
moved to the local API) answers only on its `service.sock`. Every control
command and `enbate7 start` then answer `outdated` (exit 1) instead of
`not-running`, and `enbate7 restart` restarts its systemd unit into the installed
build and waits for it to answer (#915); one not run by the unit has to be
quit from its window or tray.

`model install` with Enbate7 running downloads in the background, as Settings
does; with no Enbate7 running it downloads here (on macOS through an embedded
service, as `enbate7 transcribe` does) and then selects the model, printing progress (the source-install step `enbate7 model
install`). An Enbate7 that starts while the download runs makes the switch instead.
`model status`, `devices`, `check`, and `model transcribe` are local tools on Linux
and Windows and take the selected model unless one is named; macOS answers
`unsupported`.

`start` and `restart` keep the `HEX_*` environment (`HEX_RETAIN_DICTATION_AUDIO`,
`HEX_DISABLE_UPDATES`, and so on): macOS opens apps without the caller's
environment, so Enbate7 passes each `HEX_*` variable to `open --env`. `start`
takes them from the shell that runs it, `restart` from the running Enbate7. The
values are never logged.

`annotate` (or its old name `capture`) drives Annotate
in every macOS, Linux, and Windows build; with `capture.enabled` off it refuses with
`feature-off`. On Linux, `list` and `show` run in the
`hex` process itself and `start`, `stop`, and `cancel` are handed to the
running Enbate7's listener, as is `status`. On Windows every `annotate` command
goes to the running Enbate7. `capture stop` replies at once with the bundle
path while the words and files are written in the background; `capture status`
lists bundles still writing and the last outcome (`last`: `bundle`, `stage`
of `done`, `failed`, or `cancelled`, and for a written bundle `words`, `gaps`,
`missing_transcript` (why it has no words), and `audio_stopped_at_ms` when Enbate7
had to stop keeping its audio, a streamed capture past its 8 h disk guard or a
failed audio write). A start while two captures
are still writing is refused with `busy`. Every action is idempotent.

`<capture>` is a bundle name (`<id>.hexannotation` or `<id>.scrawl`, the extension
optional), a path, or `latest` (newest readable completed package, not a paste receipt).
`show` reads [both formats](hex-annotation.md) in place. `list` and `show` read
the captures folder without needing the listener. An unknown capture is refused
with `not-found`.

## Exit codes

```ts
0  the command ran, or there was nothing to change (`changed: false`)
1  Enbate7 refused or failed it (an error reply), or the transport failed
2  usage error (clap)
3  Enbate7 isn't running (code `not-running`); control commands never launch it
4  `dictation start --print`, `dictation stop --print`, or `enbate7 transcribe` heard no speech (code `no-speech`); nothing printed
130  `enbate7 transcribe` or `enbate7 model install` ended by Ctrl-C; nothing printed
```

## Transport

The CLI reads the owner-only discovery file
`~/Library/Application Support/oolha/local-api.json` (`HEX_APPLICATION_SUPPORT_DIR`
overrides the folder), checks that its pid is alive, and sends one
`POST /control` to `127.0.0.1:<port>` with `Authorization: Bearer <token>`.
The route is on in the desktop apps on macOS, Linux, and Windows, and in
Linux's headless `hex service` (which runs the same app without a window); the
transcription-only `hex service` on macOS and Windows, and `service --embedded`
everywhere, doesn't offer it (`404 control-unavailable`). Linux and Windows
Enbate7 publish the same local API (the discovery file lives in
`~/.local/share/oolha` and `%APPDATA%\oolha`) and answer `/control` through the
shared `control::host` adapter.

- Request bodies are JSON up to 64 KiB; replies are at most 1 MiB.
- Every command with a fixed wait answers within 10 s (`504
  control-timeout` otherwise); the CLI waits 15 s. `dictation start --print`
  gets 31 min 5 s, its recording cap, and the CLI waits 31 min 10 s.
  `dictation stop --print` has no fixed deadline: the CLI waits until the
  transcript, a failure, or a cancel answers it, so a remote request may take
  as long as the provider needs. A caller's own runtime may impose a limit.
- A waiting `dictation stop --print` runs on its own local API thread rather
  than one of the four connection workers, so `/health` and other routes keep
  answering; a CLI that goes away is answered harmlessly.
- A waiting `dictation start --print` holds one of the local API's four
  connection workers until its recording ends or it hits that cap, even if
  the CLI that asked is killed: it answers a dropped receiver harmlessly,
  never pastes, and frees the worker only then.
- Every answer the app gives is `200` with a `ControlResponse`, refusals
  included. Transport-level failures use HTTP status codes:
  `400 invalid-control-command` (malformed or unknown command),
  `404 control-unavailable` (no control host), `413 control-too-large`,
  `503 control-busy` (too many in flight) or `control-unavailable`, and
  `504 control-timeout`. Bad or missing tokens get `401` like every other
  route.

`enbate7 transcribe` uses that same owner-only discovery file and bearer token
(or, with Enbate7 stopped, the endpoint and token its embedded service prints),
but sends the file one 30 s piece at a time, as 16 kHz mono WAV, to
`POST /transcriptions?model=<id>&language=<code>` with `Content-Type:
audio/wav`. The route answers each piece's transcript
(`{"transcript": "…", "durationMs": …}`) or a code such as
`model-not-ready`, `unsupported-audio`, `queue-full`, or `resource-exhausted`.

## Wire format (version 7)

Requests are flat objects tagged by `command` (kebab-case):

```json
{"version": 7, "command": "settings-set", "key": "sound_effects", "value": "off"}
{"version": 7, "command": "dictation", "action": "start"}
{"version": 7, "command": "dictation", "action": "start", "print": true}
{"version": 7, "command": "dictation", "action": "stop", "print": true}
```

```ts
status | quit {force} | restart {force}
dictation {action, print?, raw?}                 action: start | stop | toggle | cancel;
                                                 print (start and stop) answers `transcript`
paste-last
typed-text
settings-get {key?} | settings-set {key, value} | settings-apply {values}
model-list | model-use {model, language?} | model-switch {model, language?} | model-install {model, language?} | model-cancel
window-show {pane?} | window-hide
onboarding-reset
history-clear | check-for-updates | launch-at-login {enabled?}
vocabulary-list | vocabulary-add {term, sounds_like} | vocabulary-remove {term}
scrawl-capture {action}                          action: start | stop | cancel | status; Annotate
scrawl-capture-list {limit?} | scrawl-capture-show {capture}
```

Optional fields may be left out. `enbate7 start` and `enbate7 logs` are local and have
no wire form. `history-clear` has no confirmation field: the CLI asks for
`--yes` before it sends it. `enbate7 transcribe` also has no `/control` wire form:
it sends the WAV itself to `POST /transcriptions` (see Transport above).

Replies are tagged by `status`:

```json
{"version": 7, "status": "done", "message": "Started dictation", "changed": true}
{"version": 7, "status": "error", "code": "not-recording", "message": "…"}
{"version": 7, "status": "settings", "settings": [{"key": "sound_effects", "value": true,
  "kind": "bool", "writable": true, "about": "Play recording and error tones"}]}
{"version": 7, "status": "models", "models": [{"id": "parakeet_v3", "name": "…",
  "languages": ["en", "…"], "size": "…", "installed": true, "selected": true,
  "streams": true, "vocabulary": "bias", "supports_recognition_hints": false,
  "source": "hex", "supports_language_detection": true, "accepts_language_hint": false,
  "realtime": 33.0, "architecture": "parakeet"}]}
{"version": 7, "status": "vocabulary", "entries": [{"term": "OpenCode",
  "sounds_like": ["open code"]}, {"term": "Rune"}]}
{"version": 7, "status": "scrawl-capture", "changed": true, "state": "idle",
  "bundle": "…/captures/1792933491953.scrawl", "elapsed_ms": null,
  "finishing": ["…/captures/1792933491953.scrawl"], "last": null}
{"version": 7, "status": "scrawl-captures", "captures": [{"id": "1792933491953.scrawl",
  "bundle": "…", "created_at_ms": 1792933491953, "duration_ms": 4000, "mode": "window",
  "app": "Brave", "words": 12, "sent_to": null,
  "queued": false}]}
{"version": 7, "status": "scrawl-capture-detail", "id": "…", "…": "the list's fields",
  "window_title": "…", "transcript": "…", "note": null, "missing_transcript": null,
  "marks": 2, "keyframes": 3, "video": "…/video.mp4", "audio": null,
  "contact_sheet": "…/contact-sheet.jpg"}
{"version": 7, "status": "transcript", "text": "Ship it."}
```

`done.changed` is `false` when the command found things already so ("Already
recording", "The window isn't open"). Setting `kind` is one of `bool`,
`number`, `integer`, `choice` (with `choices`), `text`, `shortcut`, `path`, or
`json`; `value` is `null` for an unset optional setting.

### Status

```json
{
  "version": 7, "status": "status",
  "app_version": "2.3.1", "pid": 31708, "memory_footprint_bytes": 412000000,
  "listener": {"running": true, "status": "Listening"},
  "capture": {"state": "idle", "recording": null, "pending_jobs": 0},
  "model": {"id": "parakeet_v3", "name": "…", "language": "en", "installed": true,
            "preparing": null, "downloaded_bytes": 0, "error": null,
            "backend": {"kind": "vulkan", "device": "AMD Radeon RX 9060 XT",
                        "crash_fallback": false},
            "fallback": null},
  "remote": {"backend": "console", "model": "gemini-helium",
             "readiness": {"state": "ready"},
             "use_for": {"dictation": true, "annotate": false}},
  "features": {"release_microphone_while_idle": false, "history_retention": "week"},
  "permissions": {"ready": true, "microphone": "ready", "accessibility": "ready",
                  "transcription_model": true},
  "window": {"open": false, "pane": null},
  "update": "current",
  "labs": ["live-text"]
}
```

```ts
listener.status     Enabled | Waiting for setup | No microphone | Stopped (running false)
listener.shortcuts  Wayland portal only: [{"name": "Dictation", "trigger": "Super+D"}], the keys the desktop
                    granted (changed in its settings or not); trigger null when it refused one
capture.state       idle | recording | transcribing | unknown (the listener didn't answer or stopped)
capture.recording   dictation | service | null
model               the saved selection; installed is about that model
model.backend       {"kind", "device", "crash_fallback"} for the model actually loaded, or null before a
                    load and once it unloads; kind is cpu, vulkan, cuda, rocm, metal, or another backend's
                    name, device is the backend's own description (usually the processor name on the CPU), and
                    crash_fallback is true when the GPU crashed twice starting and this launch stays on
                    the CPU. macOS omits it (null)
model.fallback      {"id", "name", "language", "reason": "missing" | "changed" | "labs-off"}, the
                    model Enbate7 runs while the saved one can't, or null
permissions.*       ready | needs-request | needs-settings | needs-restart
window.pane         settings | modes | history | …
update              current | checking | available | unavailable
```

`memory_footprint_bytes` is the physical footprint Activity Monitor shows.
`permissions.transcription_model` is about the model Enbate7 runs, the
fallback included, so a missing import with a downloaded fallback is ready.
`labs` lists the Labs features turned on; older Enbate7 omits it.

### Error codes

```ts
not-running            Enbate7 isn't running (CLI only; exit 3)
outdated               Linux: an older Enbate7 an update left running; run `enbate7 restart` (CLI only)
transport              the request couldn't reach Enbate7 or its reply was unreadable (CLI only)
version-mismatch       this hex speaks another control version; use the running app's hex
unknown-setting        no such key (the message suggests a near match)
read-only              the key can't be set here (the message says where)
invalid-value          the value doesn't parse or is out of range
confirmation-required  clears history; pass --yes
shortcut-in-use        another Enbate7 shortcut already uses that binding
not-found              no such capture (or no readable supported annotation manifest),
                       or no connected microphone for `dictation --mic`
unknown-model          no such model id (`enbate7 model list`)
model-unavailable      an imported model that is missing, changed, or behind its Labs toggle,
                       or one `enbate7 transcribe` named that isn't downloaded or ready
not-installed          `model use` on a model that isn't downloaded (`enbate7 model install`)
disabled               a Labs toggle the command needs is off (the message names it)
not-ready              Enbate7 is waiting for setup (permissions or the dictation model)
busy                   something is in progress (recording, a full queue), or the
                       listener couldn't confirm it's idle
resource-exhausted     a running Enbate7 refused a `enbate7 transcribe` piece as too large or too long
discarded              `stop` dropped the clip: no audio yet, or silent; nothing transcribes
no-speech              `dictation start --print` or `stop --print` heard no speech, or `enbate7 transcribe`'s file had none; nothing printed (exit 4)
not-recording          `dictation stop --print` with nothing recording
unavailable            a part of Enbate7 the command needs isn't available
unsupported            this build or OS can't do it (e.g. restart from a development binary)
failed                 Enbate7 tried and failed (the message has the cause)
internal               reading or saving settings failed
```

## Settings

Keys are dotted paths into `settings.json`. `enbate7 settings list` prints every
key with its kind and description; `enbate7 settings list --json` adds `choices`.
Changes go through the same rules as the window and are saved by the app,
which then reloads them live; an open window adopts the change unless it has
an unsaved edit.

`enbate7 settings apply <file|->` reads one JSON object of key to value and applies
it all or none: undeclared settings keep their values, and dependent keys may
come in any order. `transcription.model` and `transcription.language` are
selected, never downloaded. With Enbate7 running the values are saved and adopted
live as `set`; with it stopped they are written to `settings.json` under the
service lock (Linux), waiting up to 35 s for an Enbate7 that holds it.

On macOS, Windows, and Linux on X11, `keyboard_model_switching.enabled` opts
into switching the shared speech-model picker on keyboard input-source changes.
The JSON setting `keyboard_model_switching.mappings` maps enabled input-source
IDs to a model and a language it supports, for example
`{"com.apple.keylayout.Spanish":{"model":"parakeet_v3","language":"es"}}`.
Source IDs are macOS input-source IDs, Windows keyboard layout handles
(`04190419` for Russian), or X11 XKB layouts (`ru`, `de(neo)`). Omit a source
for "Don't switch". Automatic switches load
installed models only; they never download them. A due switch waits while a
dictation records.
Enabling or editing the active mapping applies it; launching Enbate7 does not
reapply it. Wayland has no general
protocol for the active layout, so there Enbate7 keeps the settings but does not
observe input-source changes or show these controls.

On macOS and Windows, `labs.app_model_switching` opts into switching the
shared speech-model picker per dictation mode. Each mode, Global included, may
carry `speech`, a model and a language it supports, for example
`{"model":"parakeet_v3","language":"es"}` in
`dictation_processing.default_mode` or `dictation_processing.modes[]`; omit it
for "Don't switch". When the app in front changes, Enbate7 matches the mode by
application, waits 300 ms, then prepares its choice through the same
installed-only path as a manual pick; it never downloads a model and a
dictation holds a due switch until it is idle. Matching is by application on
both macOS and Windows, and a mode's website rules are ignored, so a mode
chosen only by website never switches. Enbate7's own window, and a moment with no
app in front, are ignored: they neither schedule nor cancel a switch, so
enabling the lab while Enbate7 is in front applies nothing until you next focus
another app. Editing a mode's choice applies when you next focus an app whose
mode carries it. With keyboard switching also on, the switch that is due
later wins, and an app switch wins a tie in the same tick. Linux does not
support this lab.

- Booleans take `on`/`off`, `true`/`false`, `yes`/`no`, or `1`/`0`.
- Optional settings take `none` to clear them.
- `microphone` takes a device name exactly as Settings lists it, or
  `system-default` (or `none`) to follow the OS default input.
- `avoid_bluetooth_microphone` (default on) makes System default record from
  the built-in microphone, else another wired or USB input, when the OS
  default is a Bluetooth headset, so its audio stays out of call quality (on
  Linux, Enbate7 moves its PipeWire stream off a Bluetooth default source after
  opening it, so the headset may still switch to hands-free mode; see
  [Bluetooth headsets](linux.md#bluetooth-headsets)). A saved microphone and
  `--device` are always used as named.
- Shortcuts take text such as `option`, `right-command`, `option+shift+v`,
  `control+space`, `fn`, `f5`, or `left-option+right-option` (both Options
  held together). `left-` and `right-` apply to shortcuts without a key. On macOS, Windows and X11, `mouse4` and `option+mouse4`
  also work (Mouse 1/2/3 are left/right/middle). Key names resolve on the active keyboard
  layout, the OS's rules for Settings' recorder apply, and a binding another
  Enbate7 shortcut uses is refused with `shortcut-in-use`. `double_tap_only`
  needs a key chord, as in Settings.
- On Linux with `labs.standalone_special_keys` on (`enbate7 labs on
  special-keys`, off by default), a shortcut may use `menu`, `pause`, or
  `scrolllock`, alone or with modifiers, for example
  `enbate7 settings set dictation_hotkey menu` after remapping Caps Lock to Menu.
  Off, they are refused with `invalid-value`, and turning the toggle off puts
  a shortcut on one back to its default. Elsewhere one alone still needs a
  modifier.
- On Windows, `capslock` may be a shortcut alone out of the box, for example
  `enbate7 settings set dictation_hotkey capslock`. Enbate7 keeps the Caps Lock
  presses it records or the shortcut fires on, so the lock does not flip.
  Only `insert`, `home`, `end`, `pageup`, and `pagedown` alone need
  Labs › Special keys alone.
- `second_dictation_hotkey` (unbound by default; `none` clears it) is a
  second shortcut that dictates exactly as `dictation_hotkey` does, such as a
  key on an external keyboard. It acts only while
  `labs.second_dictation_shortcut` is on (`enbate7 labs on
  second-dictation-shortcut`) and shares no key with another shortcut. Linux
  and Windows need a key in it, as every shortcut there does.
- `model_switch_hotkey` (unbound by default; `none` clears it) swaps the
  dictation model and language with `model_switch_other`, and back. It acts
  only while `labs.model_switch_shortcut` is on
  (`enbate7 labs on model-switch-shortcut`) and `model_switch_other` names an
  installed model and language, and shares no key with another shortcut.
  Every OS needs a key in it. Enbate7 never downloads the other model for it:
  while it is missing, the key does nothing and says so.
- `extra_dictation_hotkeys` (macOS, an empty array by default) holds up to
  four more dictation shortcuts, each `{"binding": ..., "mode": ...}`. A row
  acts only while `labs.more_dictation_shortcuts` is on (`enbate7 labs on
  more-dictation-shortcuts`) and shares no key with another active shortcut.
  `mode` is `hold_or_double_tap` (the default), `hold`, `tap`, or `double_tap`;
  `double_tap` needs a binding with a key and otherwise reads as
  `hold_or_double_tap`, except that Labs › Double-tap Option, Command, or Globe also
  allows a binding without one. Turning the Lab off keeps the rows saved.
- `json` settings (modes, extra dictation shortcuts) take the JSON value the file stores.
- `ui_language` takes `en`, `pl`, `zh` (Simplified Chinese), `zh-Hant`
  (Traditional Chinese), `ja`, `de`, `es`, `uk`, `pt`, `fr`, `ru`, `hu`,
  `tr`, `it`, `nl`, or `none` (follow the system language), the same languages Settings offers.
  Following the system, a Chinese locale with the Hant script or the TW, HK,
  or MO region shows Traditional Chinese; other Chinese locales show
  Simplified.
- Annotate (`capture.enabled`, on by default) exposes `capture.*` keys:
  `capture.enabled`, `capture.hotkey` (default `option+shift+s`),
  `capture.transcriber`, `capture.folder`, `capture.media_days`,
  `capture.bundle_days`, and
  `capture.show_overlays_in_recordings` (default off; on lets screen
  recordings, Enbate7's captures included, show its overlays). Capture shortcuts
  require a non-modifier key and must not collide with active dictation or
  Paste Last bindings.
- `arabic_dialect` is what TinyASR Arabic listens for, one dialect at a time:
  `ar-EG` (Egyptian, the default), `ar` (Standard), `ar-Levantine`, `ar-Gulf`,
  `ar-IQ`, `ar-MA`, `ar-DZ`, `ar-TN`, `ar-LY`, `ar-SD`, `ar-YE`, or `ar-MR`. Other
  models ignore it, and `transcription.language` stays `ar`.
- `transcription.model` and `transcription.language` are read-only here: use
  `enbate7 model use`. `transcription_recents` is read-only.

`recording_audio_behavior` also accepts `duck` (Lower audio): macOS and Linux
lower the default output, Windows lowers other apps' audio sessions.
`recording_duck_volume` sets the fraction of the original output volume (0–1,
default 0.2), applied on the next intentional capture when ducking is selected.

Writable keys: `release_microphone_while_idle`,
`sound_effects`, `sound_effect_volume`, `sound_theme`, `microphone`,
`avoid_bluetooth_microphone`, `recording_audio_behavior`, `recording_duck_volume`, `double_tap_lock`, `double_tap_only`,
`shortcut_mode`, `arabic_dialect`, `dictation_hotkey`, `paste_last_hotkey`, `raw_dictation_hotkey`,
`second_dictation_hotkey`, `model_switch_hotkey`, `model_switch_other`,
`labs.model_switch_shortcut`, `extra_dictation_hotkeys`, `labs.second_dictation_shortcut`,
`labs.more_dictation_shortcuts`, `labs.standalone_special_keys`, `labs.app_model_switching`, `show_dock_icon`, `vocabulary_boost`,
`labs.hud_height`, `labs.hud_bottom_gap`,
`dictation_processing.default_mode`, `dictation_processing.modes`,
`history_retention`,
`enable_on_launch`,
`paste_with_shift`, `ui_language`, `indicator_position`.

`transcription.recognition_hints` is deprecated: recognition hints merged into
the vocabulary. `get` returns the vocabulary's terms,
comma-separated, and `set` (or `apply`) adds the comma-separated names to it;
`list` leaves the key out. Model listings keep `supports_recognition_hints`
(true where the model reads the vocabulary as its prompt) beside the newer
`vocabulary`: `prompt`, `bias`, or `none`.

A test (`control::settings::tests::every_persisted_setting_has_a_cli_key`)
fails when a new persisted setting has no key here.

## Compatibility

`CONTROL_VERSION` is 7. A change that breaks a request or reply shape
increments it; adding a command, an optional request field, or a reply field
does not. A `hex` from a different version gets `version-mismatch`; use the
`hex` inside the running Enbate7.app, or restart Enbate7 after updating. Version 2
removed `permissions.input_monitoring` from the status reply; version 3 removed
`voice-action` and `features.voice_action`; version 4 removed `commands-retry`,
`settings-set.confirm`, `window-show` `commands`, `capture.recording` `voice`,
`features.commands`, and `features.command_model`; version 5 removed
`capture.capsule_flow`, the capsule prototypes' switch; version 6 removed
`window-story` and `labs.playground`; version 7 removed Meetings: the
`meeting-*` commands, `done.id`, the status reply's `meeting` and
`features.meetings`, the `meetings.*` settings, and the `meeting_*` Labs
features.
