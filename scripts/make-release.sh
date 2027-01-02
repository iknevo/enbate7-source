#!/bin/sh
# Puts the files a release needs in dist/release: the Mac app built and signed
# on this Mac, the Windows and Linux apps from two "Build Enbate7" runs and their
# signatures by Enbate7's release key (scripts/release-key.sh), which an installed
# Enbate7 checks, and SHA256SUMS, which the installers check. The commit they
# were built from goes in dist/release-commit, for scripts/publish-release.sh to
# tag. Publishes nothing.
#
# Start both runs with "release" checked: they use no shared cache, which could
# hold something other than this commit's code. Any other run is refused, and so
# is a version that RELEASE_NOTES.md says nothing about.
#
#   scripts/make-release.sh <windows run id> <linux run id>
#
# The Mac app has to come from the Mac that holds the signing certificate: an
# installed Enbate7 refuses an update signed with another one, and macOS would
# ask everyone for the microphone and Accessibility again. Keep a backup of it
# off this Mac (scripts/signing-key.sh), as of the release key.
set -eu

[ "$#" = 2 ] || { sed -n '2,18p' "$0" >&2; exit 1; }
root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
cd "$root"
[ -z "$(git status --porcelain)" ] || { echo "Commit your changes first." >&2; exit 1; }
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
scripts/release-notes.sh "$version" > /dev/null
commit=$(git rev-parse HEAD)
for run in "$1" "$2"; do
  built=$(gh run view "$run" -R iknevo/enbate7 --json headSha,conclusion -q '.conclusion + " " + .headSha')
  [ "$built" = "success $commit" ] || { echo "Run $run is \"$built\", not a success of $commit." >&2; exit 1; }
  # The name .github/workflows/build.yml gives a run started with "release".
  title=$(gh run view "$run" -R iknevo/enbate7 --json workflowName,displayTitle -q '.workflowName + ": " + .displayTitle')
  [ "$title" = "Build Enbate7: Build Enbate7 for a release" ] || {
    echo "Run $run (\"$title\") was not built for a release. Run Build Enbate7 again with \"release\" checked." >&2
    exit 1
  }
done

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
out="$root/dist/release"
mkdir -p "$out"
rm -f "$out/Enbate7-macos-arm64.zip" "$out/Enbate7-windows-x64.zip" "$out/enbate7-linux-x64.tar.gz" "$out/SHA256SUMS" "$out"/*.sig "$root/dist/release-commit"

app=$(ENBATE7_LOCAL_SIGNING=1 scripts/build-app.sh)
if grep -raqF "$HOME" "$app"; then
  echo "The Mac app contains this Mac's home folder path." >&2
  exit 1
fi
# An installed Enbate7 only updates to an app that meets this.
codesign --verify --deep --strict "-R=$(cat app/enbate7-update-requirement.txt)" "$app"
scripts/smoke-macos-app.sh "$app" >&2
ditto -c -k --keepParent "$app" "$out/Enbate7-macos-arm64.zip"

gh run download "$1" -R iknevo/enbate7 -n Enbate7-windows-x64 -D "$work/windows"
(cd "$work/windows" && zip -qr "$out/Enbate7-windows-x64.zip" .)
gh run download "$2" -R iknevo/enbate7 -n Enbate7-linux-x64 -D "$work/linux"
cp "$work/linux/enbate7-linux-x64.tar.gz" "$out/"
for file in Enbate7-windows-x64.zip enbate7-linux-x64.tar.gz; do
  scripts/release-key.sh sign "$version" "$out/$file"
  scripts/release-key.sh check "$version" "$out/$file"
done
(cd "$out" && shasum -a 256 Enbate7-macos-arm64.zip Enbate7-windows-x64.zip enbate7-linux-x64.tar.gz > SHA256SUMS && cat SHA256SUMS)
# Last, so it is only there beside a whole release.
echo "$commit" > "$root/dist/release-commit"
