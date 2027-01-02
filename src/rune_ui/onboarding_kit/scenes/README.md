# Onboarding scenes

Each `.scene` file is one "Without Enbate7" disaster and its "With Enbate7" payoff.
One command per line; `#` starts a comment. Times are seconds, measured from
the previous line, so you rarely have to time anything by hand. A `[…]` at the
end of a line holds options. `scripts/check onboarding` parses every scene and
reports errors with their line numbers.

**Setting** (at the top)
- `title Launch Room`: the thread's name. `rename` can change it later.
- `group Karim, you, and 3 investors`: makes it a group chat, with that subtitle. Leave it out for a one-on-one.
- `boss Karim amber`: the main other person, with an optional colour (`amber apple blue cobalt coral ember lilac mint solaris yuzu`). Initials come from the name.
- `side Nour`: up to three side characters, each with an optional colour.
- `pill Karim is presenting`: the red status pill at the right of the header, level with the title (optional).
- `lead Investors are waiting. One quick reply by hand.`: the line under the title.

**Without Enbate7.** Lines before `start` are already in the thread when the scene opens. `end` is the last line.
- `Karim: text [0.4]`: someone's message. Without a number, the scene holds for its reading time. `[#desk]` names the line for a later `tap`.
- `cut 0.5 Karim: text`: lands 0.5 s from now, while you go on typing.
- `type text [panic 0.2-0.9]`: you type by hand, typos and all. Panic (0 calm, 1 frantic) sets the pace and how hard the keys hit; without it, panic stays where it was.
- `careful text [pace 0.09]`: slow, even typing, trying very hard.
- `delete 3` removes characters, `wait 0.4` pauses, and `wait freeze` holds the long silence.
- `send` sends the draft. Add `meant <text>` when it went out wrong: each word that differs counts as a typo. `send slip` means a finger hit Return by accident. Type what the fingers hit (`sorry fat fingers`), and put what you meant on the send.
- `autocorrect definately -> definitely`: slow motion as Return goes down, the swap, and the AUTOCORRECT slam. The next `send` sends it.
- `read` puts "Read" under your last message. `dots 0.5` shows the boss typing (`dots` alone is the usual length, `dots 0.4 after 0.2` runs under what follows). `flare` flashes the pill. `elbow` knocks Caps Lock on, or off again.
- `tap ❤ 👍 1.1 ‼`: tapbacks on the line just above (`tap @desk …` for a named one), even if a later line lands first. Each lands 0.2 s after the last unless you give it a time. Glyphs: `❤ 👍 👎 ‼ ? haha`.
- `end removed`, `end left`, `end blocked` or `end undelivered` cuts you off mid-word with that system line ("Karim removed you from “Launch Room”", "Karim left the conversation", "Karim blocked you", "Message not delivered"). `end removed: custom text` changes the wording.

**With Enbate7** (after `with`): your one spoken sentence, then an out-of-proportion triumph. Aim for about 8 s.
- `enbate7 Yes, we're ready. Everything's tested, go ahead.`: the sentence, spoken in about 1.5 s.
- `said أيوه، جاهزين. يلا ابدأ.`, before `enbate7`, when you say it in Arabic: the words show under the indicator as you talk, and `enbate7` is the English that lands once you let go (optional). Each word is drawn on its own, so one that starts in English can't end in punctuation: write `الـfeatures،`, not `features،`.
- Then `tap` rains on it, and replies land fast (0.35 s apart unless given a time). Build the escalation in threes.
- `status Karim made you CEO`: a celebratory system pill. `rename Bow Before You` renames the thread with a pill. You can use more than one of each.
- `pill You're presenting`: changes the red pill as the line before it lands (`pill off` hides it). It needs a `pill` at the top.
- `effect confetti` or `effect fireworks` (both are allowed).
- `score {enbate7}, no typos, one company.` and `typed Typing: {secs}, {typos}, and one job.`: the score. `{enbate7}` becomes "1.5 seconds", and `{secs}` and `{typos}` are filled in from the run ("27 seconds", "5 typos").

```
title  Dinner with Omar         # one-on-one: no `group`
boss   Omar coral
lead   Your friend is waiting. One quick reply by hand.
Omar: so are you coming?
start
Omar: I'm at the table [0.4]
type   ys omw [panic 0.3-0.6]
send   slip meant yes omw    # a finger hit Return; 1 typo
read
tap    ? 0.6
end    blocked
with
enbate7    Yes, on my way. Two minutes out, order the wine.
tap    ❤ ❤ ‼
Omar:  wow. a full sentence
Omar:  dinner is on me
status Omar pinned your message
effect confetti
score  {enbate7}, no typos, one free dinner.
typed  Typing: {secs}, {typos}, and one friend.
```

## Sketches

`sketch-*.scene` files are what "Watch another one" plays while the speech
model downloads: a "Without Enbate7" part only, no `with`, `score` or `typed`,
ending at `end`. Each runs 15–18 s, and the first run cuts one short only
after a reply has gone out, so give it a few replies. They are listed in
`sketches.rs`, in the order they play.

## Limits and checking

A scene holds at most 18 lines in "Without Enbate7" (counting yours and the
ending) and 8 in "With Enbate7", one `autocorrect`, one `elbow`, and 4
tapbacks per line. "Without Enbate7" runs 26–36 s (the C scenes and the
shipping default keep v3's approved 22 s), and "With Enbate7" finishes within 8 s
of the shortcut. Check a folder of scenes, with every mistake
reported by line:

```sh
ENBATE7_VALIDATE_SCENES=/path/to/scenes cargo test --bin enbate7 validate_scene_folder -- --nocapture
```
