#!/bin/bash
# Checks site/install.sh with small stand-ins for the app: the finished app, the
# Nix flake, going from one to the other, and removing both, with and without the
# person's data.
#
# On Linux with Nix it uses that Nix. Anywhere else, such as on a Mac, it
# pretends to be Linux and to have Nix. Only a Mac also checks removing the Mac
# app, and one with Apple silicon installing it, in folders of the test's own.
#
#   installer.sh [another install.sh to check]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
installer=$(realpath "${1:-$here/../../site/install.sh}")
work=$(mktemp -d)
work=$(realpath "$work")
sleeper=
locked=
disk=
clean() {
  [ -z "$sleeper" ] || kill "$sleeper" 2>/dev/null || true
  [ -z "$locked" ] || rm -rf "$locked"
  [ -z "$disk" ] || { umount "$work/disk"; hdiutil detach -quiet "$disk"; } || true
  chmod -R u+w "$work"
  rm -rf "$work"
}
trap clean EXIT
own_path=$PATH
mkdir "$work/tools" "$work/downloads" "$work/flake"

fail() {
  echo "FAILED: $*"
  cat "$work/output" || true
  ls -laR "$HOME/.local" || true
  exit 1
}
tool() { cat > "$work/tools/$1"; chmod +x "$work/tools/$1"; }

echo "== the Mac app has to be signed as an update does"
signed=$(sed -n "s/^requirement='\(.*\)'\$/\1/p" "$installer")
if [ "$signed" != "$(cat "$here/../../app/enbate7-update-requirement.txt")" ]; then
  echo "FAILED: install.sh asks for another signature than app/enbate7-update-requirement.txt: $signed"
  exit 1
fi

computer="$(uname -s) $(uname -m)"
if [ "$(uname -s)" != Linux ]; then
  tool uname <<< $'#!/bin/sh\nif [ "$1" = -m ]; then echo x86_64; else echo Linux; fi'
  tool getconf <<< $'#!/bin/sh\necho glibc 2.39'
fi
if ! command -v nix >/dev/null; then
  echo "Nix is not installed: using a stand-in"
  # Only what install.sh asks of it. Each version is one folder in the store.
  tool nix <<'NIX'
#!/bin/bash
set -eu
[ "$1 $3" = "--extra-experimental-features build" ] || { echo "unexpected: nix $*" >&2; exit 1; }
shift 3
print= profile=
while [ $# -gt 1 ]; do
  case "$1" in
    --refresh|--no-link) ;;
    --print-out-paths) print=1 ;;
    --profile) profile=$2; shift ;;
    *) echo "unexpected: $1" >&2; exit 1 ;;
  esac
  shift
done
case "$1" in
  path:*)
    flake=${1#path:}
    [ -e "$flake/flake.nix" ] || { echo "error: no flake" >&2; exit 1; }
    built="$STORE/$(cat "$flake/version")-enbate7"
    mkdir -p "$built"
    sh "$flake/build.sh" "$built" "$(cat "$flake/version")" ;;
  *) built=$1 ;;
esac
if [ -n "$profile" ]; then
  number=$(($(find "$(dirname "$profile")" -name 'profile-*-link' | wc -l) + 1))
  ln -s "$built" "$profile-$number-link"
  ln -sfn "profile-$number-link" "$profile"
fi
[ -z "$print" ] || echo "$built"
NIX
  export STORE="$work/store"
fi
export PATH="$work/tools:$own_path"

