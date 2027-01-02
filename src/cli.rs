//! Argument schema, separate from process startup and dispatch.
use crate::{control, dictation};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[cfg(target_os = "macos")]
#[derive(Parser)]
#[command(
    name = "enbate7",
    version = crate::VERSION,
    long_version = option_env!("ENBATE7_LOCAL_LONG_VERSION"),
    about = "Local, observable voice control",
    long_about = "Local, observable voice control.\n\n\
        Control commands (status, dictation, settings, model, window, …) drive \
        the one running Enbate7 over its owner-only local API and never launch it, except `start` \
        and `restart`. Every one takes --json for a versioned reply (docs/cli.md). Exit codes: \
        0 done or nothing to change, 1 refused or failed, 2 usage, 3 Enbate7 isn't running.",
    after_help = "Run `enbate7 <command> --help` for details, or `enbate7 settings list` for every setting."
)]
pub(super) struct Cli {
    #[command(subcommand)]
    pub(super) command: Option<Command>,
}

#[cfg(target_os = "macos")]
#[derive(Subcommand)]
pub(super) enum Command {
    #[command(flatten)]
    Control(control::cli::ControlCli),
    /// Run the desktop app with local dictation.
    App {
        /// Start in the menu bar without opening the window.
        #[arg(long)]
        hidden: bool,
        /// Capture from this microphone instead of the saved one or the system default.
        #[arg(long)]
        device: Option<String>,
        /// Arguments for a headless render, such as `--snap out.png --scene modes`.
        #[arg(last = true)]
        rune_args: Vec<String>,
    },
    /// Listen and transcribe until interrupted.
    Listen {
        /// Capture from this microphone instead of the saved one or the system default.
        #[arg(long)]
        device: Option<String>,
    },
    /// Run the headless local API service.
    #[command(hide = true)]
    Service {
        /// Run as a direct child whose stdin is owned by the host application.
        #[arg(long)]
        embedded: bool,
    },
    /// Inspect and control the running desktop app or offline audio tools.
    Dev {
        #[command(subcommand)]
        command: DevCommand,
    },
    /// Measure the local transcription runtime against a fixed WAV corpus.
    #[command(hide = true)]
    BenchmarkTranscription {
        /// JSON manifest containing audio paths and reference transcripts.
        manifest: PathBuf,
        /// Runtime to measure.
        #[arg(long, value_enum, default_value = "transcribe-cpp")]
        backend: TranscriptionBenchmarkBackend,
        /// Override the default GGUF model path for the transcribe.cpp backend.
        #[arg(long)]
        model: Option<PathBuf>,
        /// Full-corpus passes discarded before measurement.
        #[arg(long, default_value_t = 1)]
        warmups: usize,
        /// Full-corpus measured passes.
        #[arg(long, default_value_t = 7)]
        runs: usize,
        /// Hear with the manifest's scoring vocabulary (Parakeet's bias, the
        /// "sounds like" and sound-alike passes) at Normal boost, instead of
        /// none.
        #[arg(long)]
        bias: bool,
    },
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, ValueEnum)]
pub(super) enum TranscriptionBenchmarkBackend {
    Onnx,
    TranscribeCpp,
}

#[cfg(target_os = "macos")]
#[derive(Subcommand)]
pub(super) enum DevCommand {
    /// Evaluate a local cleanup checkpoint from NDJSON without starting the app.
    CleanupEval(dictation::cleanup::cleanup_eval::Args),
    #[cfg(debug_assertions)]
    /// Inspect the running app and window state.
    Status,
    #[cfg(debug_assertions)]
    /// Drive a deterministic HUD state.
    Hud {
        #[arg(value_enum)]
        state: control::developer_control::DeveloperHudState,
    },
    #[cfg(debug_assertions)]
    /// Open the app and select a pane.
    Show {
        #[arg(value_enum)]
        pane: control::developer_control::DeveloperPane,
    },
}
