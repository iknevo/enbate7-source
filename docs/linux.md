# Install Enbate7 On Linux

Enbate7 targets x86_64 and ARM64 (aarch64) Linux: i3/X11 and compatible wlroots-based Wayland
compositors such as Hyprland or Sway. Audio uses ALSA, including PipeWire systems
with ALSA compatibility. Inference uses Vulkan when available and can fall back
to the CPU. A GPU that hangs or fails while transcribing is remembered for
its current driver, and Auto transcribes on the CPU on it until the driver
changes. An integrated GPU slow enough to miss streaming deadlines is timed
against the CPU once, and Auto keeps whichever is faster. General ›
**Speech engine** picks Auto, GPU, or CPU
(`enbate7 settings set transcription_device cpu`). The window still needs a Vulkan driver, even with CPU
inference; `vulkan-icd-loader` alone is not a driver. Install a driver for your GPU
or a software Vulkan driver. See the Wayland requirements below.

x86_64 machines need a 2013 or newer processor with AVX2 (Intel Haswell / AMD Excavator or later); on an older processor Enbate7 shows a message and quits instead of starting.

An x86_64 PC below that floor (for example Ivy Bridge: AVX and F16C, but no
AVX2) can still build from source. Set `HEX_X86_BASELINE=ivybridge` and
`TRANSCRIBE_CMAKE_ARGS="-DGGML_NATIVE=OFF -DGGML_SSE42=ON -DGGML_AVX=ON -DGGML_F16C=ON -DGGML_AVX2=OFF -DGGML_BMI2=OFF -DGGML_FMA=OFF"`
for `scripts/build-linux.sh`; a missing flag fails the build with the full
value. After switching between this build and a normal one, run
`cargo clean -p transcribe-cpp-sys` first, so ggml is configured from scratch.
For an older processor with SSE4.2 but no AVX (for example Westmere or
Nehalem), set `HEX_X86_BASELINE=westmere` and
`TRANSCRIBE_CMAKE_ARGS="-DGGML_NATIVE=OFF -DGGML_SSE42=ON -DGGML_AVX=OFF -DGGML_F16C=OFF -DGGML_AVX2=OFF -DGGML_BMI2=OFF -DGGML_FMA=OFF"`
instead; that build only asks for SSE4.2 at startup.
Such a build is slower on newer CPUs, is not an official release, and never
self-updates, because every official artifact targets x86-64-v3 and would not
start on that processor.

