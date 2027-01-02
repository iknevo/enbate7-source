//! The English title and line each Labs card shows. The window translates
//! them (`desktop::i18n`), and Enbate7's website builds a page per lab from them
//! (`labs::web`, `site/src/labs.json`).

use super::Feature;

impl Feature {
    /// The card's title.
    pub const fn title(self) -> &'static str {
        match self {
            Self::LiveText => "Live text",
            Self::FasterLiveText => "Faster live text",
            Self::LiveTyping => "Live typing",
            Self::CompositorShortcuts => "Compositor shortcuts",
            Self::TerminalPaste => "Terminal paste",
            Self::KeyboardModelSwitching => "Switch model with keyboard language",
            Self::ModelSwitchShortcut => "Model switch shortcut",
            Self::MouseShortcuts => "Mouse shortcuts",
            Self::CancelAnyMode => "Cancel in any mode",
            Self::PauseBrowser => "Also pause the browser",
            Self::ShareShortcut => "Share dictation shortcut with other apps",
            Self::UnloadIdle => "Free memory when idle",
            Self::KeepOnClipboard => "Keep dictation on clipboard",
            Self::PasteDictationAudio => "Paste dictation audio",
            Self::CopyOnly => "Copy dictation only",
            Self::ReturnToApp => "Return to app",
            Self::SpokenFormatting => "Spoken formatting",
            Self::FillerWords => "Remove filler words",
            Self::TechWords => "Tech terms",
            Self::ItalianCleanup => "Clean up Italian",
            Self::CleanUpWithAppleIntelligence => "Clean up with Apple Intelligence",
            Self::NeutralVoice => "Neutral voice",
            Self::PromptRewrite => "Rewrite as a prompt",
            Self::SecondDictationShortcut => "Second dictation shortcut",
            Self::TerminalPasteShortcut => "Terminal paste shortcut",
            Self::SmartSpacing => "Smart spacing",
            Self::SpokenSymbols => "Spoken symbols",
            Self::PickerSortFilter => "Sort and filter models",
            Self::SidedChords => "Left and right keys",
            Self::TapOrHold => "Tap or hold",
            Self::DoubleTapModifiers => "Double-tap Option, Command, or Globe",
            Self::BenchmarkDetails => "Model test details",
            Self::ParakeetUltra => "Parakeet Ultra",
            Self::StandaloneSpecialKeys => "Special keys alone",
            Self::HistoryStats => "Dictation stats",
            Self::HistoryStatsStrip => "Stats on History",
            Self::RecentDictations => "Copy recent dictations",
            Self::SkipPauses => "Skip long pauses",
            Self::OutputFixes => "Fix results in Output",
            Self::ModelInPlace => "Use model files where they are",
            Self::KQuantModels => "Smaller model files",
            Self::PickerDownloaded => "Downloaded models only",
            Self::SectionKeyAlone => "§ key alone",
            Self::MicrophoneKeyAlone => "Microphone key alone",
            Self::KeepRecordings => "Keep recordings",
            Self::Appearance => "Appearance",
            Self::HideMenuBarIcon => "Hide menu bar icon",
            Self::StartInMenuBar => "Start in the menu bar",
            Self::GnomeClipboardRestore => "Restore clipboard on GNOME",
            Self::TypedText => "Transform typed text",
            Self::NotchIndicator => "Notch indicator",
            Self::GnomeAnnotate => "Annotate on GNOME",
            Self::AnnotatePointerScreen => "Record the screen under the pointer",
            Self::CapsLockDictation => "Caps Lock dictation",
            Self::ApiProcessing => "Process API transcripts",
            Self::ApiTimestamps => "Timestamps in API transcripts",
            Self::SpeakersOnly => "Only on speakers",
            Self::MoreDictationShortcuts => "More dictation shortcuts",
            Self::PauseMenu => "Pause from menu bar",
            Self::VoicePrompt => "Rewrite by voice",
            Self::CursorContext => "Rewrite reads nearby text",
            Self::YoloMode => "YOLO mode",
            Self::CopyDictationAudio => "Copy dictation audio",
            Self::StopPhrase => "Stop phrase",
            Self::HoldThroughKeys => "Hold through other keys",
            Self::ModesEditor => "Modes editor",
            Self::SkipShortRewrites => "Paste short dictations fast",
            Self::DropTranscribe => "Transcribe dropped audio",
            Self::KeepCancelledWords => "Keep cancelled words",
            Self::VocabularyFiles => "Vocabulary files",
            Self::VocabularyMenu => "Vocabulary menu",
            Self::AnnotateShortcutPastes => "Shortcut pastes a capture",
            Self::Signature => "Signature",
            Self::DictationStyle => "Dictation style",
            Self::HudHeight => "HUD height",
            Self::IndicatorFollowsMouse => "Indicator follows mouse",
            Self::ClipboardPhrase => "Clipboard phrase",
            Self::MiddleMouseDictation => "Middle mouse dictation",
            Self::DictationMenu => "Dictate from menu bar",
            Self::LiquidGlassHud => "Liquid Glass HUD",
            Self::VoiceRemote => "Voice remote",
            Self::ClassicIndicator => "Classic indicator",
            Self::RiseAndFallSounds => "Rise and fall sounds",
            Self::DictationMic => "Pick the microphone from the CLI",
            Self::HorizonTyping => "Type into Omnissa Horizon",
            Self::VocabularySpellings => "Misheard as for every model",
            Self::SoundAlikeVocabulary => "Sound-alike vocabulary",
            Self::ShortcutPicksMode => "Each shortcut picks a mode",
            Self::HistoryActions => "History actions",
            Self::OnlyMyLanguages => "Only my languages",
            Self::NewSettingsWindow => "New settings window",
            Self::ToggleStopImmediately => "Stop immediately in Toggle mode",
            Self::Translate => "Translate",
            Self::WindowsProxySignIn => "Sign in to proxies with Windows",
            Self::LocalOcr => "Read text from screen",
            Self::KeyboardShortcuts => "Keyboard shortcuts",
            Self::RefinedNavigation => "Refined navigation",
        }
    }

    /// The card's one line, under its title.
    pub const fn summary(self) -> &'static str {
        match self {
            Self::LiveText => {
                "Show your words next to the small recording indicator (Dictation HUD) as you speak, before the text is pasted"
            }
            Self::FasterLiveText => {
                "Show live words sooner, and paste text from the same shorter lookahead, at a little more GPU work"
            }
            Self::CompositorShortcuts => {
                "On Wayland desktops that offer it, such as Hyprland, the desktop binds the exact keys you record, without a config edit"
            }
            Self::LiveTyping => {
                "On Wayland, show your words in the text box as you speak, then Enbate7 types the text there"
            }
            Self::TerminalPaste => "Paste with Ctrl+Shift+V so terminals accept it",
            Self::KeyboardModelSwitching => {
                "When you switch keyboard language, Enbate7 switches to the speech model you picked for it"
            }
            Self::ModelSwitchShortcut => {
                "One shortcut swaps dictation to another model and language, and pressing it again swaps back"
            }
            Self::MouseShortcuts => "Use a mouse button, such as a side button, as a shortcut",
            Self::CancelAnyMode => {
                "The Cancel shortcut discards a dictation in every trigger mode, including a double-tap lock, not only in Tap"
            }
            Self::PauseBrowser => {
                "While dictating with Pause media: YouTube and other tabs, resumed only if Enbate7 paused them"
            }
            Self::ShareShortcut => {
                "Other apps see your dictation key too, so it can also be push-to-talk in apps like Discord"
            }
            Self::UnloadIdle => {
                "Frees the speech model's memory after a while unused. The next dictation reloads it."
            }
            Self::KeepOnClipboard => {
                "Leave the dictation on the clipboard after pasting instead of restoring what was there"
            }
            Self::PasteDictationAudio => {
                "When you dictate into the OpenCode desktop app, Enbate7 pastes the recording along with the words. OpenCode uses the audio when its model can listen, and the words otherwise. Nothing is saved."
            }
            Self::CopyOnly => "Put the dictation on the clipboard instead of pasting it",
            Self::ReturnToApp => {
                "If another app comes to the front while you dictate, Enbate7 switches back to the app you started in before pasting. If it can't, nothing is pasted and Paste last dictation has the text."
            }
            Self::SpokenFormatting => {
                "Say \"new line\", \"new paragraph\", \"open quote\", or \"close quote\" to insert line breaks and quotation marks"
            }
            Self::FillerWords => {
                "Remove filler words such as um and uh from dictations, without an AI model"
            }
            Self::TechWords => {
                "Write common tech terms the standard way in English, French, and Italian dictations: spoken letters such as a p i become API, and github becomes GitHub"
            }
            Self::ItalianCleanup => {
                "Remove ehm, uhm, and mmm from Italian dictations and fix slips like perchè and pò, without an AI model"
            }
            Self::CleanUpWithAppleIntelligence => {
                "Fix clearly misheard words and things you correct out loud in each dictation, using Apple Intelligence on this Mac"
            }
            Self::NeutralVoice => {
                "Rewrite dictations in chosen modes into plain, neutral wording on this Mac, so your writing style doesn't show"
            }
            Self::PromptRewrite => {
                "Turn dictations in chosen modes into a short prompt for coding agents on this Mac: the goal first, then constraints, done when, and open questions as lists"
            }
            Self::SecondDictationShortcut => {
                "Another shortcut that dictates like the main one, such as a key on an external keyboard"
            }
            Self::TerminalPasteShortcut => {
                "Another dictation shortcut that always pastes with Ctrl+Shift+V"
            }
            Self::SmartSpacing => "Add a space before a dictation pasted right after a word",
            Self::SpokenSymbols => {
                "Say \"comma\", \"colon\", \"hashtag\", \"underscore\", or \"slash\" to insert the symbol joined to its words"
            }
            Self::PickerSortFilter => {
                "Sort the speech model list by size or name and show only models for your language"
            }
            Self::SidedChords => {
                "Tell left and right Option, Command, Shift, and Control apart, so Right Command + Right Option doesn't trigger from the left keys"
            }
            Self::TapOrHold => {
                "In Toggle mode, hold the shortcut to dictate until you let go. A short tap still starts and stops."
            }
            Self::DoubleTapModifiers => {
                "In Double-tap mode, tap a shortcut made only of Option, Command, Shift, Control, or Globe, with no letter or number key, twice to dictate"
            }
            Self::BenchmarkDetails => {
                "Show each speech model's error rate, language, and how it was tested, in the model list"
            }
            Self::ParakeetUltra => {
                "Offer Parakeet Ultra, a tuned Parakeet v3 from Moondream, in the speech model list"
            }
            Self::StandaloneSpecialKeys if cfg!(target_os = "windows") => {
                "Use Insert, Home, End, Page Up, or Page Down as a shortcut by itself"
            }
            Self::StandaloneSpecialKeys => {
                "Use Menu, Pause, or Scroll Lock as a shortcut by itself, such as Caps Lock remapped to Menu"
            }
            Self::HistoryStats => {
                "Add a Stats button to History that summarizes the dictations you kept, with time saved against your typing speed, the hour you dictate most, a year-long heatmap, and all-time totals kept beyond History's retention (counts only, no text). The enbate7 history stats command prints it too"
            }
            Self::HistoryStatsStrip => {
                "Show your dictation totals in a compact strip at the top of History. Needs Dictation stats."
            }
            Self::RecentDictations => {
                "Copy one of your last five dictations from the menu bar, under Paste Last Dictation"
            }
            Self::SkipPauses => {
                "Shorten long pauses before the recording is turned into text, so slow computers paste sooner"
            }
            Self::OutputFixes => {
                "Offer Vocabulary and Fix this beside Output's Try result, to correct a wrong result"
            }
            Self::ModelInPlace => {
                "Add a speech model file without copying it, so several accounts can share one file"
            }
            Self::KQuantModels => {
                "Add your own speech model files saved in smaller formats (Q6_K, Q5_K, or Q4_K). They take less space, but Enbate7 hasn't checked them, so accuracy may vary."
            }
            Self::PickerDownloaded => {
                "Show only downloaded speech models in the list, with the space they take"
            }
            Self::SectionKeyAlone => {
                "Use the key left of 1 on ISO keyboards, § or a dead key such as ^, alone as a shortcut. Enbate7 takes it from every app while it's bound."
            }
            Self::MicrophoneKeyAlone => {
                "Use the mic key in F5's spot on Mac laptops as a shortcut. Once set, only Enbate7 gets it."
            }
            Self::KeepRecordings => {
                "Keep the audio of your dictations in History, so you can turn them into text again with another speech model"
            }
            Self::Appearance => "Use light or dark for the main window instead of the system's",
            Self::HideMenuBarIcon => {
                "Hide Enbate7's icon from the menu bar. Shortcuts keep working. Open Enbate7 again from Finder or Spotlight for Settings."
            }
            Self::StartInMenuBar => {
                "Enbate7 starts with its window closed and opens it only from the menu bar icon, even with the Dock icon shown"
            }
            Self::GnomeClipboardRestore => {
                "Put back what you copied before a dictation, through XWayland. Works only while XWayland is already running"
            }
            Self::TypedText => {
                "Add a shortcut that runs your Output steps on text you typed and replaces it."
            }
            Self::NotchIndicator => {
                "On a screen with a notch, the recording indicator grows out of the notch instead of sitting below the menu bar"
            }
            Self::GnomeAnnotate => {
                "On GNOME, show Annotate's recording controls and drawing over your screen. Works only while XWayland is already running. Esc can't stop drawing there, so use the pen button or let go of the Annotate key."
            }
            Self::AnnotatePointerScreen => {
                "On Wayland, a capture records the monitor you point at, and each monitor remembers its own screen"
            }
            Self::CapsLockDictation => {
                "Press Caps Lock to start dictating and again to finish. Enbate7 keeps Caps Lock off and uses its light while it records and writes the text"
            }
            Self::ApiProcessing => {
                "Apps that use Enbate7's local API can ask for text with Global mode's replacements, corrections, rewriting, and transformations applied"
            }
            Self::ApiTimestamps => {
                "Apps that use Enbate7's local API can ask when each word or phrase starts and ends"
            }
            Self::SpeakersOnly => {
                "Apply \"While dictating\" only when sound plays through speakers. Headphones are left alone."
            }
            Self::MoreDictationShortcuts => {
                "Up to four more shortcuts that each dictate like the main one, each with its own mode"
            }
            Self::PauseMenu => {
                "Add Pause Enbate7 to the menu bar. While paused, Enbate7 ignores its shortcuts so other apps get the keys"
            }
            Self::VoicePrompt => {
                "Say \"rewrite this\" and then what you want. Enbate7 redoes the text with the mode's AI model."
            }
            Self::CursorContext => {
                "Rewrite uses the text around the cursor to spell names and terms right and fit where it pastes."
            }
            Self::YoloMode => {
                "Press Return after a dictation is pasted, so the message sends itself"
            }
            Self::CopyDictationAudio => {
                "Copy a kept dictation's audio as a file from History, the menu bar, or the tray. Needs Keep recordings."
            }
            Self::StopPhrase => {
                "Say a phrase to finish a hands-free dictation. The phrase isn't added to the text."
            }
            Self::HoldThroughKeys if cfg!(target_os = "windows") => {
                "If a shortcut is made only of Ctrl, Alt, Shift, or the Windows key, with no letter or number key, pressing another key or clicking after the first second no longer ends the dictation. Let go to finish."
            }
            Self::HoldThroughKeys => {
                "If a shortcut is made only of Option, Command, Shift, Control, or Globe, with no letter or number key, pressing another key or clicking after the first second no longer ends the dictation. Let go to finish."
            }
            Self::ModesEditor => {
                "Edit each mode's apps, corrections and OpenCode rewrite in a Modes pane"
            }
            Self::SkipShortRewrites => {
                "Short dictations paste without the OpenCode rewrite, under a word count you set per mode"
            }
            Self::DropTranscribe => {
                "Drop a WAV, MP3, AAC, M4A, MP4, MOV, AIFF, CAF, FLAC, OGG, Opus, WebM, or MKV file on the Enbate7 window to save its transcript as a text file next to it"
            }
            Self::KeepCancelledWords => {
                "A cancelled dictation keeps what you said in History, labeled Cancelled"
            }
            Self::VocabularyFiles => {
                "Import terms from a CSV file in the Vocabulary sheet, or save the whole list as one"
            }
            Self::VocabularyMenu => {
                "Add terms to Vocabulary from the menu bar, or open the Vocabulary sheet"
            }
            Self::AnnotateShortcutPastes => {
                "Press the Annotate shortcut again to paste a finished capture when its capsule shows Paste"
            }
            Self::Signature => {
                "Add a line to the end of each dictation, such as \"Sent from Enbate7\""
            }
            Self::DictationStyle => {
                "Format every dictation as Polished, Casual, Notes, or Verbatim, like the iPhone app, without an AI model"
            }
            Self::HudHeight => {
                "Choose how high the dictation HUD sits above the Dock when it's at the bottom"
            }
            Self::IndicatorFollowsMouse => {
                "Show the dictation indicator next to your mouse pointer instead of at the top or bottom of the screen"
            }
            Self::ClipboardPhrase => {
                "Say \"my clipboard\" while dictating and Enbate7 pastes what you copied there, in quotes"
            }
            Self::MiddleMouseDictation => {
                "Hold the middle mouse button for half a second to start dictating hands-free, and again to finish. Escape cancels"
            }
            Self::DictationMenu => {
                "Add Start Dictation to the menu bar, for when the shortcut doesn't reach Enbate7"
            }
            Self::LiquidGlassHud => {
                "Give the dictation HUD and Enbate7's floating panels a smoked Liquid Glass shell, and a hover button to lock or finish dictation"
            }
            Self::VoiceRemote => {
                "Scroll windows and switch OpenCode sessions silently by voice, with a brief HUD echo and no spoken reply"
            }
            Self::ClassicIndicator => {
                "Show Enbate7's classic slim red recording bar instead of the dot indicator"
            }
            Self::RiseAndFallSounds => {
                "Add Rise and fall to Sounds: a rising start and a lower, falling stop"
            }
            Self::DictationMic => {
                "enbate7 dictation start --mic <name> records that dictation from the microphone named. Your saved microphone stays."
            }
            Self::HorizonTyping => {
                "Type dictations into Omnissa Horizon one key at a time instead of pasting, for sessions that block the clipboard"
            }
            Self::HistoryActions => {
                "Compare a dictation with the transcript it started from, and copy an old dictation rewritten by one of your modes"
            }
            Self::VocabularySpellings => {
                "Models that take no vocabulary, like Cohere Transcribe 2, GigaAM and Apple Speech, write your terms in place of their Misheard as spellings"
            }
            Self::SoundAlikeVocabulary => {
                "Spell names and split words from your Vocabulary your way when a transcript writes them another way that sounds the same"
            }
            Self::ShortcutPicksMode => {
                "Give each extra dictation shortcut its own mode, so its dictations use that mode's vocabulary, replacements, and rewrite instead of the ones matching the app in front"
            }
            Self::OnlyMyLanguages => {
                "On Auto, transcribe only in the languages you choose, so a short clip never comes out in a language you don't speak"
            }
            Self::NewSettingsWindow => {
                "Flat groups, plainer names and one-click controls in every settings view"
            }
            Self::ToggleStopImmediately => {
                "Stop listening when you press the shortcut again. Text can appear sooner, but pressing too early can cut off your last word."
            }
            Self::Translate => "Translate your speech into another language.",
            Self::WindowsProxySignIn => {
                "When your network's proxy asks for a sign-in, Enbate7 signs in with your Windows account so model downloads get through."
            }
            Self::LocalOcr => {
                "Read text from the focused window screenshot with local OCR and add it as dictation context"
            }
            Self::KeyboardShortcuts => "List available shortcuts. Requires New settings window.",
            Self::RefinedNavigation => {
                "Underline rail in Labs, drill-in Settings, and anchored split dividers"
            }
        }
    }
}
