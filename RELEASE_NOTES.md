# What changed in Enbate7

This file says what is new in each version, for the people who use Enbate7. When
a change is one they would notice, add a line for it under a heading named Next,
above the newest version; a release renames that heading to its version. Each
line starts with a dash and is plain text of at most 120 characters, with the
words that matter first. The app shows only the first three of a version, so the
most important change goes at the top. `scripts/release-notes.sh check` checks
all of this.

## Next

- Dictate without processing is now in Output on every Linux desktop, with the command to bind where it needs one
- GNOME 46 and older: Dictate without processing now works with Enbate7's GNOME keyboard shortcuts
- Remove Enbate7 and everything it saved with one command, under Download on the site

## 1.0.1

- Installing on NixOS works again: the Nix build was missing the Arabic speech library

## 1.0.0

- English from Claude comes sooner on Mac and Linux: Claude Code now starts while you are still speaking
- Undo a word fix in History: a link beside "Saved" puts the text and your saved words back
- Saved Arabic words are now also found with a particle attached, such as wa, li or al
- Updates you have downloaded install the next time Enbate7 starts on Windows and Linux
- Claude Code installed with npm is now found on Windows
- Fixing a word in an old dictation now writes its English again too
- Two words with a mark between them, such as Star - Cell, can be fixed as one
- Fixing a word in an annotation keeps every other word under its own picture
- Words says when a word, spelling or note is too long, or when all 500 places are taken
- A word found by a search in Words stays open while you change it
- Deleting Gemma 4 no longer holds up the window
- What Claude Code says when it fails, which can include your dictation, is no longer written to the log
- Claude Code is no longer looked for in folders that any user of a Windows computer can create
- The Windows installer puts the old version back when it can't finish
- The install command works on a Linux whose temporary folder can't run programs
- The first run now shows Egyptian Arabic becoming English as you hold the key and let go
- The first run's chats and practice game have clearer messages, from people with Arab names
- Gemma 4 can now write the English on Linux too, offline, using your graphics card if it can
- NixOS: the usual install command now builds Enbate7 with Nix, and running it again updates it
- Gemma 4 no longer reads its instructions twice when a dictation is ready before it is
- The start sound on Linux now plays as you press the shortcut, without waiting for the microphone
- New logo: a sleeping orange cat, in the app, the menu bar and the tray
- New annotations are saved in a folder named Enbate7; older ones stay where they were
- Gemma 4 can write the English on a Mac, offline and with no account, after a 4.2 GB download
- Fixing a word in History now updates the sentence too, ready to copy
- New colours in the window and in the dictation indicator
- Models from OpenCode can no longer be chosen, as they only answer inside OpenCode
