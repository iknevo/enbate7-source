#!/bin/sh
# Installs Enbate7 on macOS or Linux, for this person only and without sudo:
#
#   curl -fsSL https://iknevo.github.io/enbate7/install.sh | sh
#
# Running it again updates Enbate7, and it replaces a copy from when Enbate7 was
# called Oolha. To remove it, add "-s -- --uninstall" after "sh". Settings,
# history, annotations and models stay, unless you add "--delete-data" after that
# too: then they are deleted for good.
#
# On Linux, ENBATE7_INSTALL=nix builds the latest release with Nix instead of
# downloading the finished app, and running this again then updates that. NixOS
# does this without being asked, as the finished app can't start there.
# ENBATE7_INSTALL=download gets the finished app anywhere, and ENBATE7_FLAKE
# builds another flake, such as github:iknevo/enbate7 for the newest changes.
set -eu

downloads=${ENBATE7_DOWNLOADS:-https://github.com/iknevo/enbate7/releases/latest/download}
flake=${ENBATE7_FLAKE:-}
id=io.github.iknevo.oolha
# What the Mac app has to be signed with, which an installed Enbate7 asks of its
# updates too. The same as app/enbate7-update-requirement.txt, which
# tests/update/installer.sh checks, as this script is served on its own.
requirement='identifier "io.github.iknevo.oolha" and certificate leaf = H"920c7d0c1d42f6b7c92cea66048bcd3ffedee202"'
# Only NixOS has this file. The tests point it elsewhere.
nixos=${ENBATE7_NIXOS_FILE:-/etc/NIXOS}

say() { printf '%s\n' "$*"; }
fail() {
  printf 'Enbate7: %s\n' "$*" >&2
  exit 1
}

# Downloads $1 into $work and checks it against the published SHA-256.
fetch() {
  say "Downloading Enbate7…"
  curl -fL --retry 3 --progress-bar -o "$work/$1" "$downloads/$1" ||
    fail "the download failed. Check your connection and try again."
  curl -fsSL --retry 3 -o "$work/SHA256SUMS" "$downloads/SHA256SUMS" ||
    fail "the list of checksums could not be downloaded."
  expected=$(awk -v name="$1" '$2 == name || $2 == "*" name { print $1 }' "$work/SHA256SUMS")
  if command -v sha256sum >/dev/null 2>&1; then
    actual=$(sha256sum "$work/$1" | awk '{ print $1 }')
  else
    actual=$(shasum -a 256 "$work/$1" | awk '{ print $1 }')
  fi
  if [ -z "$expected" ] || [ "$expected" != "$actual" ]; then
    fail "the download is damaged or is not the published file. Try again."
  fi
}

# Whether the program at $1 itself is running; another copy of Enbate7 elsewhere
# doesn't count and is left alone.
running() {
  if [ "$system" = mac ]; then
    ps -axo comm= | grep -Fxq "$1"
    return
  fi
  target=$(readlink -f "$1" 2>/dev/null || printf '%s' "$1")
  # A Nix install's bin/enbate7 is a makeWrapper script; the process it starts
  # is the real program in libexec beside it.
  real=
  case "$target" in
    */bin/enbate7)
      candidate="${target%/bin/enbate7}/libexec/enbate7/enbate7"
      [ ! -e "$candidate" ] || real=$candidate
      ;;
  esac
  for process in /proc/[0-9]*/exe; do
    exe=$(readlink "$process" 2>/dev/null) || continue
    [ "$exe" != "$1" ] || return 0
    [ "$exe" != "$target" ] || return 0
    [ -z "$real" ] || [ "$exe" != "$real" ] || return 0
  done
  return 1
}

# Asks the program at $1 to quit, and waits for it.
quit_running() {
  running "$1" || return 0
  say "Closing the running Enbate7…"
  "$1" quit >/dev/null 2>&1 || fail "it is busy. Finish your dictation or quit it, then try again."
  tries=0
  while running "$1"; do
    tries=$((tries + 1))
    [ "$tries" -lt 40 ] || fail "it is still open. Quit it, then try again."
    sleep 1
  done
}

# Whether the app at $1 is a Mac copy from when Enbate7 was called Oolha.
former_mac() {
  [ "$(plutil -extract CFBundleIdentifier raw "$1/Contents/Info.plist" 2>/dev/null)" = "$id" ]
}

