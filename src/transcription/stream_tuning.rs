//! The stream geometry Enbate7 asks a Parakeet streaming model for: the env
//! overrides (buffered models), else the model's own default.
//!
//! A live stream's first words can only be decoded once the model has heard a
//! whole `chunk + right` lookahead. A buffered model's GGUF carries the menus
//! every request must come from, in encoder frames:
//! `stt.parakeet.encoder.att_chunk_{left,chunk,right}_choices`. The native
//! stream begin validates each field against them, so nothing here is
//! hard-coded to one model's menu.

use std::path::Path;

use transcribe_cpp::{ParakeetBufferedStreamOptions, StreamExtension, StreamOptions};

use crate::transcription::gguf_header::{self, GgufHeader};

/// Whether the GGUF at `path` carries a buffered Parakeet model's chunk menus;
/// false when its header cannot be read.
pub(crate) fn is_buffered(path: &Path) -> bool {
    gguf_header::read(path).is_ok_and(|header| has_buffered_menus(&header))
}

/// Whether `header` has all a buffered model's menus need: its encoder frame
/// and both menus.
fn has_buffered_menus(header: &GgufHeader) -> bool {
    let scalar = |key: &str| header.u32s.get(key).copied().map(i64::from);
    // Milliseconds per encoder frame, divided as the native resolver does.
    let frame_ms = || {
        let subsampling = scalar("stt.parakeet.encoder.subsampling_factor")?;
        let hop = scalar("stt.frontend.hop_length")?;
        let sample_rate = scalar("stt.frontend.sample_rate")?.max(1);
        let frame_ms = subsampling.checked_mul(hop)?.checked_mul(1_000)? / sample_rate;
        i32::try_from(frame_ms).ok()
    };
    let menu = |key: &str| {
        header
            .int32_arrays
            .get(key)
            .is_some_and(|frames| !frames.is_empty())
    };
    frame_ms().is_some_and(|ms| ms > 0)
        && menu("stt.parakeet.encoder.att_chunk_chunk_choices")
        && menu("stt.parakeet.encoder.att_chunk_right_choices")
}

/// What this process asks a Parakeet stream for.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct StreamTuning {
    /// `HEX_STREAM_CHUNK_MS`, when it parses.
    chunk_ms: Option<i32>,
    /// `HEX_STREAM_RIGHT_MS`, when it parses.
    right_ms: Option<i32>,
}

impl StreamTuning {
    /// The tuning a model uses, the env overrides as written: only a Parakeet
    /// model has geometry to tune, so every other architecture keeps the
    /// default (no extension).
    pub(crate) fn for_model(parakeet: bool) -> Self {
        if !parakeet {
            return Self::default();
        }
        let read = |name: &str| {
            std::env::var(name)
                .ok()
                .and_then(|value| value.parse::<i32>().ok())
        };
        Self {
            chunk_ms: read("HEX_STREAM_CHUNK_MS"),
            right_ms: read("HEX_STREAM_RIGHT_MS"),
        }
    }

    /// The stream extension this tuning asks for, or `None` for the model's
    /// own default geometry. A chunk alone sets the right context too.
    fn extension(self) -> Option<StreamExtension> {
        if self == Self::default() {
            return None;
        }
        Some(StreamExtension::ParakeetBuffered(
            ParakeetBufferedStreamOptions {
                left_ms: None,
                chunk_ms: self.chunk_ms,
                right_ms: self.right_ms.or(self.chunk_ms),
            },
        ))
    }

    /// The stream options this tuning asks for.
    pub(crate) fn options(self) -> StreamOptions {
        StreamOptions {
            family: self.extension(),
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcription::gguf_header::tests::{GgufParts, gguf_with, read_header};

    #[test]
    fn a_buffered_model_is_known_by_its_frame_size_and_menus() {
        let u32s = [
            ("stt.parakeet.encoder.subsampling_factor", 8),
            ("stt.frontend.hop_length", 160),
            ("stt.frontend.sample_rate", 16_000),
        ];
        let chunk: (&str, &[i32]) = (
            "stt.parakeet.encoder.att_chunk_chunk_choices",
            &[1, 2, 7, 13],
        );
        let right: (&str, &[i32]) = (
            "stt.parakeet.encoder.att_chunk_right_choices",
            &[0, 1, 2, 3, 4, 7, 13],
        );
        let buffered = |u32s: &[(&str, u32)], int32_arrays: &[(&str, &[i32])]| {
            has_buffered_menus(&read_header(gguf_with(&GgufParts {
                u32s,
                int32_arrays,
                ..GgufParts::default()
            })))
        };
        assert!(buffered(&u32s, &[chunk, right]));
        assert!(!buffered(&u32s[..1], &[chunk, right]));
        assert!(!buffered(&u32s, &[chunk]));
        // A cache-aware model's context pairs are no chunk menu.
        assert!(!buffered(
            &u32s,
            &[(
                "stt.parakeet.encoder.att_context_size_choices",
                &[56, 13, 56, 6, 56, 3, 56, 0],
            )]
        ));
    }

    #[test]
    fn the_env_overrides_keep_right_following_chunk() {
        let wire = |chunk_ms, right_ms| match (StreamTuning { chunk_ms, right_ms }).extension() {
            Some(StreamExtension::ParakeetBuffered(options)) => {
                Some((options.chunk_ms, options.right_ms))
            }
            _ => None,
        };
        // A chunk alone still sets the right context, as it always has.
        assert_eq!(wire(Some(160), None), Some((Some(160), Some(160))));
        assert_eq!(wire(Some(560), Some(320)), Some((Some(560), Some(320))));
        // A right alone keeps the model's default chunk.
        assert_eq!(wire(None, Some(320)), Some((None, Some(320))));
        assert_eq!(wire(None, None), None);
    }

    #[test]
    fn a_non_parakeet_model_keeps_the_default_tuning() {
        assert_eq!(StreamTuning::for_model(false), StreamTuning::default());
    }
}