# The flake, laid out as flake.nix does.
cat > "$work/flake/build.sh" <<'BUILD'
mkdir -p "$1/bin" "$1/libexec/enbate7"
printf '#!/bin/sh\necho "enbate7 %s"\n' "$2" > "$1/libexec/enbate7/enbate7"
printf '#!/bin/sh\nexec "%s/libexec/enbate7/enbate7" "$@"\n' "$1" > "$1/bin/enbate7"
chmod +x "$1/bin/enbate7" "$1/libexec/enbate7/enbate7"
BUILD
cat > "$work/flake/flake.nix" <<'FLAKE'
{
  outputs = { self }: {
    packages = builtins.listToAttrs (map (system: {
      name = system;
      value.default = derivation {
        name = "enbate7";
        inherit system;
        builder = "/bin/sh";
        PATH = "/usr/bin:/bin";
        args = [ "-c" ''exec /bin/sh ${./build.sh} "$out" "$version"'' ];
        version = builtins.replaceStrings [ "\n" ] [ "" ] (builtins.readFile ./version);
      };
    }) [ "x86_64-linux" "aarch64-linux" ]);
  };
}
FLAKE
# The builder above uses the computer's own mkdir and chmod.
export NIX_CONFIG="sandbox = false"
cp -R "$work/flake" "$work/fork"
echo 1.0 > "$work/flake/version"
echo 7.0 > "$work/fork/version"
flake="path:$work/flake"