quit_former_mac() {
  quit_running "$1/Contents/MacOS/oolha"
  quit_running "$1/Contents/MacOS/enbate7"
}

# Whether any Enbate7 this person opened is running, wherever it is.
running_anywhere() {
  if [ "$system" = mac ]; then
    ps -xo comm= | grep -Eq '(^|/)(enbate7|oolha)$'
    return
  fi
  for process in /proc/[0-9]*/exe; do
    exe=$(readlink "$process" 2>/dev/null) || continue
    case "${exe% (deleted)}" in
      */enbate7|*/oolha) return 0 ;;
    esac
  done
  return 1
}

# Runs $1 with each place that may hold this person's data, and on a Mac with what
# updates left beside the app. Data goes by exact names only: a folder beside it,
# such as "oolha-signing", is not the app's. Folders other apps use too, and one
# the person chose for annotations, are not here either.
each_data() {
  if [ "$system" = mac ]; then
    each_mac_folder each_leftover_in "$1"
    library="$HOME/Library"
    "$1" "$library/Application Support/oolha"
    "$1" "$library/Application Support/Enbate7"
    "$1" "$HOME/.config/oolha"
    "$1" "$library/Caches/$id"
    "$1" "$library/HTTPStorages/$id"
    "$1" "$library/WebKit/$id"
    "$1" "$library/Saved Application State/$id.savedState"
    "$1" "$library/Preferences/$id.plist"
    return
  fi
  # As the app does, which takes no folder that isn't a whole path.
  case "${XDG_DATA_HOME:-}" in
    /*) share=$XDG_DATA_HOME ;;
    *) share="$HOME/.local/share" ;;
  esac
  "$1" "$share/oolha"
  "$1" "$share/enbate7"
  "$1" "$HOME/.config/oolha"
  for size in 16 24 32 48 64 128 256 512; do
    each_icon "$1" "$share/icons/hicolor/${size}x$size/apps/$id.png"
  done
  each_icon "$1" "$share/icons/hicolor/scalable/apps/$id-symbolic.svg"
}

# Runs $1 with the icon $2, if the app wrote it: one of the person's own stays.
each_icon() {
  if [ -f "$2" ] && [ ! -L "$2" ] && grep -q 'X-Oolha-Managed=true' "$2"; then "$1" "$2"; fi
}

find_data() {
  if [ -e "$1" ] || [ -L "$1" ]; then found=1; fi
}

need_data() {
  found=
  each_data find_data
  [ -n "$found" ] || fail "it is not installed, and there is no data to delete."
}

# Deletes $1, and goes on when it can't: what stays is named at the end.
delete() {
  if [ -L "$1" ]; then
    to=$(readlink "$1")
    if rm -f "$1"; then
      say "Deleted $1, a link. What it leads to is still there: $to"
      return
    fi
  elif [ ! -e "$1" ]; then
    return 0
  elif rm -rf "$1"; then
    say "Deleted $1"
    return
  fi
  left="$left
  $1"
}

# An open copy would write its data again.
need_closed() {
  if running_anywhere; then
    fail "another copy is still open, so your data was not deleted. Quit it, then run this again."
  fi
}

delete_all_data() {
  left=
  each_data delete
  [ -z "$left" ] || fail "these could not be deleted:$left"
  say "Enbate7 is removed and its data is deleted. If you chose another folder for"
  say "your annotations, that one is still there."
}

mac_folder() {
  if [ -n "${ENBATE7_FOLDER:-}" ]; then
    printf '%s' "$ENBATE7_FOLDER"
  elif [ -w /Applications ]; then
    printf /Applications
  else
    printf '%s/Applications' "$HOME"
  fi
}

install_mac() {
  [ "$(uname -m)" = arm64 ] || [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ] ||
    fail "this needs a Mac with Apple silicon (M1 or newer)."
  [ "$(sw_vers -productVersion | cut -d. -f1)" -ge 15 ] || fail "this needs macOS 15 or later."
  folder=$(mac_folder)
  app="$folder/Enbate7.app"
  fetch Enbate7-macos-arm64.zip
  ditto -x -k "$work/Enbate7-macos-arm64.zip" "$work/new"
  # That it is whole, and that it is Enbate7's own: anyone can sign an app.
  codesign --verify --deep --strict "-R=$requirement" "$work/new/Enbate7.app" 2>/dev/null ||
    fail "the downloaded app is damaged or isn't the one Enbate7's maker signed, so it was not installed. Try again, and if this comes back, report it at https://github.com/iknevo/enbate7/issues."
  quit_running "$app/Contents/MacOS/enbate7"
  former="$folder/Oolha.app"
  if former_mac "$former"; then quit_former_mac "$former"; else former=; fi
  mkdir -p "$folder"
  if [ -e "$app" ]; then
    mv "$app" "$work/old.app" || fail "the old version in $folder could not be replaced."
  fi
  if ! ditto "$work/new/Enbate7.app" "$app"; then
    rm -rf "$app"
    [ ! -e "$work/old.app" ] || mv "$work/old.app" "$app"
    fail "it could not be copied to $folder."
  fi
  [ -z "$former" ] || rm -rf "$former"
  say "Enbate7 is installed in $folder."
  [ -n "${ENBATE7_NO_OPEN:-}" ] || open "$app"
  say "Allow the microphone and Accessibility when it asks."
}

uninstall_mac() {
  if [ -n "$delete_data" ]; then
    uninstall_mac_and_data
    return
  fi
  app="$(mac_folder)/Enbate7.app"
  former="$(mac_folder)/Oolha.app"
  if [ ! -e "$app" ] && former_mac "$former"; then app=$former; fi
  [ -e "$app" ] || fail "it is not in $(mac_folder)."
  quit_former_mac "$app"
  rm -rf "$app"
  each_leftover_in remove_leftover "$(mac_folder)"
  say "Enbate7 is removed. Your settings, history and models are still in"
  say "$HOME/Library/Application Support/oolha."
  say "To delete them too, run this again with --uninstall --delete-data."
}

# Runs what it is given with each folder the Mac app may be in.
each_mac_folder() {
  if [ -n "${ENBATE7_FOLDER:-}" ]; then
    "$@" "$ENBATE7_FOLDER"
  else
    "$@" /Applications
    "$@" "$HOME/Applications"
  fi
}

# Runs $1 with each old copy of the app that an update left in the folder $2. The
# same rule as src/updater/staging.rs: only this prefix, and never a link.
each_leftover_in() {
  for leftover in "$2/.Oolha-update-"*; do
    if [ -d "$leftover" ] && [ ! -L "$leftover" ]; then "$1" "$leftover"; fi
  done
}

# When it can't, rm says why, and the app itself is removed all the same.
remove_leftover() { rm -rf "$1" || true; }

# Runs $1 with each Mac app there is to remove in the folder $2.
each_app_in() {
  if [ -e "$2/Enbate7.app" ]; then "$1" "$2/Enbate7.app"; fi
  if former_mac "$2/Oolha.app"; then "$1" "$2/Oolha.app"; fi
}

find_app() { app_found=1; }

remove_mac_app() {
  rm -rf "$1" || fail "$1 could not be removed, so your data was not deleted."
  say "Removed $1"
}

# So that System Settings keeps no entry for the microphone or Accessibility.
forget_permissions() {
  tccutil reset All "$id" >/dev/null 2>&1 || true
}

uninstall_mac_and_data() {
  app_found=
  each_mac_folder each_app_in find_app
  [ -n "$app_found" ] || need_data
  each_mac_folder each_app_in quit_former_mac
  # macOS only knows the app by its identifier while it is there.
  [ -z "$app_found" ] || forget_permissions
  each_mac_folder each_app_in remove_mac_app
  need_closed
  [ -n "$app_found" ] || forget_permissions
  delete_all_data
}

nix_cmd() {
  nix --extra-experimental-features 'nix-command flakes' "$@"
}

# Puts the latest release's tag in $tag, from where its page leads. GitHub's API
# would say it too, but only so many times an hour.
latest_tag() {
  page=$(curl -fsSLI --retry 3 -o /dev/null -w '%{url_effective}' \
    https://github.com/iknevo/enbate7/releases/latest) || return 1
  tag=${page##*/releases/tag/}
  # Without a release, it leads to another page.
  case "$tag" in
    *[!0-9A-Za-z.-]*) return 1 ;;
    v[0-9]*) ;;
    *) return 1 ;;
  esac
}

