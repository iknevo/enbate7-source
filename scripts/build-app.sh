#!/bin/bash
# Builds target/app/Enbate7.app and prints its path.
# ENBATE7_LOCAL_SIGNING=1 signs it with this Mac's own certificate
# (scripts/enbate7-signing.sh), so macOS keeps its permissions across rebuilds;
# otherwise it is ad-hoc signed.
# HEX_NO_APPLE_INTELLIGENCE=1 builds without Xcode.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
bundle_id=io.github.iknevo.oolha
identity=-
if [ "${ENBATE7_LOCAL_SIGNING:-}" = 1 ]; then
  . "$root/scripts/enbate7-signing.sh"
  enbate7_signing_setup
  identity=$(enbate7_signing_identity)
  [ -n "$identity" ] || { echo "The local signing certificate is unavailable." >&2; exit 1; }
fi

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
build_number=$(printf '%s\n' "${version%%-*}" | awk -F. '{ print ($1 * 10000) + ($2 * 100) + $3 }')
bundle="$root/target/app/Enbate7.app"

sign() {
  if [ "$identity" = - ]; then
    codesign --force --sign - "$@"
  else
    codesign --force --sign "$identity" --keychain "$enbate7_keychain" "$@"
  fi
}

export MACOSX_DEPLOYMENT_TARGET=15.0
# Compilers write source paths into the program, which would put this Mac's user
# name in every copy.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
export CXXFLAGS="${CXXFLAGS:-} -ffile-prefix-map=$HOME=/build"
# scrawl-helper, which Annotate decodes movies with, goes beside the app's own
# executable. crates/capture/build.rs compiles it into target/release.
SCRAWL_HELPER_PLIST="$root/packaging/macos/scrawl-helper-Info.plist" \
  cargo build --locked --release --manifest-path "$root/Cargo.toml" >&2
rm -rf "$bundle"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$root/target/release/enbate7" "$bundle/Contents/MacOS/enbate7"
cp "$root/target/release/scrawl-helper" "$bundle/Contents/MacOS/scrawl-helper"
cp "$root/app/Info.plist" "$bundle/Contents/Info.plist"
cp "$root/LICENSE" "$root/THIRD_PARTY_NOTICES.md" "$root/app/enbate7/AppIcon.icns" "$bundle/Contents/Resources/"
plutil -replace CFBundleShortVersionString -string "$version" "$bundle/Contents/Info.plist"
plutil -replace CFBundleVersion -string "$build_number" "$bundle/Contents/Info.plist"

# The camera entitlement belongs to Enbate7 as the helper's responsible process.
sign --identifier "$bundle_id.scrawl-helper" "$bundle/Contents/MacOS/scrawl-helper"
sign --entitlements "$root/app/Enbate7.entitlements" "$bundle"
codesign --verify --deep --strict --verbose=2 "$bundle"
echo "$bundle"