# The finished app.
mkdir -p "$work/app/enbate7"
printf '#!/bin/sh\necho "enbate7 download"\n' > "$work/app/enbate7/enbate7"
chmod +x "$work/app/enbate7/enbate7"
tar -czf "$work/downloads/enbate7-linux-x64.tar.gz" -C "$work/app" enbate7
# Writes the checksums of the files in the folder $1, as a release has them.
sums() {
  (cd "$1" && if command -v sha256sum >/dev/null; then sha256sum ./*.*; else shasum -a 256 ./*.*; fi |
    sed 's|\./||' > "$work/sums" && mv "$work/sums" SHA256SUMS)
}
sums "$work/downloads"

export ENBATE7_DOWNLOADS="file://$work/downloads"
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_STATE_HOME ENBATE7_INSTALL ENBATE7_FLAKE
# Not NixOS, whatever this computer is, until a test says so.
export ENBATE7_NIXOS_FILE="$work/NIXOS"
# Starts over as a person with nothing installed.
person() {
  echo "== $1"
  export HOME="$work/person-$((count += 1))"
  bin="$HOME/.local/bin" opt="$HOME/.local/opt" profile="$HOME/.local/state/enbate7/profile"
  entry="$HOME/.local/share/applications/io.github.iknevo.oolha.desktop"
  mkdir -p "$bin" "$HOME/.local/share/oolha"
  echo mine > "$HOME/.local/share/oolha/history"
}
count=0
install() { env "$@" sh "$installer" >"$work/output" 2>&1; }
remove() { sh "$installer" --uninstall >"$work/output" 2>&1; }
runs() { [ "$("$bin/enbate7")" = "enbate7 $1" ] || fail "the command is not $1"; }
gone() {
  for path in "$bin/enbate7" "$bin/oolha" "$opt/enbate7" "$opt/oolha" "$profile" "$entry"; do
    if [ -e "$path" ] || [ -L "$path" ]; then fail "$path was left behind"; fi
  done
  [ "$(cat "$HOME/.local/share/oolha/history")" = mine ] || fail "the history is gone"
}

erase() { sh "$installer" --uninstall --delete-data >"$work/output" 2>&1; }
# Writes each file, with the folders it needs.
write() { for path in "$@"; do mkdir -p "$(dirname "$path")"; echo mine > "$path"; done; }
stays() { for path in "$@"; do [ "$(cat "$path")" = mine ] || fail "$path was changed"; done; }
deleted() {
  for path in "$@"; do
    if [ -e "$path" ] || [ -L "$path" ]; then fail "$path was left behind"; fi
  done
}
# The data a person on Linux has, and what beside it isn't Enbate7's.
linux_data() {
  share="$HOME/.local/share" icons="$HOME/.local/share/icons/hicolor" id=io.github.iknevo.oolha
  data=("$share/oolha" "$share/enbate7" "$HOME/.config/oolha")
  write "$share/oolha/models/model" "$share/enbate7/annotations/one" "$HOME/.config/oolha/config"
  for icon in "$here"/../../packaging/linux/icons/hicolor/*/apps/$id.png; do
    size=$(basename "$(dirname "$(dirname "$icon")")")
    mkdir -p "$icons/$size/apps"
    cp "$icon" "$icons/$size/apps"
    data+=("$icons/$size/apps/$id.png")
  done
  mkdir -p "$icons/scalable/apps"
  cp "$here/../../resources/linux/tray-symbolic.svg" "$icons/scalable/apps/$id-symbolic.svg"
  data+=("$icons/scalable/apps/$id-symbolic.svg")
  [ "${#data[@]}" = 12 ] || fail "the app has other icons than install.sh removes"
  others=("$share/oolha-signing/key" "$share/hex/history" "$share/scrawl/one" "$HOME/.config/hex/config"
    "$HOME/.config/oolha-signing/key" "$HOME/.cache/huggingface/model" "$HOME/.claude/settings"
    "$HOME/Pictures/Enbate7/one" "$icons/48x48/apps/other.png")
  write "${others[@]}"
}

person "having Nix is not a reason to use it"
install ENBATE7_FLAKE="path:$work/missing" || fail "it did not install"
runs download
[ ! -L "$profile" ] || fail "it used Nix"
remove || fail "it was not removed"
gone

person "Nix, from a copy called Oolha"
mkdir -p "$opt/oolha"
cp "$work/app/enbate7/enbate7" "$opt/oolha/oolha"
ln -s "$opt/oolha/oolha" "$bin/oolha"
install ENBATE7_INSTALL=nix ENBATE7_FLAKE="$flake" || fail "it did not install"
runs 1.0
[ "$("$bin/oolha")" = "enbate7 1.0" ] || fail "the oolha command is another version"
[ ! -e "$opt/oolha" ] || fail "the old copy is still there"
grep -qF "Exec=\"$bin/enbate7\"" "$entry" || fail "the menu entry starts something else"

echo "== a plain run updates it with Nix"
echo 2.0 > "$work/flake/version"
install ENBATE7_FLAKE="$flake" || fail "it did not update"
runs 2.0

echo "== another flake is used for an update too"
install ENBATE7_FLAKE="path:$work/fork" || fail "it did not update"
runs 7.0

echo "== a failed build changes nothing"
if install ENBATE7_FLAKE="path:$work/missing"; then fail "it did not notice"; fi
runs 7.0

echo "== back to the finished app, which stays"
install ENBATE7_INSTALL=download || fail "it did not install"
runs download
[ "$("$bin/oolha")" = "enbate7 download" ] || fail "the oolha command is another version"
[ ! -L "$profile" ] || fail "the Nix profile is still there"
install || fail "it did not update"
runs download
remove || fail "it was not removed"
gone

person "removing what Nix installed"
install ENBATE7_INSTALL=nix ENBATE7_FLAKE="$flake" || fail "it did not install"
remove || fail "it was not removed"
gone
if remove; then fail "it removed nothing, and did not say so"; fi

for way in download nix; do
  person "removing it with its data: $way"
  linux_data
  install ENBATE7_INSTALL=$way ENBATE7_FLAKE="$flake" || fail "it did not install"
  erase || fail "it was not removed"
  deleted "$bin/enbate7" "$opt/enbate7" "$profile" "$entry" "${data[@]}"
  stays "${others[@]}"
  grep -qxF "Deleted $share/oolha" "$work/output" || fail "it did not say what it deleted"
  if erase; then fail "it deleted nothing, and did not say so"; fi
  grep -q "no data to delete" "$work/output" || fail "it stopped for another reason"
done

person "its data, after the app was removed"
linux_data
# Icons of the person's own, by the app's name.
echo mine > "$icons/16x16/apps/$id.png"
mv "$icons/24x24/apps/$id.png" "$HOME/icon.png"
ln -s "$HOME/icon.png" "$icons/24x24/apps/$id.png"
install || fail "it did not install"
remove || fail "it was not removed"
gone
stays "$share/oolha/models/model" "$share/enbate7/annotations/one" "$HOME/.config/oolha/config"
erase || fail "its data was not deleted"
deleted "$share/oolha" "$share/enbate7" "$HOME/.config/oolha" "$icons/32x32/apps/$id.png"
stays "$icons/16x16/apps/$id.png" "${others[@]}"
[ -L "$icons/24x24/apps/$id.png" ] && [ -s "$HOME/icon.png" ] || fail "a link of the person's own is gone"

person "its data, in another data folder"
write "$HOME/data/oolha/history" "$HOME/data/enbate7/annotations/one" "$HOME/data/oolha-signing/key"
XDG_DATA_HOME="$HOME/data" erase || fail "its data was not deleted"
deleted "$HOME/data/oolha" "$HOME/data/enbate7"
stays "$HOME/data/oolha-signing/key" "$HOME/.local/share/oolha/history"

person "data behind a link"
write "$HOME/disk/history"
rm -r "$HOME/.local/share/oolha"
ln -s "$HOME/disk" "$HOME/.local/share/oolha"
erase || fail "its data was not deleted"
deleted "$HOME/.local/share/oolha"
stays "$HOME/disk/history"
grep -qF "is still there: $HOME/disk" "$work/output" || fail "it did not say what stays"

if [ "$(id -u)" != 0 ]; then
  person "data that can't be deleted"
  write "$HOME/.local/share/oolha/locked/one" "$HOME/.local/share/enbate7/annotations/one"
  chmod a-w "$HOME/.local/share/oolha/locked"
  if erase; then fail "it did not notice"; fi
  grep -qxF "  $HOME/.local/share/oolha" "$work/output" || fail "it did not name what is left"
  deleted "$HOME/.local/share/enbate7"
fi

person "options that don't go together"
install || fail "it did not install"
for options in --delete-data "--uninstall --delete" "--uninstall --delete-data more"; do
  # shellcheck disable=SC2086
  if sh "$installer" $options >"$work/output" 2>&1; then fail "it took $options"; fi
  runs download
done
if HOME='' erase; then fail "it went on without a home folder"; fi
runs download
stays "$HOME/.local/share/oolha/history"

person "NixOS uses Nix without being asked, over a finished app that can't start"
install || fail "it did not install"
runs download
touch "$ENBATE7_NIXOS_FILE"
install ENBATE7_FLAKE="$flake" || fail "it did not install"
[ -L "$profile" ] || fail "it did not use Nix"
[ ! -e "$opt/enbate7" ] || fail "the finished app is still there"
runs 2.0
if install ENBATE7_FLAKE="path:$work/missing"; then fail "it did not notice"; fi
if grep -q "ENBATE7_INSTALL=download" "$work/output"; then fail "it suggests an app that can't start"; fi
install ENBATE7_INSTALL=download || fail "it did not install"
runs download
remove || fail "it was not removed"
gone
rm "$ENBATE7_NIXOS_FILE"

for way in download nix; do
  person "commands of the person's own stay: $way"
  echo mine > "$bin/enbate7"
  echo mine > "$bin/oolha"
  install ENBATE7_INSTALL=$way ENBATE7_FLAKE="$flake" || fail "it did not install"
  remove || fail "it was not removed"
  if [ "$(cat "$bin/enbate7" "$bin/oolha")" != $'mine\nmine' ]; then fail "they were changed"; fi
done

person "Nix builds the latest release, and nothing when there is none to find"
mkdir "$work/latest"
# Answers with the page in $PAGE, or fails as curl does when there is none.
printf '#!/bin/sh\n[ -n "$PAGE" ] || exit 22\nprintf %%s "$PAGE"\n' > "$work/latest/curl"
printf '#!/bin/sh\necho "nix $*" >&2\nexit 1\n' > "$work/latest/nix"
chmod +x "$work/latest/curl" "$work/latest/nix"
releases=https://github.com/iknevo/enbate7/releases
asked() { install PATH="$work/latest:$PATH" ENBATE7_INSTALL=nix "$@"; }
if asked PAGE="$releases/tag/v9.8.7"; then fail "it did not notice"; fi
grep -q "^nix .* github:iknevo/enbate7/v9\.8\.7$" "$work/output" || fail "it did not build the latest release"
for page in "" "$releases" "$releases/tag/v9.8.7?other"; do
  if asked PAGE="$page"; then fail "it did not notice"; fi
  grep -q "latest version could not be found" "$work/output" || fail "it did not say why"
  if grep -q "^nix " "$work/output"; then fail "it built something else"; fi
done
if asked PAGE="" ENBATE7_FLAKE=github:someone/else; then fail "it did not notice"; fi
grep -q "^nix .* github:someone/else$" "$work/output" || fail "it did not build the flake it was given"

# Puts a folder where nothing can run (noexec) in $locked: one Linux has, or on a
# Mac a disk of its own.
find_locked() {
  if [ "${computer% *}" = Darwin ]; then
    mkdir "$work/disk"
    hdiutil create -quiet -size 20m -fs HFS+ -volname enbate7-test "$work/disk.dmg"
    disk=$(hdiutil attach -nomount "$work/disk.dmg" 2>/dev/null | awk '/HFS/ { print $1 }')
    mount -t hfs -o noexec,nobrowse "$disk" "$work/disk"
  fi
  for place in "$work/disk" /run/lock /dev/shm; do
    locked=$(mktemp -d "$place/enbate7-test.XXXXXX" 2>/dev/null) || continue
    cp "$work/app/enbate7/enbate7" "$locked/program"
    if [ ! -x "$locked/program" ] && ! "$locked/program" 2>/dev/null; then return; fi
    rm -rf "$locked"
  done
  locked=
}
find_locked
if [ -n "$locked" ]; then
  person "a temporary folder that programs can't run from"
  install TMPDIR="$locked" || fail "it did not install"
  runs download
  # The same program, packed without being one.
  mkdir "$work/broken"
  cp -R "$work/app/enbate7" "$work/broken"
  chmod -x "$work/broken/enbate7/enbate7"
  tar -czf "$work/broken/enbate7-linux-x64.tar.gz" -C "$work/broken" enbate7
  sums "$work/broken"
  if install TMPDIR="$locked" ENBATE7_DOWNLOADS="file://$work/broken"; then fail "it did not notice"; fi
  grep -q "not what was expected" "$work/output" || fail "it stopped for another reason"
  runs download

  person "a home that programs can't run from"
  mkdir -p "$locked/home/.local/opt/enbate7"
  echo old > "$locked/home/.local/opt/enbate7/enbate7"
  if install HOME="$locked/home"; then fail "it did not notice"; fi
  grep -q "doesn't let programs run" "$work/output" || fail "it did not say why"
  [ "$(cat "$locked/home/.local/opt/enbate7/enbate7")" = old ] || fail "the old copy is gone"
  [ ! -e "$locked/home/.local/opt/enbate7.new" ] || fail "the new copy was left behind"
elif [ -n "${CI:-}" ]; then
  fail "no folder here stops programs from running, so that was not checked"
else
  echo "Not checked: a folder that programs can't run from, as there is none here"
fi

if [ "$computer" = "Darwin arm64" ]; then
  # A small app with Enbate7's identifier, signed by nobody: what anyone can make.
  forged="$work/mac/Enbate7.app/Contents"
  mkdir -p "$forged/MacOS" "$work/mac-downloads"
  cp /usr/bin/true "$forged/MacOS/enbate7"
  plutil -create xml1 "$forged/Info.plist"
  plutil -insert CFBundleIdentifier -string io.github.iknevo.oolha "$forged/Info.plist"
  plutil -insert CFBundleExecutable -string enbate7 "$forged/Info.plist"
  codesign --force --sign - "$work/mac/Enbate7.app" 2>/dev/null
  codesign --verify --deep --strict "$work/mac/Enbate7.app" || fail "the stand-in is not a whole app"
  ditto -c -k --keepParent "$work/mac/Enbate7.app" "$work/mac-downloads/Enbate7-macos-arm64.zip"
  sums "$work/mac-downloads"
  install_mac() {
    env PATH="$own_path" ENBATE7_DOWNLOADS="file://$work/mac-downloads" ENBATE7_NO_OPEN=1 \
      ENBATE7_FOLDER="$HOME/Applications" sh "$1" >"$work/output" 2>&1
  }

  person "a Mac app that someone else signed"
  mkdir -p "$HOME/Applications/Enbate7.app"
  echo old > "$HOME/Applications/Enbate7.app/old"
  if install_mac "$installer"; then fail "it did not notice"; fi
  grep -q "isn't the one Enbate7's maker signed" "$work/output" || fail "it stopped for another reason"
  [ -e "$HOME/Applications/Enbate7.app/old" ] || fail "the old app is gone"

  # Only Enbate7's certificate makes an app that install.sh takes, so this asks a
  # copy of it for the identifier alone. install.sh itself has no way to ask less.
  echo "== a Mac app with the signature it asks for"
  sed "/^requirement=/s/ and certificate leaf = .*/'/" "$installer" > "$work/any-signer.sh"
  install_mac "$work/any-signer.sh" || fail "it did not install"
  [ ! -e "$HOME/Applications/Enbate7.app/old" ] || fail "the old app is still there"
  cmp "$forged/MacOS/enbate7" "$HOME/Applications/Enbate7.app/Contents/MacOS/enbate7" || fail "it installed another app"
else
  echo "Not checked: installing the Mac app, which needs a Mac with Apple silicon"
fi

if [ "${computer% *}" = Darwin ]; then
  # Stand-ins, as the real ones see and change this Mac's own Enbate7: tccutil
  # takes no notice of HOME. What is "running" is listed in $RUNNING.
  mkdir "$work/mac-tools"
  printf '#!/bin/sh\necho "$*" >> "$ASKED"\nexit 1\n' > "$work/mac-tools/tccutil"
  printf '#!/bin/sh\ncat "$RUNNING"\n' > "$work/mac-tools/ps"
  chmod +x "$work/mac-tools/tccutil" "$work/mac-tools/ps"
  export ASKED="$work/asked" RUNNING="$work/running"
  # Never without the stand-ins, a home and a folder of the test's own.
  on_mac() {
    case "$HOME" in "$work"/*) ;; *) fail "this is a real home folder" ;; esac
    [ "$(PATH="$work/mac-tools:$own_path" command -v tccutil ps)" = "$work/mac-tools/tccutil
$work/mac-tools/ps" ] || fail "the stand-ins are not used"
    env PATH="$work/mac-tools:$own_path" ENBATE7_FOLDER="$HOME/Applications" \
      sh "$installer" "$@" >"$work/output" 2>&1
  }
  # A person with Enbate7 open, which quits when asked unless it is $1.
  mac_person() {
    person "$1"
    app="$HOME/Applications/Enbate7.app" program="$HOME/Applications/Enbate7.app/Contents/MacOS/enbate7"
    library="$HOME/Library" id=io.github.iknevo.oolha
    mkdir -p "$(dirname "$program")"
    printf '#!/bin/sh\n[ "$1" = quit ] && [ ! -e "$HOME/busy" ] && : > "$RUNNING"\n' > "$program"
    chmod +x "$program"
    printf '%s\n' /sbin/launchd "$program" > "$RUNNING"
    : > "$ASKED"
    data=("$library/Application Support/oolha" "$library/Application Support/Enbate7" "$HOME/.config/oolha"
      "$library/Caches/$id" "$library/HTTPStorages/$id" "$library/WebKit/$id"
      "$library/Saved Application State/$id.savedState")
    write "${data[@]/%//one}" "$library/Preferences/$id.plist"
    others=("$library/Application Support/oolha-signing/key" "$library/Application Support/hex/history"
      "$library/Application Support/Scrawl/one" "$library/Caches/$id.docktest/one"
      "$library/Preferences/$id.docktest.plist" "$HOME/.config/hex/config" "$HOME/Applications/Other.app/one"
      "$HOME/.cache/huggingface/model" "$HOME/.claude/settings" "$HOME/Pictures/Enbate7/one"
      "$HOME/Applications/.Other-update-1.0.0/one" "$HOME/Applications/.Oolha-update-file" "$HOME/elsewhere/one")
    write "${others[@]}"
    # What updates left beside the app, and a link with such a name.
    leftovers=("$HOME/Applications/.Oolha-update-1.0.0" "$HOME/Applications/.Oolha-update-1.0.1")
    write "${leftovers[@]/%//Enbate7.app/one}"
    ln -s "$HOME/elsewhere" "$HOME/Applications/.Oolha-update-link"
    others+=("$HOME/Applications/.Oolha-update-link/one")
  }

  mac_person "removing the Mac app alone"
  on_mac --uninstall || fail "it was not removed"
  deleted "$app" "${leftovers[@]}"
  stays "${data[@]/%//one}" "$library/Preferences/$id.plist" "${others[@]}"
  [ ! -s "$ASKED" ] || fail "its permissions were reset"

  echo "== its data, after the app was removed"
  write "${leftovers[@]/%//Enbate7.app/one}"
  on_mac --uninstall --delete-data || fail "its data was not deleted"
  deleted "${data[@]}" "$library/Preferences/$id.plist" "${leftovers[@]}"
  stays "${others[@]}"
  echo "== only what an update left"
  write "${leftovers[@]/%//Enbate7.app/one}"
  on_mac --uninstall --delete-data || fail "it was not removed"
  deleted "${leftovers[@]}"
  stays "${others[@]}"
  if on_mac --uninstall --delete-data; then fail "it deleted nothing, and did not say so"; fi
  grep -q "no data to delete" "$work/output" || fail "it stopped for another reason"

  mac_person "removing the Mac app with its data"
  on_mac --uninstall --delete-data || fail "it was not removed"
  deleted "$app" "${data[@]}" "$library/Preferences/$id.plist" "${leftovers[@]}"
  stays "${others[@]}"
  [ "$(cat "$ASKED")" = "reset All $id" ] || fail "it reset other permissions: $(cat "$ASKED")"

  if [ "$(id -u)" != 0 ]; then
    mac_person "what an update left can't be removed"
    chmod a-w "${leftovers[0]}/Enbate7.app"
    if on_mac --uninstall --delete-data; then fail "it did not notice"; fi
    grep -qxF "  ${leftovers[0]}" "$work/output" || fail "it did not name what is left"
    deleted "$app" "${leftovers[1]}" "${data[@]}"
  fi

  mac_person "a Mac app that doesn't quit keeps its data"
  touch "$HOME/busy"
  if on_mac --uninstall --delete-data; then fail "it did not notice"; fi
  grep -q "it is busy" "$work/output" || fail "it stopped for another reason"
  [ -x "$program" ] || fail "the app is gone"
  stays "${data[@]/%//one}" "$library/Preferences/$id.plist" "${others[@]}" "${leftovers[@]/%//Enbate7.app/one}"
  [ ! -s "$ASKED" ] || fail "its permissions were reset"

  mac_person "another open copy keeps its data"
  rm -r "$app"
  echo "$HOME/Downloads/Enbate7.app/Contents/MacOS/enbate7" > "$RUNNING"
  if on_mac --uninstall --delete-data; then fail "it did not notice"; fi
  grep -q "another copy is still open" "$work/output" || fail "it stopped for another reason"
  stays "${data[@]/%//one}" "$library/Preferences/$id.plist" "${others[@]}"
else
  echo "Not checked: removing the Mac app, which needs a Mac"
fi

if [ -d /proc/self ]; then
  person "a failed build leaves the open app open"
  mkdir -p "$opt/enbate7"
  cp "$(command -v sleep)" "$opt/enbate7/enbate7"
  "$opt/enbate7/enbate7" 300 &
  sleeper=$!
  if install ENBATE7_INSTALL=nix ENBATE7_FLAKE="path:$work/missing"; then fail "it did not notice"; fi
  kill -0 "$sleeper" || fail "it was closed"
  grep -q "could not build" "$work/output" || fail "it stopped for another reason"

  echo "== an app that doesn't quit keeps its data"
  if erase; then fail "it did not notice"; fi
  grep -q "it is busy" "$work/output" || fail "it stopped for another reason"
  [ -e "$opt/enbate7/enbate7" ] || fail "the app is gone"
  stays "$HOME/.local/share/oolha/history"

  person "another open copy keeps its data"
  if erase; then fail "it did not notice"; fi
  grep -q "another copy is still open" "$work/output" || fail "it stopped for another reason"
  stays "$HOME/.local/share/oolha/history"
fi
echo "All good"