# A profile of Enbate7's own, so installing and removing it never changes the
# person's normal Nix profile. src/linux/login_item.rs looks for it here too.
nix_paths() {
  profile_dir="${XDG_STATE_HOME:-$HOME/.local/state}/enbate7"
  profile="$profile_dir/profile"
  nix_program="$profile/bin/enbate7"
}

# Whether to install the flake: when asked to, on NixOS, or when that is how the
# Enbate7 already here was installed. Having Nix on another Linux is not enough,
# as the finished app works there and the flake takes long to build.
install_with_nix() {
  case "${ENBATE7_INSTALL:-}" in
    nix) return 0 ;;
    download) return 1 ;;
  esac
  [ -e "$nixos" ] || [ -L "$profile" ]
}

# Removes Enbate7's Nix profile. Nix frees the space when it next collects
# garbage.
remove_nix_profile() {
  rm -f "$profile" "$profile"-[0-9]*-link
  rmdir "$profile_dir" 2>/dev/null || true
}

# Writes the desktop entry that points at the launcher at $1, unless the user
# replaced our entry with one of their own.
write_desktop_entry() {
  entry="$menu/$id.desktop"
  if [ ! -e "$entry" ] || grep -q '^X-Oolha-Managed=true' "$entry"; then
    cat > "$entry" <<ENTRY
[Desktop Entry]
Type=Application
Name=Enbate7
Comment=Speak Egyptian Arabic, type English
Exec="$1"
Icon=$id
Terminal=false
Categories=Utility;Accessibility;
StartupWMClass=$id
X-Oolha-Managed=true
ENTRY
  fi
}

