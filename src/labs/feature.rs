//! The Labs registry: every feature this build can have, with its settings
//! field and OS availability in one table.

use super::Os;
use crate::app_settings::{AppSettings, LabsSettings};

const MACOS: &[Os] = &[Os::Macos];
const WINDOWS: &[Os] = &[Os::Windows];
const LINUX: &[Os] = &[Os::Linux];
const MACOS_WINDOWS: &[Os] = &[Os::Macos, Os::Windows];
const WINDOWS_LINUX: &[Os] = &[Os::Windows, Os::Linux];
const EVERY: &[Os] = &[Os::Macos, Os::Windows, Os::Linux];

struct Descriptor {
    settings_key: &'static str,
    extra_keys: &'static [&'static str],
    oses: &'static [Os],
}

macro_rules! field_read {
    ($settings:expr, labs($field:ident)) => {
        $settings.labs.$field
    };
    ($settings:expr, app($($seg:ident).+)) => {
        $settings.$($seg).+
    };
}

macro_rules! field_read_labs {
    ($labs:expr, labs($field:ident)) => {
        $labs.$field
    };
    ($labs:expr, app($($seg:ident).+)) => {
        false
    };
}

macro_rules! field_write {
    ($settings:expr, $on:expr, labs($field:ident)) => {
        $settings.labs.$field = $on
    };
    ($settings:expr, $on:expr, app($($seg:ident).+)) => {
        $settings.$($seg).+ = $on
    };
}

macro_rules! field_key {
    (labs($field:ident)) => {
        concat!("labs.", stringify!($field))
    };
    (app($head:ident . $tail:ident)) => {
        concat!(stringify!($head), ".", stringify!($tail))
    };
    (app($only:ident)) => {
        stringify!($only)
    };
}

macro_rules! define_features {
    (
        $(
            $variant:ident => $storage:ident($($path:ident).+),
            $oses:ident
            $(, extra: [$($extra:literal),* $(,)?])?
            ;
        )*
    ) => {
        /// One Labs feature.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum Feature {
            $($variant,)*
        }

        const DESCRIPTORS: &[Descriptor] = &[
            $(
                Descriptor {
                    settings_key: field_key!($storage($($path).+)),
                    extra_keys: &[$($($extra),*)?],
                    oses: $oses,
                },
            )*
        ];

        impl Feature {
            pub const ALL: [Self; DESCRIPTORS.len()] = [$(Self::$variant,)*];

            const fn descriptor(self) -> &'static Descriptor {
                &DESCRIPTORS[self as usize]
            }

            /// Whether `settings` turn it on.
            pub fn on(self, settings: &AppSettings) -> bool {
                match self {
                    $(Self::$variant => field_read!(settings, $storage($($path).+)),)*
                }
            }

            /// Whether `labs` turn it on (features whose switch lives outside
            /// `LabsSettings` read false here and do not use the runtime bank).
            pub(super) fn on_labs(self, labs: &LabsSettings) -> bool {
                match self {
                    $(Self::$variant => field_read_labs!(labs, $storage($($path).+)),)*
                }
            }

            /// Sets this feature's raw switch field without running `set`'s
            /// shortcut-repair side effects (for `crate::policy` enforcement).
            pub(crate) fn set_field(self, settings: &mut AppSettings, on: bool) {
                match self {
                    $(Self::$variant => field_write!(settings, on, $storage($($path).+)),)*
                }
            }

            /// The feature-specific managed lock that governs this feature
            /// (in addition to `Lock::Labs`, which locks every Labs feature).
            pub const fn lock(self) -> Option<crate::policy::Lock> {
                match self {
                    Self::GnomeAnnotate | Self::AnnotatePointerScreen => {
                        Some(crate::policy::Lock::Annotate)
                    }
                    _ => None,
                }
            }
        }
    };
}

