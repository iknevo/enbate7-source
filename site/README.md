# Enbate7's site

One page with no build step: open `index.html` in a browser. `output.png` is the
top of `docs/images/output.png`, for link previews and browsers without WebP;
after changing it, make `output.webp` again with
`cwebp -lossless -z 9 output.png -o output.webp`. The
pixel art is `room.png`, `street.png`, `letter.png` and `sleeper.png`, to edit in
any pixel editor. `sleeper.png` holds nine pictures of him, 64 by 34 pixels
each: down, his leg back, up and out; across, asleep, talking and open-mouthed.
`app/enbate7/draw.swift` writes `icon.svg`.

The typefaces hold only the characters the page uses, so new text may need them
cut again with `pyftsubset` from the full ones at
[Google Fonts](https://github.com/google/fonts): `ruqaa.woff2` is Aref Ruqaa
Bold, for titles, the name and the end; `spoken.woff2` is IBM Plex Sans Arabic
Bold, for the Arabic he says, and holds no English letters; and
`subtitles-500.woff2` and `subtitles-700.woff2` are Encode Sans Semi Condensed
Medium and Bold. All but Aref Ruqaa are renamed inside, as their licences ask.
Each has its licence beside it.

`install.sh` (macOS and Linux) and `install.ps1` (Windows) are the install
commands the page shows. They download the latest release, check it against its
`SHA256SUMS`, and install it for one person. The Mac app must also carry
Enbate7's own signature: `install.sh` holds a copy of
`app/enbate7-update-requirement.txt`, and `tests/update/installer.sh` fails when
the two differ. `ENBATE7_DOWNLOADS` points them at
another folder or address for a test.

`install.sh --uninstall` removes the app, and with `--delete-data` its data too.
On Windows `uninstall.ps1` does both, as a script run with `iex` takes no
options. Both delete data by exact name: a new place where the app keeps
something has to be added to them.

On NixOS, `install.sh` builds the latest release's tag with Nix instead, never
`main`; `ENBATE7_FLAKE` is another flake to build.

GitHub Pages serves the `gh-pages` branch at https://iknevo.github.io/enbate7/.
`scripts/publish-release.sh` copies this folder there, so a change here is public
only once that runs: never edit the branch by hand. The latest release holds
`Enbate7-macos-arm64.zip`, `Enbate7-windows-x64.zip`, `enbate7-linux-x64.tar.gz` and
`SHA256SUMS`. To publish a new version:

1. Raise `version` in `Cargo.toml`, rename `## Next` in `RELEASE_NOTES.md` to that
   version, or add its heading and what changed, then commit and push.
2. Run the **Build Enbate7** action for Windows and for Linux, both with
   `release` checked, then **Check the installers** with those two runs. They take
   about an hour, as they use no shared cache: what it holds would be signed too.
   The next step refuses any other run.
3. `scripts/make-release.sh <windows run> <linux run>` on the Mac that holds the
   signing certificate. That Mac needs only the Command Line Tools, not Xcode.
4. `scripts/publish-release.sh`, which tags the commit those files were built
   from, whatever was pushed since, and publishes the site after the release.

`scripts/publish-release.sh --site` publishes a change to the site alone.

An installed Enbate7 only takes updates signed with a key that Mac holds: the
signing certificate for the Mac app, and the release key for Windows and Linux.
Neither can be made again, so keep a backup of both off it:
`scripts/signing-key.sh backup <new file>` and
`scripts/release-key.sh backup <new file>`. `restore <file>` puts one on a new Mac.