install_linux() {
  [ "$(id -u)" != 0 ] || fail "run this as yourself, not as root."
  case "${ENBATE7_INSTALL:-}" in
    ''|nix|download) ;;
    *) fail "ENBATE7_INSTALL must be nix or download." ;;
  esac
  nix_paths
  if install_with_nix; then
    install_linux_nix
  else
    install_linux_download
  fi
}

install_linux_nix() {
  case "$(uname -m)" in
    x86_64) ;;
    aarch64) ;;
    *) fail "this needs a 64-bit Intel, AMD or ARM computer." ;;
  esac
  if [ "$(uname -m)" = x86_64 ]; then
    [ ! -r /proc/cpuinfo ] || grep -qw avx2 /proc/cpuinfo ||
      fail "this needs a processor with AVX2 (2013 or newer)."
  fi
  command -v nix >/dev/null 2>&1 ||
    fail "Nix is not installed. Install Nix, or run with ENBATE7_INSTALL=download."

  folder="$HOME/.local/opt/enbate7"
  former="$HOME/.local/opt/oolha"
  bin="$HOME/.local/bin"
  menu="${XDG_DATA_HOME:-$HOME/.local/share}/applications"

  # Only what was released: the default branch also holds unfinished changes.
  if [ -z "$flake" ]; then
    latest_tag || fail "the latest version could not be found on GitHub. Check your connection and try again."
    flake="github:iknevo/enbate7/$tag"
  fi

  # Built before anything is closed or replaced: it can take long, and when it
  # fails the Enbate7 already here goes on working.
  say "Building Enbate7 with Nix. The first time can take a while…"
  if ! built=$(nix_cmd build --refresh --no-link --print-out-paths "$flake"); then
    [ ! -e "$nixos" ] || fail "Nix could not build Enbate7 from $flake."
    fail "Nix could not build Enbate7 from $flake. To install the finished app instead, set ENBATE7_INSTALL=download."
  fi
  [ -x "$built/bin/enbate7" ] || fail "Nix finished without building an enbate7 program."

  [ ! -x "$nix_program" ] || quit_running "$nix_program"
  [ ! -x "$folder/enbate7" ] || quit_running "$folder/enbate7"
  [ ! -x "$former/oolha" ] || quit_running "$former/oolha"
  [ ! -x "$former/enbate7" ] || quit_running "$former/enbate7"

  mkdir -p "$profile_dir" "$bin" "$menu"
  nix_cmd build --no-link --profile "$profile" "$built" ||
    fail "Nix could not install Enbate7."
  [ -x "$nix_program" ] || fail "Nix finished without installing an enbate7 program."

  launcher="$bin/enbate7"
  if [ ! -e "$bin/enbate7" ] || [ -L "$bin/enbate7" ]; then
    ln -sfn "$nix_program" "$bin/enbate7"
  else
    launcher=$nix_program
    say "Left $bin/enbate7 alone: it is another program."
  fi
  case "$(readlink "$bin/oolha" 2>/dev/null || true)" in
    "$former/oolha"|"$folder/enbate7"|"$nix_program")
      ln -sfn "$nix_program" "$bin/oolha"
      ;;
  esac

  # From here on the new install is in place and runnable. Drop the copies the
  # old installer made, after updating the launchers so none point at them.
  write_desktop_entry "$launcher"
  if [ -d "$folder" ]; then rm -rf "$folder"; fi
  if [ -d "$former" ]; then rm -rf "$former"; fi
  rm -rf "$HOME/.local/opt/.Oolha-update-"*

  say "Enbate7 is installed. Open it from your apps, or run $launcher"
  say "Updates come from Nix: run this installer again to update."
}

