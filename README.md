# Enbate7 · انبطح

Speak Egyptian Arabic mixed with English, and Enbate7 types clean English where
your cursor is.

It turns your speech into text on your own computer, then an AI model rewrites
that text in English: the Claude you already have, or Gemma 4 on your own Mac or
Linux computer. With Gemma 4, everything can happen on that computer, and neither
your voice nor your text is sent anywhere. There is no subscription of its own.

<img src="docs/images/output.png" width="640" alt="Enbate7's Output page with its AI model list open: Claude's models, and Gemma 4 on this computer">

## How it works

1. Hold the dictation shortcut, speak, and let go. It starts as Option on a
   Mac, the left Alt on Windows, and Alt+Space on Linux (Ctrl+Alt+Space on GNOME
   and KDE). You can change it in General.
2. [QwenCleo-ASR](https://huggingface.co/reomar15/QwenCleo-ASR-transcribe-cpp-GGUF),
   a speech model made for Egyptian Arabic mixed with English, writes down what
   you said. This happens on your computer. The first run asks which speech
   model to download.
3. Claude Sonnet, through Claude Code, turns those words into English. On a Mac
   or Linux, Gemma 4 can do it on your computer instead.
4. The English is pasted into the app you're in.

**What leaves your computer:** the text of what you said, sent to Claude. The
audio never does. The text isn't sent either with **Write in English** off, with
**Dictate without processing**, or with Gemma 4 chosen and **Use Claude if it
fails** off.

Once a day Enbate7 also asks GitHub for its latest version, sending only the
version you have.

## What it does

- **Write in English** (Output): on by default. Turn it off to paste your words
  in the language you said them.
- **AI model** (Output): Claude through Claude Code by default. On a Mac or Linux
  you can choose [Gemma 4 E4B](https://huggingface.co/unsloth/gemma-4-E4B-it-qat-GGUF)
  instead: a 4.2 GB download that then works offline, with no account, and uses
  about 4.5 GB of memory while you dictate. On Linux it uses your graphics card
  if it can, and is slower without one. If it fails, Claude can take over.
- **Dictate without processing** (Output): a second shortcut that pastes your
  words exactly as you said them, whenever you want Arabic instead of English.
  On a Linux desktop that gives apps no shortcuts, such as Sway, it is a command
  to bind there.
- **History**: your past dictations and annotations. Press a wrong word to
  correct it: the sentence is updated, ready to copy, and Enbate7 remembers the
  word next time.
- **Words** (History): the words you've saved. A note tells Enbate7 when a word
  applies, so it changes only where the sentence fits.
- **Annotate**: record the screen while you talk and draw. The result is
  copied to the clipboard, in English, for you to paste where you want.

<img src="docs/images/history.png" width="640" alt="Enbate7's History page: a saved word with its note and what it was heard as">

## Install

Everything is on [Enbate7's site](https://iknevo.github.io/enbate7/). The
finished apps are also under
[Releases](https://github.com/iknevo/enbate7/releases/latest).

To write in English you need one of these two:

- **Claude**, on Mac, Windows or Linux: [Claude Code](https://claude.com/claude-code),
  installed and signed in.
- **Gemma 4**, on Mac or Linux for now: a 4.2 GB download from the Output page.

The first time, Enbate7 asks which speech model to download, and General changes
it later:

- **QwenCleo**, the recommended one: 2.2 GB, and better at the English words you
  mix in.
- **[TinyASR Arabic](https://huggingface.co/TelegramMessenger/TinyASR)**: 33 MB,
  and runs without a graphics card, but weaker on English words.

**macOS** 15 or later, on Apple silicon, and **Linux** x64 with glibc 2.36 or
newer (Debian 12, Ubuntu 23.04, Fedora 37, or later):

```sh
curl -fsSL https://iknevo.github.io/enbate7/install.sh | sh
```

On **NixOS** the same command builds the latest release with Nix, which takes a
while the first time; run it again to update. To use Nix on another Linux, put
`ENBATE7_INSTALL=nix` before `sh`.

**Windows** x64, in PowerShell:

```powershell
irm https://iknevo.github.io/enbate7/install.ps1 | iex
```

Enbate7 looks for a new version once a day, or when you choose **Check for Updates**
in its menu, and downloads it; **Restart to Update** switches to it. Otherwise it is
installed when you quit on a Mac, and the next time Enbate7 starts on Windows and
Linux, where the old version comes back if the new one can't start.

Enbate7 was first called Oolha, and its app ID and data folder keep that name.

Windows and Linux are early: neither has been tried with real speech, and both
need a processor with AVX2 (2013 or newer).

The Mac app can also be downloaded in a browser. It isn't signed by a developer
Apple knows, so macOS blocks it the first time: open System Settings, Privacy &
Security, and press **Open Anyway**.

### Remove it

On Windows, use Settings, Apps. On macOS and Linux:

```sh
curl -fsSL https://iknevo.github.io/enbate7/install.sh | sh -s -- --uninstall
```

Your settings, history, annotations and models stay. To delete them too, which
can't be undone, add `--delete-data` at the end, or on Windows run this in
PowerShell:

```powershell
irm https://iknevo.github.io/enbate7/uninstall.ps1 | iex
```

An annotations folder you chose yourself is never deleted.

## Build it yourself on a Mac

You need [Rust](https://rustup.rs), CMake, and Apple's Command Line Tools
(`xcode-select --install`). Xcode isn't needed.

```sh
HEX_NO_APPLE_INTELLIGENCE=1 ENBATE7_LOCAL_SIGNING=1 \
  scripts/build-app.sh
```

The app is then at `target/app/Enbate7.app`. `ENBATE7_LOCAL_SIGNING=1` signs it with a certificate made for your
Mac, so your permissions survive the next build.

## Release notes

[RELEASE_NOTES.md](RELEASE_NOTES.md) is where each version's changes are written.
A release is refused without them, and they appear on its GitHub page and in the
app. [site/README.md](site/README.md) has the steps for a release.

## Licence

MIT; see [LICENSE](LICENSE) and
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), which also cover the work
Enbate7 is built on.
