# Windows

The Windows build is a Rune desktop app (a tray process; see
[The app](#the-app)), with WASAPI capture,
local `transcribe.cpp` transcription, a global shortcut, and generation-safe
automatic paste. Its daily-use surface includes live microphone, model, and
shortcut settings, Hold, Tap, and double-tap shortcut modes, Paste Last
Dictation, recording tones, a click-through HUD, retained History, text
replacements, a resident system tray, and per-user Launch at login. Global and
contextual Modes can rewrite completed dictation through the same
deadline-bounded OpenCode processing policy as macOS, then run ordered built-in
or user-defined TypeScript transformations.

The default shortcut is the left **Alt** key alone, the key under your thumb
where Option sits on a Mac.
In **Hold** mode, hold Alt while speaking and release it to transcribe and
paste. In **Toggle** mode, press Alt to start and again to finish, or press
the **Cancel** shortcut (Escape by default) to throw the recording away; Enbate7
takes that key only while a recording runs. Hold mode has no cancel shortcut
(releasing the hold transcribes and pastes). Alt is the shortcut only while it is held alone: another key, or a modifier
the shortcut doesn't include, joining it
makes an ordinary chord for the app in front (Alt-tab, Alt+F4, Alt+Shift for
the input language, or Ctrl on the way to Ctrl+Alt+V), which cancels the
press before anything is transcribed, and AltGr keeps typing on the layouts
that use it. A mouse click or a modifier joining a hold that is already 300 ms
old keeps recording instead, as on macOS (a modifier that starts another Enbate7
shortcut, such as Ctrl toward Paste Last, still hands the hold over), and a
click keeps Alt's release swallowed. With Labs › Hold through other keys, a hold that is already a
second old keeps recording through other keys too. Windows opens its
menus on an Alt tap, so Enbate7 swallows Alt's release when nothing joined it,
the way macOS keeps Option from opening its menus. A hold another key or
modifier joined leaves the release to the app, unless Enbate7 swallowed a key of
that chord too (Paste Last's V, say), which brings the mask back. Rebind it in
Settings if you rely on a bare Alt elsewhere. To let another app use the same
key, such as a Discord push-to-talk key, turn on **Share dictation shortcut
with other apps** in General: Enbate7 still reacts to it but passes its
key-down and key-up on, which can also trigger that binding in other apps.
It covers every dictation shortcut: the main one, Dictate without processing,
Second dictation, and Terminal paste. A key Enbate7 swallows while Alt or Windows
is held (Paste Last, Annotate, or the model switch) still masks that release
when shared.
In Hold mode, tap the shortcut twice within
300 ms to lock recording, then press it again to finish. Paste Last defaults to
`Ctrl+Alt+V`. After **Transcribe again › Replace** or **Use this version** on
the last dictation in History, Paste Last pastes the text History now shows, as
on macOS (#4197). Settings changes apply live or through an automatic listener
restart.

The Settings card reads **Enabled** when the shortcut works system-wide in every
app and **Disabled** when it does nothing.

## Streaming Dictation

With Parakeet Unified English on a GPU, Enbate7 streams audio into the model while
the shortcut is held, so release only decodes the last one to two seconds. The
same engine streams on macOS (Metal) and Linux (Vulkan). Each dictation logs
`source=stream` or `source=fallback` in `logs\process.log`; a stream that fails,
stalls past its deadline, or returns nothing falls back to transcribing the
whole clip. CPU devices (including ARM64) always use the whole-clip path. Set
`HEX_STREAMING=0` to force the whole-clip path.

## Requirements For Source Builds

- 64-bit Windows 10 or 11, x64 or ARM64.
- PowerShell 7 or Windows PowerShell 5.1.
- `winget` from Microsoft App Installer.
- Visual Studio C++ Build Tools, CMake, and the stable MSVC Rust toolchain.
- x64: the Vulkan SDK (`VULKAN_SDK` set), for the GPU backend.
- ARM64: Visual Studio's clang-cl and Ninja; ggml's ARM CPU backend refuses
  MSVC. Build with `CC=clang-cl`, `CXX=clang-cl`, `CMAKE_GENERATOR=Ninja`, and
  `TRANSCRIBE_CMAKE_ARGS=-DGGML_NATIVE=OFF -DGGML_OPENMP=OFF`, as
  `.github/workflows/check-windows.yml` does.

`.cargo/config.toml` links the C and C++ runtimes statically. Distributed builds
also set `TRANSCRIBE_CMAKE_ARGS=-DGGML_NATIVE=OFF`; without it ggml tunes its
CPU kernels to the build machine and the binary can crash on older CPUs.

An x64 PC below the release floor (for example Ivy Bridge: AVX and F16C, but no
AVX2) can still build from source. In PowerShell:

```powershell
$env:TRANSCRIBE_CMAKE_ARGS = "-DGGML_NATIVE=OFF -DGGML_SSE42=ON -DGGML_AVX=ON -DGGML_F16C=ON -DGGML_AVX2=OFF -DGGML_BMI2=OFF -DGGML_FMA=OFF"
$env:HEX_X86_BASELINE = "ivybridge"
cargo build --release
```

For an older x64 PC with SSE4.2 but no AVX (for example Westmere or Nehalem),
use `westmere` instead; that build only asks for SSE4.2 at startup:

```powershell
$env:TRANSCRIBE_CMAKE_ARGS = "-DGGML_NATIVE=OFF -DGGML_SSE42=ON -DGGML_AVX=OFF -DGGML_F16C=OFF -DGGML_AVX2=OFF -DGGML_BMI2=OFF -DGGML_FMA=OFF"
$env:HEX_X86_BASELINE = "westmere"
cargo build --release
```

A missing flag fails the build with the full value. After switching between this
build and a normal one, run `cargo clean -p transcribe-cpp-sys` first, so ggml
is configured from scratch. Such a build is not an official release, is slower
on newer CPUs, and never self-updates: every official artifact targets
x86-64-v3 and would not start on that PC.

Run the checked-in setup script from the repository root. It keeps an existing
compatible Visual Studio installation and installs only missing prerequisites.

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\setup-windows.ps1
```

The script also installs `rustfmt`, Clippy, and rust-analyzer, fetches Cargo
dependencies, and runs `cargo check --all-targets`.

## Smoke Test

List WASAPI inputs and the compute backends visible to `transcribe.cpp`:

```powershell
cargo run -- devices
cargo run -- model devices
```

Install the selected model (with Enbate7 stopped, `model install` downloads and
selects it in this process), load it, and transcribe a WAV file:

```powershell
cargo run -- model install
cargo run -- model check
cargo run -- model transcribe .\sample.wav
```

For Polish, name the multilingual Parakeet model:

```powershell
cargo run -- model install parakeet_v3 --language pl
cargo run -- model check parakeet_v3 --language pl
cargo run -- record --model parakeet_v3 --language pl --copy
```

Open the desktop application after the model is installed:

```powershell
cargo run -- app
```

The Settings card reads **Enabled** when the shortcut works system-wide in every
app and **Disabled** when it does nothing; its button and the tray's
**Enable / Disable Enbate7** switch between them. Enbate7 enables itself on launch by
default (**Enable on launch**). The microphone records only while you dictate.
Changing the
transcription model, microphone, dictation shortcut, double-tap behavior, or
Paste Last setting automatically restarts the listener; you do not need to
stop it first. Text replacements and feedback volume apply without a model
reload. Mode rules, OpenCode profiles, and ordered transformations are
snapshotted by the output worker and apply to the next completed dictation
without restarting capture. The command-line listener uses the settings saved
by the app:

```powershell
cargo run -- listen --model parakeet_v3 --language pl
```

`record` prewarms the selected model and opens the microphone before prompting.
Press Enter once to start, then again to stop. Captures shorter than 300 ms are
discarded. `--device` accepts a case-insensitive fragment from `devices`.

Runtime data is stored under `%APPDATA%\oolha`, except logs and speech models,
which belong to this computer and live in `%LOCALAPPDATA%\oolha`: on managed
networks Windows copies the Roaming folder to a server at every sign-in, which
hundreds of megabytes of models would slow down. An older Enbate7's `logs` and
`models` move there once (`app_paths::machine_local`); while a running Enbate7
holds them, the Roaming copy stays in use. Observations are in
`logs\live.ndjson`, and native/runtime diagnostics are in `logs\process.log`,
including every panic with its thread and backtrace. A worker that stops
unexpectedly leaves its cause there. `enbate7.exe` is a GUI program, so a launch
from Explorer, the Start menu, or login opens no console window. Run from a
terminal, it prints startup errors there, then the app leaves the terminal and
has no stdout or stderr.
Successful pasted dictations are retained, subject to the selected retention
window and hard size limits, in `history.json`. Captured audio is never retained
by default.

## Control commands

The `hex` control commands ([docs/cli.md](cli.md)) drive the running tray app
as they do on macOS: `status`, `start`, `quit`, `restart`, `dictation
start|stop|cancel|toggle` (with `stop --print`), `paste-last`, `settings`,
`model`, `window`, `vocabulary`, `history clear`, `check-for-updates`,
`launch-at-login` (the Run key), `onboarding reset`, `logs`, and `commands
init|check`, `annotate`, `meetings record|stop|copy-last`, `history`, and
`mcp`. They reach it through its local API (`local-api.json` in
`%APPDATA%\oolha` and the bearer-authenticated `POST /control`). Dictation commands go
to the listener's own loop as a shortcut press would, and `annotate`
start, stop, cancel, and status wait for its capture host. `history`,
`meetings`, and `mcp` work as on macOS. When Labs › Remote dictation is on, `enbate7 status` adds `Local model`,
`Remote model`, and `Use remote` lines ([docs/cli.md](cli.md)); its JSON
status includes the optional `remote` object at `CONTROL_VERSION = 6`.
`enbate7 restart` quits, waits for the drain, and starts `enbate7 app --hidden` again.

## Custom Transformations

The Transformations card in Modes always offers the built-in transformations.
Choose **Set up** there to create `~/.config/oolha/hex.config.ts` and load any
transformations registered by that config. Enbate7 runs the config in its embedded
JavaScript engine (QuickJS), so nothing else needs installing.

Transformations run in the displayed order after mode corrections and the
optional OpenCode rewrite. Reordering, adding, or removing them persists in the
global or contextual mode and applies to the next output job. Each
transformation call is limited to one second and the engine to 64 MiB; a
failed step preserves the previous pipeline output. Saving the config reloads
it; a config that fails to load keeps the previous one and shows its error in
the card.

## The App

`enbate7 app` (`--hidden` for a login launch) runs the tray app on Rune. Snapshot
fixtures without starting anything: `enbate7 app -- --snap out.png --scene modes`.

```ts
enbate7 app
├── named event already held -> signal it (the running app shows its window) -> exit
└── becomes the app                                   // windows::rune::open
    ├── the local API's POST /control -> control::host::answer
    ├── runtime thread: WindowsDesktopHost (listener, model preparation, OpenCode, transformations, updater), publishes every 250 ms
    ├── main thread: rune::App's winit loop and the window; rune::Tray runs on its own thread
    ├── --hidden -> windowless start; close -> hide (keep_running)
    ├── tray Show or a relaunch -> AppHandle::open (shows and focuses)
    └── tray Quit / Ctrl-C / restart into an update -> AppHandle::quit -> runtime stops the listener
```

- Quit Enbate7 in the window or the tray stops the listener and ends the app;
  closing the window only hides it.
- The window uses the shared Rune panes (General, Modes,
  History, the transcription picker, first-run setup) with Windows rows:
  Launch at login (the current-user Run key), no terminal-paste row. The
  sidebar footer holds Check for updates, and Download update for copies the
  installer didn't make; the installer's update themselves as on Linux
  (docs/linux.md, Updates And Validation). Shortcuts are recorded by
  polling the keyboard with the listener's hook suspended, because modifier-only chords never reach the window as key events.
- Models are prepared in-process through `transcription/preparation`; the
  runtime saves the selection when it is ready and restarts the listener.
- Enable on launch waits until first-run setup is ready (so the tour's
  practice can dictate), or the tour finished without a model.
- The dictation HUD is a Rune overlay (`rune_hud.rs`, shared with Linux): a
  HUD thread steps the shared indicator model and Dot scope, and the
  overlay's compositor draws each frame on the GPU with `rune_hud.wgsl`; Rune shows it in a topmost tool window
  with `WS_EX_NOACTIVATE|WS_EX_TRANSPARENT|WS_EX_LAYERED`, shown with
  `SW_SHOWNOACTIVATE`, 12 pt from the top or 24 pt above the taskbar. The
  same model, shaders, and overlay run on Linux; on Windows it is only
  type-checked.
- The same `App::on_window` hook drops the raw keyboard input winit's event
  loop registers (`windows/raw_input.rs`): Enbate7 reads no device events, and
  raw keyboard input plus Enbate7's own `WH_KEYBOARD_LL` hook made Windows stop
  calling every app's low-level keyboard hook while an Enbate7 window was in
  front, so NVDA's Insert and Caps Lock commands did nothing there (#3348).
- The listener's watchdog (`windows/input/watchdog.rs`) re-arms the
  keyboard and mouse hooks when the session's input stops reaching them.
  A streak's first line logs the app in front (file name only), whether it
  is elevated (`yes`, `no`, `refused` when Windows will not show Enbate7 its
  token, or `unknown`), and how long the hooks were silent; the recovery
  line logs the streak's length. Only when the window's token says
  elevated and Enbate7's says not does the watchdog log that once and skip the
  re-arm, since Windows keeps that input from Enbate7's hooks. A refused token
  proves no extra rights (anti-cheat, protected processes, another
  account), so it re-arms as before (#3633).
- The window gets the executable's icon from Rune's `App::on_window` hook
  (its HWND through `WindowHandle::with_raw_handle`) for the taskbar,
  Alt-Tab, and the caption. The native title bar keeps its icon and title,
  blended into the window: DWM paints the caption the theme's `bg_deep`
  (`DWMWA_CAPTION_COLOR`; Windows 10 has no caption colour and keeps DWM's
  own dark or light caption from `DWMWA_USE_IMMERSIVE_DARK_MODE`, and builds
  before 19041 keep the OS caption) and draws its text and buttons in the
  window's light or dark mode. The view re-applies both when the window's
  theme changes, and a window subclass re-applies that caption after a
  `WM_SETTINGCHANGE` while Appearance forces a theme different from the OS:
  winit repaints the frame from the OS theme on each one, and only reports
  `ThemeChanged` when the OS theme actually changed. The subclass removes
  itself when the window is destroyed.
- Without a tray (creation failed) closing the window quits Enbate7.

Automated checks do not replace physical smoke checks on native x64 and ARM64
Windows hardware before stable releases. To cross-check Windows targets from
Linux without a Windows host, use [cargo-xwin](https://github.com/rust-cross/cargo-xwin):

```sh
rustup target add x86_64-pc-windows-msvc && cargo install cargo-xwin
# clang-cl, lld-link, and llvm-lib must be on PATH (llvm-lib can be a
# symlink to rustup's llvm-tools llvm-ar).
mkdir -p /tmp/no-transcribe/lib
echo '{"libraries":[],"shared":false}' > /tmp/no-transcribe/lib/transcribe-link.json
# TRANSCRIBE_DIR skips the transcribe.cpp/Vulkan CMake build; nothing links in check.
TRANSCRIBE_DIR=/tmp/no-transcribe cargo xwin clippy --target x86_64-pc-windows-msvc \
  --all-targets -- -D warnings
```

For ARM64, add the `aarch64-pc-windows-msvc` target and set
`XWIN_CROSS_COMPILER=clang`: ring's aarch64 build forces the GNU-style
`clang` driver, which rejects the clang-cl `/imsvc` flags cargo-xwin passes
by default. Also set `CARGO_FEATURE_NO_NEON=1`: blake3 (through Rune) builds
NEON C that the xwin sysroot's `arm64_neon.h` macros break under that driver.

That checks every Rust path, including Rune, wgpu's DX12 and Vulkan
backends, and the Windows modules; it compiles C build scripts (ring) for
the target but never links, builds transcribe.cpp, or runs anything.