# Names the system libraries the program at $1 can't find, and how to get them.
missing_libraries() {
  missing=$(ldd "$1" 2>/dev/null | awk '/not found/ { print $1 }' | sort -u)
  if ! { ldconfig -p 2>/dev/null || /sbin/ldconfig -p 2>/dev/null; } | grep -q 'libvulkan\.so\.1'; then
    missing="$missing libvulkan.so.1"
  fi
  [ -n "$(printf %s "$missing" | tr -d ' ')" ] || return 0
  say ""
  say "Enbate7 still needs these system libraries:"
  for library in $missing; do say "  $library"; done
  if command -v apt-get >/dev/null 2>&1; then
    say "On Ubuntu or Debian: sudo apt install libasound2t64 libvulkan1 mesa-vulkan-drivers libxkbcommon-x11-0 libopenblas0"
    say "(Debian 12 calls the first one libasound2.)"
  elif command -v dnf >/dev/null 2>&1; then
    say "On Fedora: sudo dnf install alsa-lib vulkan-loader mesa-vulkan-drivers libxkbcommon-x11 openblas"
  elif command -v pacman >/dev/null 2>&1; then
    say "On Arch: sudo pacman -S --needed alsa-lib vulkan-icd-loader libxkbcommon-x11 openblas openssl-3"
  fi
}

install_linux_download() {
  [ "$(uname -m)" = x86_64 ] || fail "this needs a 64-bit Intel or AMD computer (x86_64)."
  [ "$(id -u)" != 0 ] || fail "run this as yourself, not as root."
  [ ! -r /proc/cpuinfo ] || grep -qw avx2 /proc/cpuinfo ||
    fail "this needs a processor with AVX2 (2013 or newer)."
  glibc=$(getconf GNU_LIBC_VERSION 2>/dev/null | awk '{ print $2 }')
  case "$glibc" in
    2.*) [ "${glibc#2.}" -ge 36 ] || fail "this needs a newer Linux, such as Debian 12 or Ubuntu 24.04." ;;
    *) fail "this needs a Linux with glibc, such as Debian, Ubuntu, Fedora or Arch." ;;
  esac
  folder="$HOME/.local/opt/enbate7"
  former="$HOME/.local/opt/oolha"
  bin="$HOME/.local/bin"
  menu="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
  fetch enbate7-linux-x64.tar.gz
  mkdir -p "$work/new"
  tar -xzf "$work/enbate7-linux-x64.tar.gz" -C "$work/new"
  # Asks whether the program was packed as one, not whether it can run here: a
  # careful Linux lets nothing run from its temporary folder (noexec), where
  # "[ -x ]" is false for every file.
  [ -n "$(find "$work/new/enbate7/enbate7" -type f -perm -100 2>/dev/null)" ] ||
    fail "the downloaded file is not what was expected."
  quit_running "$folder/enbate7"
  quit_running "$former/oolha"
  [ ! -x "$nix_program" ] || quit_running "$nix_program"
  mkdir -p "$HOME/.local/opt" "$bin" "$menu"
  # Copied beside the old one first, so a full disk never leaves half a copy.
  rm -rf "$folder.new"
  cp -R "$work/new/enbate7" "$folder.new"
  # This is where it runs from, so here it has to be allowed to.
  if [ ! -x "$folder.new/enbate7" ]; then
    rm -rf "$folder.new"
    fail "this computer doesn't let programs run from $HOME/.local/opt. Allow it there (its disk is probably mounted with noexec), then try again."
  fi
  rm -rf "$folder"
  mv "$folder.new" "$folder"
  # What an update made in the app may have left beside it.
  rm -rf "$HOME/.local/opt/.Oolha-update-"*
  if [ ! -e "$bin/enbate7" ] || [ -L "$bin/enbate7" ]; then
    ln -sfn "$folder/enbate7" "$bin/enbate7"
  else
    say "Left $bin/enbate7 alone: it is another program."
  fi
  # The command people already use goes on working.
  case "$(readlink "$bin/oolha" 2>/dev/null || true)" in
    "$former/oolha"|"$nix_program") ln -sfn "$folder/enbate7" "$bin/oolha" ;;
  esac
  rm -rf "$former"
  write_desktop_entry "$folder/enbate7"
  # It takes the place of a copy installed with Nix.
  if [ -L "$profile" ]; then remove_nix_profile; fi
  say "Enbate7 is installed. Open it from your apps, or run $folder/enbate7"
  missing_libraries "$folder/enbate7"
  if [ -n "${WAYLAND_DISPLAY:-}" ]; then
    for tool in wl-copy:wl-clipboard wtype:wtype; do
      command -v "${tool%%:*}" >/dev/null 2>&1 || say "To paste on Wayland, also install ${tool##*:}."
    done
  fi
}