define_features! {
    LiveText => labs(live_text), EVERY;
    FasterLiveText => labs(faster_live_text), EVERY;
    UnloadIdle => labs(unload_idle), EVERY, extra: ["labs.unload_idle_minutes"];
    PickerSortFilter => labs(picker_sort_filter), EVERY;
    BenchmarkDetails => labs(benchmark_details), EVERY;
    ParakeetUltra => labs(parakeet_ultra), EVERY;
    HistoryStats => labs(history_stats), EVERY;
    HistoryStatsStrip => labs(history_stats_strip), EVERY;
    RecentDictations => labs(recent_dictations), MACOS;
    SkipPauses => labs(skip_pauses), WINDOWS_LINUX;
    OutputFixes => labs(output_fixes), EVERY;
    ModelInPlace => labs(model_in_place), EVERY;
    KQuantModels => labs(k_quant_models), EVERY;
    PickerDownloaded => labs(picker_downloaded), EVERY;
    KeepRecordings => labs(keep_recordings), EVERY, extra: ["labs.dictation_audio_max_count"];
    HideMenuBarIcon => labs(hide_menu_bar_icon), MACOS;
    StartInMenuBar => labs(start_in_menu_bar), MACOS;
    GnomeClipboardRestore => labs(gnome_clipboard_restore), LINUX;
    NotchIndicator => labs(notch_indicator), MACOS;
    GnomeAnnotate => labs(gnome_annotate), LINUX;
    AnnotatePointerScreen => labs(annotate_pointer_screen), LINUX;
    ApiProcessing => labs(api_processing), EVERY;
    ApiTimestamps => labs(api_timestamps), EVERY;
    SpeakersOnly => labs(speakers_only), EVERY;
    PauseMenu => labs(pause_menu), MACOS;
    CopyDictationAudio => labs(copy_dictation_audio), EVERY;
    KeepCancelledWords => labs(keep_cancelled_words), MACOS;
    VocabularyFiles => labs(vocabulary_files), EVERY;
    VocabularyMenu => labs(vocabulary_menu), MACOS;
    AnnotateShortcutPastes => labs(annotate_shortcut_pastes), MACOS_WINDOWS;
    HudHeight => labs(hud_height), MACOS, extra: ["labs.hud_bottom_gap"];
    IndicatorFollowsMouse => labs(indicator_follows_mouse), MACOS;
    DictationMenu => labs(dictation_menu), MACOS;
    LiquidGlassHud => labs(liquid_glass_hud), MACOS;
    ClassicIndicator => labs(classic_indicator), EVERY;
    RiseAndFallSounds => labs(rise_and_fall_sounds), EVERY;
    DictationMic => labs(dictation_mic), MACOS;
    VocabularySpellings => labs(vocabulary_spellings), EVERY;
    SoundAlikeVocabulary => labs(sound_alike_vocabulary), EVERY;
    HistoryActions => labs(history_actions), EVERY;
    OnlyMyLanguages => labs(only_my_languages), EVERY, extra: ["labs.auto_languages"];
    WindowsProxySignIn => labs(windows_proxy_sign_in), WINDOWS;
}

impl Feature {
    /// The OSes that have the feature, in the order Enbate7's website names
    /// them.
    pub const fn oses(self) -> &'static [Os] {
        self.descriptor().oses
    }

    /// The feature `enbate7 settings` key `key` switches (its toggle, or a
    /// companion key such as Unload when idle's minutes).
    pub fn for_settings_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|feature| {
            let info = feature.descriptor();
            info.settings_key == key || info.extra_keys.contains(&key)
        })
    }

    /// Whether this OS has the feature at all, in any build: one of its
    /// [`Self::oses`].
    pub fn on_this_os(self) -> bool {
        self.oses().contains(&Os::CURRENT)
    }

    /// Why turning this feature off is refused now: Parakeet Ultra stays on
    /// while it is the dictation model, until a switch to another succeeds.
    pub fn off_refusal(self, settings: &AppSettings) -> Option<&'static str> {
        (self == Self::ParakeetUltra
            && settings.transcription.model
                == crate::transcription::models::TranscriptionModelId::ParakeetUltra)
            .then_some(
                "Parakeet Ultra is the dictation model; choose another model before turning it off",
            )
    }

    pub fn set(self, settings: &mut AppSettings, on: bool) {
        self.set_field(settings, on);
    }
}