Linux opens the same window as macOS and Windows: General, Output, History,
Meetings, Annotate, and Labs.
Paste on Wayland uses `wtype` where the compositor offers the virtual keyboard
protocol (wlroots compositors, niri) and the desktop's RemoteDesktop portal
elsewhere (KDE, GNOME). Shortcuts are general: the desktop's GlobalShortcuts portal when it has one, otherwise
your desktop's own keybindings running `hex` commands (see
[Shortcuts](#shortcuts)).

With **Labs › Compositor shortcuts** on (`labs.compositor_shortcuts`, off by
default), a Wayland compositor that advertises `xx_hotkey_manager_v1`
(wayland-protocols' experimental `xx-hotkey-v1`; Hyprland 0.57 and newer)
binds the shortcuts instead of the portal: Enbate7 asks for exactly the keys
Settings records, each as an unshifted keysym plus the modifiers, and the
compositor answers `bound` or `denied` and then sends presses and releases.
Settings shows a bound key as granted and a denied or revoked one as not
granted; the compositor's reason goes to the log. The bindings live only as
long as the listener's own Wayland connection, so stopping Enbate7 releases every
key and nothing is written to the compositor's config. Escape and mouse
buttons stay unbound, as on the portal. Without the protocol, or with the lab
off, the portal path above runs unchanged. Settings › Labs lists the card only
where the compositor offers the protocol (or while it is on). The `xx-`
namespace is experimental and will likely be renamed when it is stabilised.

With **Labs › Live typing** on (`labs.live_typing`, off by default), a hotkey
dictation's provisional words are an underlined input-method preedit in the
focused text field and the final text is committed through
`zwp_input_method_v2`, so it lands without the clipboard and Ctrl-V.
`zwp_input_method_manager_v2` is a wlroots-family protocol (Sway, Hyprland,
and other wlroots compositors); KWin and Mutter do not offer it, so KDE and
GNOME use the paste above. Enbate7 takes the input method when the capture
becomes intentional (the hold threshold, or at once in Toggle) and gives the
seat back at Finish or Cancel, including post-release processing; short taps
and chords create none. It falls back to the paste above when the compositor
does not offer the protocol, another input method (fcitx, ibus) holds the
seat, the focused field has no active text input, the final text is
multi-line, or the compositor does not answer in time. A CPU engine or a
model that cannot stream shows no provisional words while speaking, but the
final text still goes in through the input method. Enbate7 checks the
compositor's registry when the window loads: on a Wayland desktop without the
protocol (GNOME) Settings › Labs keeps its card, disabled while off, with a
note that this desktop offers no input method Live typing needs, and `enbate7 labs`
prints the same note in its list and after `enbate7 labs on live-typing`. The
toggle is not refused, and dictations paste normally. It has **not** been
verified on a real compositor yet; only its unit tests and the build ran.

With **Labs › Transform typed text** on (`labs.typed_text`, off by default),
Settings › Output adds a **Typed text** section whose shortcut
(`typed_text_hotkey`) is unbound until you record one. Pressing it while
nothing records clears the clipboard, sends Ctrl+A and Ctrl+C to the focused
field, runs the focused app's Output steps on the copied text, clears and
copies again to check the field still holds that text, then sends Ctrl+V to
replace it. Spoken formatting, spoken symbols, and filler words are
dictation-only and do not run on typed text. It takes the clipboard for the
job, including any paste still waiting to restore, and puts the saved
clipboard back 500 ms after the paste unless something newer replaced it. If
Enbate7 could not snapshot the clipboard, the result stays on it. Without
data-control on GNOME, text is read through `wl-paste`, the clipboard is
cleared through `wl-copy --clear`, and a result Enbate7 could not snapshot stays
on the clipboard. Because it sends Ctrl+A and Ctrl+C, it is not meant for
terminals. With **Terminal paste** on, it refuses before sending any
key: its Ctrl+V would become Ctrl+Shift+V. Select-all replaces the whole
field, so mixed formatting is not preserved, and on GNOME `wl-paste` may
briefly take focus. With the lab off, Output and the listener are unchanged
and the shortcut is not registered; `enbate7 typed-text` runs the same job from a
desktop keybinding, and refuses clearly when the lab is off, Terminal paste
shortcut is on, or Enbate7 isn't listening.



## One Enbate7 Process

Enbate7 on Linux is **one process per user** (and per data directory), not a
system-wide/root daemon. It owns the microphone, shortcuts, model downloads and
workers, sounds, paste, History, the recording pill, and the window. The window
is optional: closing it stops neither dictation nor a model download, and
launching Enbate7 again opens it. When the desktop has a tray (a
StatusNotifierItem host, such as Waybar, KDE, or Omarchy's bar), Enbate7 shows a
tray icon: click it to open the window, or use its menu: **Show Enbate7**,
**Paste last dictation**, the downloaded speech models, **Check for
updates** or, once one is ready, **Restart to update**, **Enable / Disable Enbate7**, and **Quit Enbate7**;
while Enbate7 records or transcribes, the menu and tooltip say so. Hosts that draw
theme icons, such as Plasma 6, GNOME's AppIndicator extension, and Waybar, draw
a symbolic mark in the panel's own text color, so it stays visible on a light
or dark panel. Plasma 6 recolors it only with icon themes that follow the color
scheme (Breeze and Papirus do); other themes show the mark's default color.
Plasma 5 also prefers the icon name but has no panel palette, so its color
there is untested. Hosts that don't use theme names get Enbate7's pixmap: white,
and black when the desktop's color scheme prefers light (Waybar also falls
back to it when it can't find the name). Enbate7 reads that setting when it
creates the tray, so a later switch applies at the next launch, and asks a
running Plasma session to reload icons after writing the mark.
Without a tray, quit with **Quit Enbate7** at the bottom of the window's
sidebar, the launcher's **Quit Enbate7** action, or `enbate7 quit`.

The window opens at 980×760 logical pixels and floats on tiling window
managers with no window rule: it maps with its minimum size equal to its
maximum, which sway, Hyprland, niri, and X11 managers such as i3 float, then
drops the maximum so you can resize it down to 860×560 or up to any size.
When the smallest connected screen can't fit 980×760 with room for a panel
(a 1920×1080 screen at 1.6× is 1200×675), a closed window opens as large as
fits that screen instead, never under 860×560.
macOS and Windows open the same resizable window.

Settings live in `settings.json` in Enbate7's data directory, the same file macOS
and Windows use.

```sh
hex                             # open the window, starting Enbate7 if needed
enbate7 start                       # start Enbate7 in the background; no window
enbate7 status [--json]             # query the running Enbate7, not an old log entry
enbate7 quit [--force]              # finish accepted work, release the microphone, exit
enbate7 restart [--force]           # restart the systemd unit in this desktop's environment
                                # (over SSH: the one it last ran in)
enbate7 settings set sound_effects off   # every control command (docs/cli.md)
journalctl --user -u oolha.service # diagnostics of the supervised process
```

When Labs › Remote dictation is on, `enbate7 status` adds `Local model`,
`Remote model`, and `Use remote` lines alongside the existing listener and
meeting fields ([docs/cli.md](cli.md)). `enbate7 app` is the same as `hex`,
`enbate7 start` runs `enbate7 app --hidden` in the
background and waits until Enbate7 answers, and `enbate7 stop` is the same as
`enbate7 quit`; older desktop and autostart entries keep working after an update
replaces only the executable. `enbate7 quit` and `enbate7 restart` refuse while a
dictation records or transcribes unless `--force`. Linux runs the same
control commands as macOS ([docs/cli.md](cli.md)): `settings`, `model`,
`window`, `vocabulary`, `history clear`, `check-for-updates`, `onboarding
reset`, `annotate status`, `launch-at-login` (the XDG autostart entry),
`logs`, `commands init|check`, `history`, `meetings`, and `mcp`.

A launch first asks the running Enbate7 over its socket. If one answers, it
forwards `Activate` with the launcher's `XDG_ACTIVATION_TOKEN` or
`DESKTOP_STARTUP_ID` and exits 0; the running process opens or focuses its
window. If none runs and the installer's (or Home Manager's) `oolha.service` user
unit is loaded, the launch writes an owner-only `session.env` and starts the
unit, which reports readiness to systemd (`Type=notify`) once its socket
answers, then forwards `Activate`. Otherwise (a custom data directory,
`cargo run`, a desktop without systemd) the launching process becomes Enbate7
itself. Two racing launches produce one Enbate7; the loser forwards and exits 0.

`session.env` holds the display and session variables, the cursor theme and
input method (`XCURSOR_THEME`, `XCURSOR_SIZE`, `XMODIFIERS`, `GTK_IM_MODULE`,
`QT_IM_MODULE`), and, when set, `XDG_DATA_DIRS` and the locale (`LANG`,
`LANGUAGE`, `LC_ALL`, `LC_CTYPE`, `LC_MESSAGES`). Missing display variables
explicitly clear stale Wayland/X11 values inherited by the user manager; missing
locale and data-directory variables are left to the user manager. A saved
`XAUTHORITY` whose file is gone (Xwayland writes a new cookie at each login, so
a reboot strands the old path) is replaced at startup by the user manager's
current value, or dropped so Xlib uses `~/.Xauthority`. A unit started with no
display at all (the desktop never imported its environment into systemd) adopts
the user manager's `WAYLAND_DISPLAY`, else the newest Wayland socket of yours in
`XDG_RUNTIME_DIR` that answers. One started with only Xwayland's `DISPLAY` does
the same when `XDG_SESSION_TYPE` is `wayland` (from Enbate7's environment, else the
user manager's): it takes the manager's live `WAYLAND_DISPLAY`, else the newest
answering socket. Any other explicit session type (`x11`, `tty` from startx,
`mir`, …) keeps its X display even when the user manager still names a nested
compositor or another login's display, so paste keeps reaching X11 apps; only
an absent type adopts a live manager display. Launchers (`hex`, `enbate7 start`,
`enbate7 restart`) make the same decision before they write `session.env`, so the
service and the launcher agree on the session; a launcher never adopts without
a display, and when it would start the unit with nothing to write it still
refuses with "Start Enbate7 from your graphical login session". Without the
adoption, a Wayland desktop's paste goes through XWayland, which native Wayland
windows never see, and restoring the clipboard clears the compositor's.
Hyprland imports nothing by default; add this to its config so the service, its
paste helpers, and the HUD get your session:

```ini
exec-once = dbus-update-activation-environment --systemd WAYLAND_DISPLAY XDG_CURRENT_DESKTOP
```

When the HUD can't show, Enbate7's log says why: no display, no layer-shell (and
no XWayland), or the overlay failing to open, with its error. No
permissions are granted. The unit is `PartOf=graphical-session.target`;
desktops managing a custom session target must bind its lifetime to their
login/logout lifecycle. Systemd restarts a crashed Enbate7 (`Restart=on-failure`)
without a window; after **Update**, the restarted Enbate7 reopens the window.
There is one Enbate7 per user: a launch from another desktop session restarts the
supervised unit in the new session, and refuses to take over an unsupervised
one (quit it first). An unsupervised Enbate7 (no unit, as in a Flatpak) quits like
`enbate7 quit` when its running display connection breaks (logout, compositor
exit), so the next session's launch starts it fresh; a display, GPU, or window
that fails to open still leaves dictation running without the window.

The socket is owner-only in Enbate7's data directory, with same-user peer
credentials, versioned bounded frames, bounded queues, and I/O deadlines. It is
not a network API or the macOS embedded transcription SDK service. It carries
`Activate`, `Status`, and Annotate's recording commands. The `hex` control
commands reach Enbate7 through its local API's `POST /control`; dictation
commands go straight from there to the listener, never through the window.
The local API's `/dictations` (the TypeScript SDK's `hex.dictation`) also
records on the listener while Enbate7 is listening, as on macOS: one capture at a
time, so a client's dictation and the shortcut never end each other.

For development, run `cargo run --release`. `hex dictate` remains an explicit
foreground diagnostic listener without the window or HUD and cannot coexist
with Enbate7's listener. Like `hex service`, it adopts the session's Wayland
display when its shell has none, or only Xwayland's `DISPLAY` on a Wayland
login (#756, #1506). `hex` commands reach only the
service listener, so a foreground `hex dictate` receives none and says so at
startup when no shortcut is bound. With
`HEX_APPLICATION_SUPPORT_DIR` set, launches never start, stop, or restart the
installed user unit; they forward to the Enbate7 using that data directory or
become it. `HEX_SYSTEMD_UNIT` names another unit for isolated tests.
`enbate7 logs -n 40` is the diagnostic-log view (`enbate7 status --lines` is gone).

The window runs on Rune's app lifetime (`rune::App`): Enbate7 starts it without a
window, each `Activate` opens or focuses it with the forwarded token (on
Wayland through `xdg_activation_v1`; without a token most compositors only
mark it urgent), and closing it keeps the window's state for the next open.

## Install From Source

Install the native dependencies and, for a source build, the Rust toolchain:

```sh
sudo pacman -S --needed base-devel git rustup python alsa-lib curl jq openssl xxd \
  util-linux libxkbcommon libxkbcommon-x11 libx11 libxcb openblas \
  vulkan-headers vulkan-icd-loader \
  shaderc spirv-headers clang cmake pkgconf wl-clipboard wtype
rustup default stable
```

Build Enbate7 as your desktop user, then open it:

```sh
git clone https://github.com/iknevo/enbate7.git
cd enbate7
cargo build --locked --release
./target/release/hex
```

`scripts/build-linux-release.sh` builds the portable program the **Build Enbate7**
action offers, inside a Debian 12 container.

## Dictate

Hold **Alt-Space**, speak, then release. Double-tap the shortcut to keep
recording (a first press held 300 ms or longer is a hold, never the first
tap), and press the same chord again to finish. **Shortcut mode** picks how the shortcut
triggers: **Hold or double-tap** (the default), **Hold**, **Tap** (starts and
stops with single presses), or **Double-tap** (waits for two complete taps,
and needs a shortcut with a key).
**Ctrl-Alt-V** pastes the last dictation again. Settings shows listener state,
Start/Stop, and operational errors. Changing a shortcut or a setting the
listener reads at start temporarily stops listening and restores the previous
running state after the edit.

Modes apply corrections, OpenCode rewriting, and transformations per
application or website; the application picker lists `.desktop` entries. On
X11, Enbate7 reads the focused application from the active window's process name
(`code`, `chrome`). On Wayland, compositors with the foreign-toplevel protocol
(wlroots compositors such as Sway, niri, Hyprland) report the activated
window's app ID, which Enbate7 names by its `.desktop` entry
(`google-chrome-stable`, `firefox`). GNOME and KDE don't report it, so the
Global mode applies there.

Website rules read the focused page's address through AT-SPI, the desktop
accessibility bus, on X11 and Wayland. Firefox exposes it whenever the
accessibility bus is running. Chrome and other Chromium browsers expose it
only with accessibility turned on: launch them with
`--force-renderer-accessibility` (for example in
`~/.config/chrome-flags.conf`), or run a screen reader. Without it, the
application rule applies. Completed dictations are kept in History.

Meetings reads a browser call's page the same way, from every window of the
browser holding the microphone (found by process, since GNOME and KDE name no
focused window and a call often runs behind another app). A call on a known
site (Google Meet, Teams, Zoom on the web…) is then named after it and follows
its own choice or the default, Always record included. When the pages can't be
read (Chrome without `--force-renderer-accessibility`), a window title can
still name a Google Meet call ("Meet - abc-defg-hij"; Chrome's English notes
such as "Microphone recording" are left out). Other calls in such a browser
are offered as a "Browser call" after 20 s, as before. A Flatpak or Snap
browser's windows may not be found, since its accessibility connection can
belong to its sandbox's proxy rather than the browser; its calls are offered
the same way.

**Turn off the mic when not dictating** (General) releases the microphone between dictations; it then opens
on the shortcut press without pre-roll. The start sound and the HUD answer the
press at once; recording and the HUD's level begin with the microphone's first
audio, and the log says how long that took (`the microphone opened for a press`).
**While dictating** can mute the default
output through `wpctl` (PipeWire) or `pactl` (PulseAudio), or pause playing
MPRIS media players over D-Bus, once the hold passes 300 ms, so shortcut chords
and short taps never do; Enbate7 restores only what it changed.
General's **Microphone** list and `hex devices` name the sound server's
microphones when `pactl` can list them (PipeWire's PulseAudio server or
PulseAudio), since the sound server holds the cards and ALSA's own devices for
them would not open. Enbate7 opens ALSA's default device and moves its own stream
to the microphone you picked. Without `pactl`, the list names ALSA's devices.
A microphone saved earlier under an ALSA name stays chosen and opens as before.
While a picked microphone won't open (or Enbate7's stream can't be moved to it),
System default records and Enbate7 keeps trying the picked one every few seconds,
warning once rather than on every try.
The same holds when no microphone is there at all: System default is retried
every few seconds, and the formats it refuses are warned about once, then
logged at debug while each try fails the same way.
This needs ALSA's default device to go through the sound server
(`pipewire-alsa`, or PulseAudio's ALSA plugin). Without it, ALSA's default is a
sound card (the first one, unless ALSA's configuration names another), so
neither a picked microphone nor System default records from the microphone
named. Enbate7 notices when the sound server lists none of its streams after an
open; General lists the inputs again, and the **Microphone** row says so and
suggests installing `pipewire-alsa`, then restarting Enbate7 (#3970). When that
card has no microphone at all (an HDMI-only first card), ALSA's default fails
to open before any stream exists; if the sound server lists microphones, Enbate7
shows the same note and the open error (in `enbate7 status` and the log) says to
install `pipewire-alsa` (#4599).
A dictation whose microphone stops mid-recording keeps the audio heard before
the loss, as on macOS and Windows: it is transcribed, kept in History and for
Paste last dictation, and copied instead of pasted (never with Live typing or a
YOLO Return), since whatever stopped the microphone may have moved focus. A
press still under the hold threshold reopens the microphone for the same press,
and one with nothing worth keeping fails as before (#3939).
After **Transcribe again › Replace** or **Use this version** on the last
dictation in History, Paste last dictation pastes the text History now shows,
as on macOS and Windows (#4197).

Cancelling shortcut capture preserves the old binding unless the new binding
has already been saved; listening resumes only if it was previously running.

### Bluetooth headsets

A Bluetooth headset can't play high-quality audio (A2DP) and use its
microphone at once. While any application records from the headset's
microphone, PipeWire (WirePlumber) or the headset switches it to the
hands-free profile (HFP/HSP): mono, call-quality sound in both directions.
This is how Bluetooth audio works, not something Enbate7 chooses, and how quickly
the headset switches back depends on the headset and WirePlumber's settings.

If Enbate7 records from the headset's microphone, **Turn off the mic when not
dictating** trades off differently on and off:

- **On** opens the microphone only when you press the shortcut,
  so each dictation switches the headset to hands-free and back. Playback
  drops out or pauses during the switch, and the microphone takes longer to
  open, so the first words can be lost.
- **Off** (the default) keeps the microphone open, so the headset stays in hands-free
  mode, with call-quality playback, for as long as Enbate7 listens.

The recommended setup is a separate microphone for input (the laptop's
built-in microphone or a USB microphone) and the Bluetooth earbuds for output
only. Pick that microphone in General's **Microphone** list, or make it the
system's default input (for example with `wpctl set-default`), so nothing
opens the headset's microphone.

General › Dictation's Bluetooth option (`avoid_bluetooth_microphone`, on by
default) helps only part of the way:

- It applies only while the microphone is **System default** and the default
  input is a Bluetooth headset. A Bluetooth microphone you picked in Settings,
  or `--device`, is always used as named.
- It needs another hardware input that isn't reported unplugged, and
  `pactl` (PipeWire's PulseAudio server or PulseAudio) to move the stream.
  With no other input, Enbate7 records from the headset.
- On Linux, Enbate7 can only open ALSA's default device, which is the Bluetooth
  source, and then moves its own stream to the other microphone. The stream
  is briefly on the headset first, so the headset may still switch to
  hands-free mode, and Enbate7 doesn't switch its profile back. Forcing the
  headset's profile is up to your sound settings.
- It changes only Enbate7's own recording, never other applications or the
  system default.

To avoid the switch entirely, use the recommended setup above.

With **Labs › AirPods direct microphone** on (`labs.airpods_direct_capture`,
off by default), Enbate7 captures wideband 16 kHz speech directly from paired Apple
AirPods over Bluetooth L2CAP/DoAP without opening the hands-free `bluez_input.*`
source, so stereo A2DP playback stays untouched while dictating. Between
dictations the L2CAP channels stay armed with microphone streaming off, keeping
AirPods stem media and noise-control gestures intact and capturing pre-press
words from AirPods' hardware ring buffer on shortcut press. **System default**
uses connected AirPods unless an external USB or FireWire microphone is the
system default, and General › **Microphone** also lists `<Name> (AirPods Direct)`
for explicit selection. If the AirPods refuse, cancel, or time out a microphone
start on every retry, Enbate7 fails that start and routes dictation to the regular
PipeWire input for the next two minutes (or until the AirPods reconnect), so
dictation keeps working over the hands-free profile instead of failing every
take. Turning the lab off closes every socket and background worker immediately.

## Shortcuts

Enbate7 gets its shortcuts one of three ways, and all of them drive the same
dictation rules:

- **X11:** Enbate7 grabs the shortcuts Settings records.
- **Wayland with the GlobalShortcuts portal** (for example niri with
  `xdg-desktop-portal-gnome`, GNOME, or KDE): Enbate7 asks the desktop for the
  shortcuts Settings records. The desktop decides: it may grant them, assign
  another key, or refuse one that it or another binding already uses. Settings
  lists what the desktop granted under **Desktop shortcuts**, with an error for
  any it refused. A desktop may keep an older binding when you record a new
  shortcut (KDE does); where its portal supports it, **Desktop shortcuts >
  Open** shows the desktop's own dialog for Enbate7's shortcuts, and Settings
  follows what you choose there. KDE asks once in a "Global Shortcuts
  Requested" dialog; Enbate7 waits for your answer, and if you cancel it KDE asks
  again the next time Enbate7 binds. `xdg-desktop-portal-gnome` 48.0 (Debian 13)
  reports a granted bind as failed (response code 2) while still listing the
  shortcuts; Enbate7 keeps any shortcuts such a reply lists (#4675). Enbate7's shortcuts are listed under **Enbate7** in
  System Settings › Keyboard › Shortcuts. The portal identifies Enbate7 by its app id
  `io.github.iknevo.oolha`, its installed `io.github.iknevo.oolha.desktop` entry, and by inspecting
  the Enbate7 process. A downloaded executable has no entry, so Enbate7 writes a minimal
  `~/.local/share/applications/io.github.iknevo.oolha.desktop` that runs it (a managed
  install replaces it); if the portal still can't find it, restart the portal with
  `systemctl --user restart xdg-desktop-portal`. Run `hex service` directly:
  a setgid wrapper such as `newgrp`, once used to grant input-device access,
  makes the portal refuse Enbate7. The desktop delivers the shortcut's key to Enbate7,
  not to the focused application, but the modifiers you hold with it (Ctrl,
  Alt, Shift, Super) still reach that application. On GNOME and KDE Plasma, new setups dictate with Ctrl+Alt+Space,
  because GNOME keeps Alt+Space for the window menu and Plasma for KRunner; Settings warns when a shortcut uses a key GNOME
  keeps for itself. Apps with a menu bar that Alt opens (Electron apps such as
  VS Code or OpenCode desktop) see Alt pressed and released alone, move focus
  to their menu, and the paste lands there instead of the text field, while
  Enbate7 still logs it as pasted (#3686, the same leak as Hyprland's below). If
  that happens, record a dictation shortcut without Alt, such as
  Ctrl+Shift+Space, and likewise for Paste last dictation (Ctrl+Alt+V by
  default). Keys you change in GNOME Settings › Keyboard work at once,
  and Enbate7's Settings and `enbate7 status --json` show them. Annotate's shortcut (F9
  by default) sits under the dictation shortcut in General. **Disable** (General or the tray) keeps Enbate7 disabled
  across restarts until you enable it again. On GNOME, Disable also removes
  Enbate7's entries from Settings › Keyboard › Global Shortcuts; Enable then asks
  you to approve them again. Enbate7 also removes the duplicate list that versions
  before `io.github.iknevo.oolha` left under the id `hex`.
- **Hyprland 0.57 and newer:** Enbate7 asks Hyprland for exactly the shortcuts
  Settings records, and a change applies at once, with no config edit. Settings
  says so when Hyprland refuses a key because another bind holds it. Omarchy's
  own dictation holds Alt+Space and Right Alt while one is chosen in Setup ›
  Defaults › Dictation, and starts that app, not Enbate7. Binds to
  `io.github.iknevo.oolha:…` names (below) are not used on these versions.
- **Hyprland before 0.57** has the portal but takes every shortcut without a key, so
  nothing happens until you bind one in your config, and the key Settings
  records is not used. Enbate7 can't tell whether your config binds it. Prefer
  keys without modifiers, because Hyprland adds every modifier you still hold
  to Enbate7's paste (see [Native Wayland Requirements](#native-wayland-requirements)).
  Avoid Alt in the bind too: Hyprland takes the key (Space) but lets Alt
  through to the focused window, so Electron apps with a hidden menu bar
  (Slack, Discord, VS Code) see Alt pressed and released alone, move focus to
  their menu, and the paste lands there instead of the message box
  (#1023). Enbate7 still logs the
  paste as sent. Ctrl+Space or a key without modifiers works.
  Hyprland names each shortcut `io.github.iknevo.oolha:<shortcut>`: `io.github.iknevo.oolha:dictation`,
  `io.github.iknevo.oolha:paste-last`, `io.github.iknevo.oolha:capture` (Annotate),
  `io.github.iknevo.oolha:raw-dictation` (Dictate without processing), and
  `io.github.iknevo.oolha:terminal-paste` (Labs › Terminal paste shortcut, while on).
  The names stay the
  same when you record another key in Settings (#1376), so a bind keeps
  working; `hyprctl globalshortcuts` lists them while Enbate7 runs. For example:

```lua
hl.bind("End", hl.dsp.global("io.github.iknevo.oolha:dictation"))
hl.bind("F10", hl.dsp.global("io.github.iknevo.oolha:paste-last"))
```

  Traditional Hyprland configs write
  `bind = , End, global, io.github.iknevo.oolha:dictation`. Earlier versions put the
  recorded key in the name (`io.github.iknevo.oolha:dictation-ALT-space`); Enbate7 still
  answers those names, but only for the key recorded in Settings when the
  bind was written, so switch them to the bare names before you record
  another key. Binds to `hex:dictation` or `hex:paste-last` (names from
  before Enbate7's app id was `io.github.iknevo.oolha`) do nothing now, so replace them. Remove any `cancel-dictation`
  bind: Enbate7 no longer has it. Hyprland 0.56's Lua binds send no release when the modifier comes
  up before the key (Alt before Z); 0.57 fixes this. On 0.56, Toggle is
  unaffected: the next press still finishes. In Hold, recording continues
  until the next press and release, so lift the key first or use Toggle.
  For hold-to-talk that doesn't depend on the portal's release, bind Enbate7's
  own commands instead (below), for example
  `bind = , End, exec, enbate7 dictation start` with
  `bindr = , End, exec, enbate7 dictation stop`, or one
  `bind = , End, exec, enbate7 dictation toggle`. Pasting into a terminal needs
  **Terminal paste** (Ctrl+Shift+V) unless the terminal accepts
  Ctrl+V.
- **Wayland without the portal** (for example Sway): nothing registers global
  shortcuts. Settings lists these commands; bind them in your desktop's own
  keyboard configuration. They reach only the listener `enbate7 start` or
  `hex service` runs; a foreground `hex dictate` can't receive them. Output ›
  Without processing shows its own command (`toggle --raw`) in place of its
  switch, whose keys would do nothing here:

```sh
enbate7 dictation start     # bind to a key's press: start recording
enbate7 dictation stop      # bind to the same key's release: stop and transcribe
enbate7 dictation toggle    # one key: start, then stop and transcribe
enbate7 paste-last          # paste the last dictation again
enbate7 typed-text          # Labs › Transform typed text: replace the focused field's text
enbate7 dictation toggle --raw  # dictate without processing: paste the words as heard
enbate7 model switch        # Labs › Model switch shortcut: swap to the other model, and back
```

With Labs › Model switch shortcut on, General still shows **Other model**, the
model and language `enbate7 model switch` swaps to; only its key is bound in the
desktop.

For example, hold-to-dictate on F9 in Sway, and a toggle in any desktop that
runs commands on key presses only:

```sh
bindsym F9 exec enbate7 dictation start
bindsym --release F9 exec enbate7 dictation stop
bindsym Ctrl+Alt+d exec enbate7 dictation toggle
```

GNOME 46 and older (Ubuntu 24.04) have no shortcuts portal. There, Settings ›
Desktop shortcuts › **Add GNOME keyboard shortcuts** writes Enbate7's own entries
into GNOME Settings › Keyboard › Custom Shortcuts with your shortcuts:
`enbate7 dictation toggle` (GNOME runs custom shortcuts on the key press only, so
dictation toggles), `enbate7 paste-last`, `enbate7 dictation toggle --raw` while
Output › **Dictate without processing** is on, `enbate7 typed-text` while
Transform typed text is on and its shortcut is bound, and
`enbate7 annotate toggle` while Annotate is on. With these entries on, Output
shows Dictate without processing as a switch, with the keys Enbate7 gave GNOME;
without them it shows the command and points here. Enbate7 removes them while
it's disabled and puts them back when you enable it; **Remove** takes them out
for good.
Quitting, restarting, or updating Enbate7 leaves them in place (they do nothing
while Enbate7 isn't running), and Enbate7 writes only entries that changed.
Before uninstalling Enbate7, choose **Remove** so its entries don't stay behind.
Keys you change in GNOME Settings stay. Enbate7 never touches your other custom
shortcuts.

If GNOME custom shortcuts stop firing while their commands still work from a
terminal, and `journalctl --user` shows `gsd-media-keys` logging `Could not
find accelerator for accel id`, GNOME's shortcut daemon is holding a stale
key. Restart it with `pkill gsd-media-keys; systemctl --user start
org.gnome.SettingsDaemon.MediaKeys.target`.

`enbate7 dictation stop --print` stops the same way, then waits for the
transcript and writes it to stdout instead of pasting it, after the same
processing a paste gets. Enbate7 sets no fixed deadline for that wait, so a
remote request may take as long as the provider needs. Only that command
waits; the listener stops recording at once, so a following `start` isn't
blocked. No speech exits 4 and prints nothing; a failure or cancel prints
nothing, exits 1, and never pastes. History keeps the text as Printed, and
Paste Last skips it. See `docs/cli.md`.

The commands are safe to bind anywhere, including X11 beside the grabs. They
talk to the running Enbate7 and never start it: without one, or while Enbate7 is
not listening, they print a one-line error and exit non-zero. Starting while recording,
and stopping while idle do nothing, so key repeat is
harmless. Start and stop bypass Hold, Toggle, and double-tap: start records,
stop finishes. A shortcut press also finishes a recording a command started.

In **Tap** mode, a **Cancel** shortcut (Escape by default) throws away the
recording: nothing is pasted or saved, and dictations already transcribing
still finish. On X11, Enbate7 grabs that key only while a recording runs, so it
works normally everywhere else; a modified Escape such as Ctrl+Escape grabs
only that chord, so plain Escape still reaches the focused app. On Wayland a desktop shortcut would hold the
key all the time, so Enbate7 binds nothing; bind `enbate7 dictation cancel` to a key in
your desktop's keyboard shortcuts instead. `enbate7 dictation cancel` works in any
mode. In the Hold modes there is no cancel: every dictation finishes and pastes.
On KDE, Enbate7 removes the Cancel dictation shortcut older builds asked for,
so its key returns to your applications.

Shortcuts need a non-modifier key. Modifier-only shortcuts, such as Super
alone, are not supported on Linux.

On X11, Enbate7 grabs Escape only while Annotate draws, where it stops drawing. If
another application holds it, drawing goes on and Enbate7 logs it once.

Recording sounds are enabled at 50% volume by default, including when upgrading
older settings. A start sound is queued immediately when the shortcut is pressed, even while a
microphone that was turned off is still opening,
a stop sound marks the end of a retained recording (not completed transcription
or paste), and a cancel sound acknowledges cancellation of an active capture.
Brief taps still play the start sound, but recordings shorter than 300 ms remain
discarded and do not play the stop sound. **Sound volume** in Settings
is a slider from Off to 100%; releasing it saves without restarting the
listener and previews the start sound unless it is at Off. `hex dictate` uses
the same saved volume. Playback uses the default audio output through a bounded
background worker; unavailable audio output does not prevent dictation.

Closing the window leaves Enbate7 running on both X11 and Wayland. The
recording/processing pill never takes focus or intercepts clicks, with or
without the window open: a Rune overlay that is a layer-shell surface on
Wayland and an override-redirect window on X11. On a Wayland compositor without
layer-shell (GNOME), only the pill opens on XWayland, as that X11 window with an
empty input shape on the primary monitor; the rest of Enbate7, including the window
and portal shortcuts, stays on Wayland. With layer-shell the compositor places
the pill on the focused monitor at each recording's start; on X11 it opens on
the monitor under the pointer and follows it. It needs the window's event
loop, so it is unavailable when the window cannot start (no display or GPU)
and in `hex dictate`. **Recording indicator** places it at the top or bottom of the
screen, or turns it off.

Insertion uses the clipboard and **Ctrl-V** for new installations. Enable
**Terminal paste** in Settings for targets that require **Ctrl-Shift-V**.
Labs › Terminal paste shortcut (`enbate7 labs on terminal-paste-shortcut`, off by
default) adds a second dictation shortcut whose paste is always Ctrl-Shift-V,
while the main shortcut keeps this setting. On X11 Enbate7 grabs it like the other
dictation shortcuts; on Wayland it needs the desktop's shortcuts portal (Enbate7
asks for `io.github.iknevo.oolha:terminal-paste`). There is no `hex` command for it, so
without X11 grabs or the portal the shortcut cannot be registered.
Existing X11 settings retain their previous Ctrl-Shift-V behavior until changed.
The target application must accept the selected binding.

After a paste, Enbate7 puts the previous clipboard back, as on macOS. Before writing the
transcript it reads every format the clipboard offers (text, rich text, images),
up to 32 MiB within one second, and 500 ms after the paste shortcut serves them
again from Enbate7 until something else copies. It restores only if nothing newer
replaced the transcript in the meantime: a later dictation, a copy, or another
application. An empty clipboard stays empty. A larger or unreadable clipboard
is left holding the transcript, and Enbate7's log says why. When automatic paste
fails after `wl-copy` has taken the transcript, it stays on the clipboard for
Ctrl+V. Nothing confirms the target read the paste, so a target stalled past
the delay can paste the restored clipboard instead (see
an earlier change).

Labs › Keep dictation on clipboard (`enbate7 labs on keep-on-clipboard`, off by
default) leaves each ordinary dictation on the clipboard instead: the paste
snapshots nothing and schedules no restore, and a restore an earlier paste was
still waiting to make is dropped, so a later paste with the lab off cannot
bring an older clipboard back. A typed-text replacement, which saved the
clipboard before it copied the selection, and a capture's PNG still restore,
and while the lab is off nothing changes.

On Wayland, restoring needs the compositor's `ext-data-control` protocol
(KDE Plasma 6, recent wlroots compositors) or `wlr-data-control` (wlroots
compositors, niri, Hyprland); without either the transcript stays, and
Settings › Output says so.

GNOME offers neither. There you can opt in to Labs › Restore clipboard on
GNOME (`enbate7 labs on gnome-clipboard-restore`, off by default): Enbate7 then reads
and restores the clipboard through XWayland, which GNOME keeps in sync with
Wayland apps both ways. It works only while XWayland is already running (an X11
app is open and `DISPLAY` is set); Enbate7 never starts XWayland, and otherwise the
transcript stays and the log says why. The same rules apply: nothing newer is
ever overwritten.

On GNOME, Enbate7 pastes through the RemoteDesktop portal, and GNOME shows its
remote-control indicator while that session is open. Enbate7 closes it 15 seconds
after the last paste and reopens it at the next one with the grant you
approved, so you're asked only once. On KDE Plasma, Enbate7 keeps the session open
for as long as it runs: Plasma posts a "Remote Control Started" notification
whenever a session starts, so reopening it per paste would pop up constantly.

## Native Wayland Requirements

- Export the compositor's nonempty `WAYLAND_DISPLAY` in the launch environment.
  Enbate7 and its window (winit) select the same native backend even when XWayland's
  `DISPLAY` is also present. `XDG_SESSION_TYPE` alone does not select Wayland.
- Install `wl-clipboard`. Every Wayland copy and paste runs `wl-copy`; without
  it, Settings and `enbate7 status` warn while the listener runs, and a dictation
  fails naming the package to install. Enbate7 copies each transcript, then sends
  Ctrl+V (or Ctrl+Shift+V with terminal paste) through one of two general
  paths, chosen at the first paste:
  - `wtype`, when the compositor offers the virtual keyboard protocol
    (`zwp_virtual_keyboard_manager_v1`; wlroots compositors and niri) and
    `wtype` is installed.
  - Otherwise the desktop's RemoteDesktop portal
    (`org.freedesktop.portal.RemoteDesktop`; KDE, GNOME). The first paste asks
    you to allow Enbate7 to control the keyboard; Enbate7 keeps the portal's restore
    token (`remote-desktop-token` in Enbate7's data folder), so it asks once. Revoke
    it in the desktop's settings.
  - With neither, the dictation fails with "Copied to the clipboard; press
    Ctrl+V to paste" and, with `wl-copy` installed, the transcript stays on the
    clipboard. Where the compositor offers the virtual keyboard protocol but
    the desktop has no RemoteDesktop portal, Settings and `enbate7 status` warn
    that `wtype` is missing instead of offering the portal's Allow.

  There is no silent XWayland, direct-typing, uinput, or privileged
  input-injection fallback; the only XWayland uses besides the HUD are the
  opt-in clipboard restore above, the opt-in call recording controls
  below, and the opt-in Annotate overlays below. Transcript text travels on stdin, not command-line
  arguments.
- Labs › Read text from screen (`enbate7 labs on local-ocr`, off by default) is
  an opt-in exception: it captures only the focused window in memory as a
  bounded JPEG (long edge 1280, no upscale, no temporary file or clipboard)
  and runs local PP-OCRv6 OCR on this device without a picker, portal, or
  full-screen fallback. X11 uses `_NET_ACTIVE_WINDOW` and `XGetImage`; Sway
  1.12+ and compatible wlroots desktops (river, wayfire, labwc) use
  foreign-toplevel and image-copy protocols; KDE uses KWin's
  `org.kde.KWin.ScreenShot2` active-window method, declared in Enbate7's desktop
  entry and preserved by launcher repair. GNOME on Wayland, Hyprland, niri,
  older Sway, and unknown desktops return Unsupported. When the selected local
  model reads prompts, the OCR text joins the 500-character prompt budget with
  saved Vocabulary terms; it is recorded as `ocr_prompt` on the History entry
  and never logged. OCR is strictly local-only: its text is never attached to
  remote dictation requests, which carry only canonical hotwords and optional
  Screenshot context. OCR failures fail open without blocking dictation. The
  pinned OCR weights download on first use.
- The Remote dictation dialog (from General's Remote dictation row) has a separate, default-off **Screenshot**
  opt-in for one dictation, applied only when the selected remote model accepts
  images (otherwise the request is audio-only). It captures only the focused window into
  memory as a JPEG of at most 2 MiB, with a 1280-pixel long edge and the
  attachment's two-second finish cap; no temporary file or clipboard entry
  is produced, and no output/full-screen frame is captured. The user-approved
  backend matrix is deliberately narrower than "Wayland": X11 uses
  `_NET_ACTIVE_WINDOW` plus `XGetImage`; Sway 1.12+, river, wayfire, and labwc
  use only their foreign-toplevel and image-copy protocols; KDE uses KWin's
  `org.kde.KWin.ScreenShot2` active-window method.
  Sway versions before 1.12 and compositors without those protocols return
  Unsupported. GNOME on Wayland, Hyprland, niri, and unknown Wayland
  desktops return Unsupported; GNOME's private Shell method is restricted to
  trusted core components and can write a file or the clipboard, while the
  generic portal has no non-interactive active-window target. None of these
  paths opens a picker or falls back to a portal or a whole display. Any Empty,
  Unsupported, PermissionDenied, TimedOut, or Failed result stops the remote
  request instead of sending audio without the requested image. X11's and
  Sway's backend budgets are 1.2 seconds and KDE's is 1.5 seconds, each below
  the shared cap. Full Annotate captures use the remote backend only when
  `remote_transcription.use_for.annotate` is on (and `DisableAnnotate` is
  not set); when the selected model does not accept images they send
  audio-only to the remote model, with no error and no silent local fallback.
- Hotkey Remote Dictation always includes canonical Vocabulary terms pinned
  at capture start from the active mode and shared Vocabulary; there is no
  **Hotwords** switch. Linux has no Words on screen reader, so no screen terms
  join. Local speech and Remote Dictation coexist: the language row and local
  Speech model stay visible, and choosing a local model does not turn
  `remote_transcription.use_for.dictation` off. Remote dictation skips Silero
  VAD (keeping the pure-math LevelGate) and CleanupTagger; switching dictation
  to remote parks the local engine to free VRAM and cancels in-flight local
  preparation, while Meetings and `/streams` lazily reload it. Turning Labs ›
  Remote dictation off returns all routing to local while preserving saved
  remote settings. It does not change programmatic `/dictations` audio-only
  hotwords.
- KDE Plasma 6.7 authorizes that KWin method only for desktop entries that
  declare `X-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2`.
  Packaged launchers and the direct installer's
  `~/.local/share/applications/io.github.iknevo.oolha.desktop` carry that declaration;
  Enbate7's launcher repair preserves it too. Plasma 6.8 no longer requires the
  declaration but remains compatible with it. The autostart entry does not
  need it.

  Automated coverage uses synthetic frames, pure dispatch/error-mapping tests,
  and headless UI scenes. In one physical Sway live session, Remote Dictation
  Screenshot captured an XWayland window's BGR888 shm frame and reached OpenCode
  Console with HTTP 200, covering the packed 24-bit BGR888 decode path. The X11,
  Sway, and KWin capture backends themselves predate Remote Dictation (from local
  OCR); signed-in Remote Screenshot has not been re-verified end-to-end on KWin or
  X11 on this branch, and macOS and Windows Remote Screenshot remain live-unverified
  on this branch (see [windows.md](windows.md) for the earlier WGC-only Windows
  frame check and its limits). Limits: KWin 6.8, other wlroots compositors,
  HiDPI and multi-output, and GNOME on Wayland (Unsupported). Two windows with
  the same `(app_id, title)` still fail closed without a request; GNOME Wayland
  returns Unsupported without a request or portal prompt.
- The overlay uses layer-shell. Without it (GNOME), only the HUD opens on
  XWayland as an override-redirect, click-through window that never takes
  focus. The meeting capsules take clicks, so there a call offer opens the
  Meetings pane instead, unless you opt in to Labs › Call recording controls
  on GNOME (`enbate7 labs on gnome-meeting-capsules`, off by default): the offer
  and recording capsule then float over the call on XWayland, taking clicks
  on their buttons but never keyboard focus. It works only while XWayland is
  already running; Enbate7 never starts it. Annotate's capsule and ink take
  clicks too, so a capture records with no capsule unless you opt in to Labs ›
  Annotate on GNOME (`enbate7 labs on gnome-annotate`, off by default): the
  capsule and ink then float on XWayland the same way. Esc can't stop drawing
  there, so use the capsule's pen button or let go of a held Annotate key (a
  tap of it stops the recording). With neither, Settings reports that the HUD
  is unavailable rather than presenting a normal focus-taking window as an
  overlay.
- With layer-shell, Annotate's capsule takes the keyboard only while its
  Send to search is open, so typing filters the sessions there. It gives the
  keyboard back once the search closes (Esc, or a click outside the capsule,
  which that click only closes), a session is sent, the desktop moves the
  keyboard elsewhere, or the capsule hides. The capsule's other states, and
  the capsule on X11 or XWayland, never take the keyboard.
- Shortcuts come from the GlobalShortcuts portal or from your own keybindings
  for the `hex` commands ([Shortcuts](#shortcuts)). Enbate7 reads no input devices
  and needs no `input` group membership or other device permission. If the
  desktop closes the portal session, the listener stops with an error and an
  active recording is cancelled; enable it again from Settings or `enbate7 start`.
- Enbate7 can't see which keys are down on Wayland, and some compositors merge
  held physical modifiers into its paste: on Hyprland, Alt still held from
  Alt+Z turns `wtype`'s Ctrl+V into Ctrl+Alt+V, and a paste-last bound to
  Ctrl+Alt+V is matched by Hyprland again and never reaches the app. The
  RemoteDesktop portal shares the desktop's keyboard the same way. So when a
  shortcut with modifiers asks for a paste, Enbate7 waits for its release (the
  portal's Deactivated) plus 250 ms, at most 2 s after a press whose release
  never comes. After a `hex` command, whose keybinding Enbate7 can't see, it waits
  250 ms. A modifier still held past that changes the paste, so bind keys
  without modifiers (End, F-keys) or let go of the modifiers before the
  transcript arrives. Enbate7 logs a dictation as pasted once it sent the paste
  shortcut; it can't confirm the application accepted it. A compositor that
  passes a shortcut's Alt through to the app (Hyprland) can also open an
  Electron app's menu when Alt comes up, which takes the paste (see
  [Shortcuts](#shortcuts)).

## Updates And Validation

A copy `site/install.sh` put in `~/.local/opt/enbate7` checks for updates 10
seconds after Enbate7 starts and once a day. Enbate7 downloads a new version, checks
that its own release key signed it (`src/updater/signature.rs`), and unpacks it
in `~/.local/opt/.Oolha-update-<version>`. **Restart to update** swaps the program
in and opens it once the old one has quit; if it fails to start, the old one is
put back (`src/updater/install.rs`). An update nobody restarted into is swapped
in the same way the next time Enbate7 is opened as the app, once it has been
checked again, and a version that failed to start is not tried twice
(`src/updater/waiting.rs`); a copy that systemd runs as someone's own service
waits for **Restart to update**. Any other copy links to the site instead.
Under **Restart to update** the window shows the first changes in the release's
description on GitHub, the lines that start with `- `, and a link to its page.
**Check the installers**, given a run made with `update_test`, tries all of this
(`tests/update`).

The native Wayland implementation builds on the feature
proposed in an earlier change, with separate
input-state, lifecycle, and paste regression coverage. Physical device,
compositor, and target-application smoke tests remain necessary before a release.
`scripts/test-wayland-paste.sh /path/to/compiled-test-executable /path/to/hex` runs the real
paste helpers against a GTK target under an isolated headless Sway compositor.
Its first paste runs while another virtual keyboard holds Ctrl and Alt.
It then checks that every format of the previous clipboard comes back after the
paste, and that an empty clipboard stays empty.
It also starts an isolated Enbate7, opens its window through a second `enbate7 app`
(the window must belong to the same process), repeats paste while the window is
open, closes the window, checks that the same process still answers, opens the
window again (`HEX_WAYLAND_REOPEN=0` skips that), and quits. It requires the GTK development
libraries, Sway, `wl-clipboard`, `wtype`, `dbus-run-session`, and a Vulkan driver
(Mesa's software driver is sufficient), and must run as a non-root user. It uses
isolated app data and no microphone; CI runs it with the display-free suite and
Xvfb hotkey tests.

`scripts/test-linux-dictation.sh /path/to/hex /path/to/parakeet-unified-en-0.6b-Q8_0.gguf /path/to/jfk.wav`
checks the complete X11 app dictation path with a private PulseAudio virtual
microphone and Xvfb display. It opens the window in the running Enbate7 through a
second `enbate7 app`, replays the public JFK sample from whisper.cpp, holds and releases the real
shortcut, verifies the transcribed words in a GTK editor, and checks orderly
application shutdown and microphone release. It needs PulseAudio, its ALSA
plugin, `xdotool`, Xvfb, the GTK development libraries, and a Vulkan driver for
the window (Mesa's software driver is sufficient). It runs as a normal user with
temporary settings; it does not use physical audio devices or personal recordings.
CI downloads and verifies the pinned model and sample for this check.

`python3 scripts/test-linux-service.py /path/to/hex` is a display-free,
device-free single-instance check: commands fail fast without Enbate7, `enbate7 start`
becomes Enbate7, second launches (`start`, `app --hidden`, `service`, `app`) forward
and exit 0, a window request without a display fails only the window,
same-user socket permissions, version-1 clients get an error, invalid,
oversized, and stalled frames, crash/stale-socket recovery, two racing launches
yield one Enbate7, `enbate7 quit` drains and removes the socket, and a custom data
directory never runs `systemctl`.