uninstall_linux() {
  folder="$HOME/.local/opt/enbate7"
  former="$HOME/.local/opt/oolha"
  data="${XDG_DATA_HOME:-$HOME/.local/share}"
  nix_paths

  have_nix=
  if [ -L "$profile" ] || [ -e "$profile" ]; then
    have_nix=1
    quit_running "$nix_program"
  fi
  old_program=
  if [ -d "$folder" ]; then
    old_program="$folder/enbate7"
    quit_running "$old_program"
  fi
  former_program=
  if [ -d "$former" ]; then
    [ ! -e "$former/oolha" ] || { former_program="$former/oolha"; quit_running "$former_program"; }
    [ ! -e "$former/enbate7" ] || { former_program="$former/enbate7"; quit_running "$former_program"; }
  fi
  if [ -z "$have_nix" ] && [ -z "$old_program" ] && [ -z "$former_program" ]; then
    [ -n "$delete_data" ] || fail "it is not installed."
    need_data
  fi

  if [ -n "$have_nix" ]; then remove_nix_profile; fi
  if [ -n "$old_program" ]; then rm -rf "$folder"; fi
  if [ -n "$former_program" ]; then rm -rf "$former"; fi
  if [ -n "$old_program$former_program" ]; then rm -rf "$HOME/.local/opt/.Oolha-update-"*; fi

  for command in enbate7 oolha; do
    link="$HOME/.local/bin/$command"
    # Only a link this installer made: a file here is another program.
    [ -L "$link" ] || continue
    case "$(readlink "$link")" in
      "$nix_program"|"$folder/enbate7"|"$former/oolha"|"$former/enbate7")
        rm -f "$link"
        ;;
    esac
  done
  for entry in "$data/applications/$id.desktop" "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/$id.desktop"; do
    if grep -qs '^X-Oolha-Managed=true' "$entry"; then rm -f "$entry"; fi
  done
  if [ -n "$delete_data" ]; then
    need_closed
    delete_all_data
    return
  fi
  say "Enbate7 is removed. Your settings, history and models are still in"
  say "$data/oolha."
  say "To delete them too, run this again with --uninstall --delete-data."
}

# Everything runs from here, so a script cut off midway does nothing.
main() {
  action=install
  delete_data=
  for option in "$@"; do
    case "$option" in
      --uninstall) action=uninstall ;;
      --delete-data) delete_data=1 ;;
      *) fail "unknown option $option." ;;
    esac
  done
  if [ -n "$delete_data" ]; then
    [ "$action" = uninstall ] || fail "--delete-data only goes with --uninstall."
    case "${HOME:-}" in
      /*) ;;
      *) fail "HOME doesn't say where your home folder is, so nothing was removed." ;;
    esac
  fi
  case "$(uname -s)" in
    Darwin) system=mac ;;
    Linux) system=linux ;;
    *) fail "on Windows, use the PowerShell command from the site." ;;
  esac
  work=$(mktemp -d "${TMPDIR:-/tmp}/enbate7-install.XXXXXX")
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  "${action}_$system"
}

main "$@"
