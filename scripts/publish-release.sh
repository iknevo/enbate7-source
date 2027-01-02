#!/bin/sh
# Publishes dist/release (scripts/make-release.sh) as a release of
# iknevo/enbate7, tagged at the commit it was built from, and then site/ on its
# gh-pages branch, which GitHub Pages serves. The site comes second, so its
# install commands never get ahead of the release they download. A published
# version is never replaced: raise the version in Cargo.toml for a new one.
#
# The release says what RELEASE_NOTES.md lists for its version, which the app
# shows too. A version without notes is refused before anything is public.
#
#   scripts/publish-release.sh          the apps and the site
#   scripts/publish-release.sh --site   only the site, scripts and texts
set -eu

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
repo=iknevo/enbate7
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)
files="$root/dist/release"

case "${1:-}" in
  '')
    message="Enbate7 $version"
    notes=$("$root/scripts/release-notes.sh" "$version")
    (cd "$files" && shasum -a 256 -c SHA256SUMS)
    [ "$(wc -l < "$files/SHA256SUMS")" -eq 3 ] || { echo "SHA256SUMS should list three files." >&2; exit 1; }
    # An installed Enbate7 refuses an update without these.
    for file in Enbate7-windows-x64.zip enbate7-linux-x64.tar.gz; do
      "$root/scripts/release-key.sh" check "$version" "$files/$file"
    done
    commit=$(cat "$root/dist/release-commit" 2>/dev/null) || commit=
    [ -n "$commit" ] || { echo "dist/release-commit is missing: run scripts/make-release.sh again." >&2; exit 1; }
    git -C "$root" fetch --quiet origin
    if [ -z "$(git -C "$root" branch --remotes --contains "$commit" --list 'origin/*' 2>/dev/null)" ]; then
      echo "$commit, which this release was built from, is not on GitHub. Push it first." >&2
      exit 1
    fi
    if gh release view "v$version" -R "$repo" >/dev/null 2>&1; then
      echo "Version $version is already published." >&2
      exit 1
    fi
    ;;
  --site) message="Update the site" ;;
  *) sed -n '2,12p' "$0" >&2; exit 1 ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT HUP INT TERM
gh repo clone "$repo" "$work/public" -- --quiet --branch gh-pages --single-branch
cp "$root/site/index.html" "$root/site/icon.svg" "$root"/site/*.png \
  "$root"/site/*.webp "$root"/site/*.woff2 "$root"/site/*-license.txt \
  "$root/site/install.sh" "$root/site/install.ps1" "$root/site/uninstall.ps1" \
  "$root/LICENSE" "$root/THIRD_PARTY_NOTICES.md" "$work/public/"
# GitHub Pages serves the files as they are.
: > "$work/public/.nojekyll"
echo "Written by scripts/publish-release.sh from site/ on main. Don't edit it here." > "$work/public/README.md"
cd "$work/public"
git add -A
if ! git diff --cached --quiet; then
  # The account's private GitHub address, so no email becomes public.
  git -c user.name=iknevo -c "user.email=$(gh api user -q '"\(.id)+\(.login)@users.noreply.github.com"')" \
    commit --quiet --no-verify -m "$message"
fi
if [ "${1:-}" != --site ]; then
  printf '%s\n\n%s\n' "$notes" \
    "Install or update with the command on [Enbate7's site](https://iknevo.github.io/enbate7/). Windows and Linux are early." \
    > "$work/notes.md"
  gh release create "v$version" -R "$repo" --target "$commit" --title "Enbate7 $version" --latest \
    --notes-file "$work/notes.md" \
    "$files/Enbate7-macos-arm64.zip" "$files/Enbate7-windows-x64.zip" \
    "$files/enbate7-linux-x64.tar.gz" "$files/SHA256SUMS" \
    "$files/Enbate7-windows-x64.zip.sig" "$files/enbate7-linux-x64.tar.gz.sig"
fi
git push --quiet origin HEAD:gh-pages || {
  echo "The site was not published. Try again with scripts/publish-release.sh --site" >&2
  exit 1
}
