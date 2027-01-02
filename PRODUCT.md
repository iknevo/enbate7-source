# Product

<!-- impeccable:product-schema 1 -->

Written from the README and the code, not from an interview.

## Platform

web

The app is a native Rust window on macOS, Windows and Linux, which this schema
has no name for. `web` here covers the site in `site/`.

## Users

People who speak Egyptian Arabic mixed with English and have to write in
English: messages, documents, code reviews, prompts. They are inside another app
when they use Enbate7, and see its window only to set it up or fix a word.

## Product Purpose

Hold a key, speak, let go, and clean English is typed where the cursor is. It
works when the text can be sent without editing it.

## Positioning

The speech model is made for Egyptian Arabic mixed with English and runs on the
person's own computer. The English comes from the Claude they already have, or
from a model that runs on their Mac or Linux computer, so Enbate7 has no subscription.

## Operating Context

Runs from the menu bar or tray all day. The recording overlay sits over any app,
on any background. The window has four pages: General, Output, History and
Annotate.

## Capabilities and Constraints

- macOS 15 or later on Apple silicon, Windows and Linux x64. No phone apps.
- Audio never leaves the computer. The text goes only to the AI model the person
  chose, and not at all with Write in English off.
- Annotations are only copied, never sent to a coding agent.
- There is no Meetings and no Labs, and neither comes back.
- The site is one page with no build step.

## Brand Commitments

- The name is Enbate7, انبطح, "submit to the AI and turn off your mind". The 7 is the Arabic ح.
  It was first called Oolha.
- The logo is an orange cat with a man's body in striped pyjamas, asleep flat on his
  sofa at night, in pixel art. He was drawn for Enbate7.
- The site is a subtitled film in the same pixels: his living room, with what he says in
  Arabic lettering and what is typed as a yellow subtitle.
- The app's window has the living room's colours (dark green, cream and lamplight) but
  none of its pixel art. The first-run pages have one grainy gradient of them.

## Evidence on Hand

Pictures of the app in `docs/images`. There are no testimonials, user numbers or
press: don't invent any.

## Product Principles

1. The person is busy in another app. Take as little of their attention as possible.
2. Say plainly what leaves the computer.
3. Settings are for reading: decoration stays off them.
4. Every page works in light and dark, and on all three systems.

## Accessibility & Inclusion

Text contrast of at least 4.5:1 in both themes, tested in `src/rune_ui/theme.rs`.
Everything works from the keyboard, and Reduce Motion is followed. Arabic runs
right to left wherever it appears.
