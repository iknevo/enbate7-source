//! Reading a WAV file as mono samples, for a recorded level meter.

use std::fs;
use std::path::Path;

pub fn read_wav_mono_f32(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let bytes =
        fs::read(path).map_err(|err| format!("Failed to read {}: {err}", path.display()))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(format!("{} is not a valid RIFF WAVE file", path.display()));
    }

    let mut pos = 12usize;
    let mut format_tag = 0u16;
    let mut channels = 0u16;
    let mut sample_rate = 0u32;
    let mut bits_per_sample = 0u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_size = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let chunk_start = pos + 8;
        let chunk_end = chunk_start.saturating_add(chunk_size).min(bytes.len());

        if chunk_id == b"fmt " && chunk_size >= 16 {
            let fmt = &bytes[chunk_start..chunk_end];
            format_tag = u16::from_le_bytes([fmt[0], fmt[1]]);
            channels = u16::from_le_bytes([fmt[2], fmt[3]]);
            sample_rate = u32::from_le_bytes([fmt[4], fmt[5], fmt[6], fmt[7]]);
            bits_per_sample = u16::from_le_bytes([fmt[14], fmt[15]]);
            if format_tag == 0xFFFE && fmt.len() >= 40 {
                format_tag = u16::from_le_bytes([fmt[24], fmt[25]]);
            }
        } else if chunk_id == b"data" {
            data_slice = Some(&bytes[chunk_start..chunk_end]);
            break;
        }

        pos = chunk_start + chunk_size + (chunk_size & 1);
    }

    let data = data_slice.ok_or_else(|| format!("{} is missing a data chunk", path.display()))?;
    if channels == 0 || sample_rate == 0 {
        return Err(format!("{} has invalid WAV format header", path.display()));
    }

    let ch = usize::from(channels);
    let samples = match (format_tag, bits_per_sample) {
        (1, 16) => {
            let frame_bytes = 2 * ch;
            let mut out = Vec::with_capacity(data.len() / frame_bytes);
            for frame in data.chunks_exact(frame_bytes) {
                let mut sum = 0.0_f32;
                for c in 0..ch {
                    let s = i16::from_le_bytes([frame[c * 2], frame[c * 2 + 1]]);
                    sum += f32::from(s) / 32768.0;
                }
                out.push(sum / (ch as f32));
            }
            out
        }
        (1, 24) => {
            let frame_bytes = 3 * ch;
            let mut out = Vec::with_capacity(data.len() / frame_bytes);
            for frame in data.chunks_exact(frame_bytes) {
                let mut sum = 0.0_f32;
                for c in 0..ch {
                    let b0 = frame[c * 3] as i32;
                    let b1 = (frame[c * 3 + 1] as i32) << 8;
                    let b2 = ((frame[c * 3 + 2] as i8) as i32) << 16;
                    let s = b0 | b1 | b2;
                    sum += (s as f32) / 8_388_608.0;
                }
                out.push(sum / (ch as f32));
            }
            out
        }
        (1, 32) => {
            let frame_bytes = 4 * ch;
            let mut out = Vec::with_capacity(data.len() / frame_bytes);
            for frame in data.chunks_exact(frame_bytes) {
                let mut sum = 0.0_f32;
                for c in 0..ch {
                    let s = i32::from_le_bytes([
                        frame[c * 4],
                        frame[c * 4 + 1],
                        frame[c * 4 + 2],
                        frame[c * 4 + 3],
                    ]);
                    sum += (s as f32) / 2_147_483_648.0;
                }
                out.push(sum / (ch as f32));
            }
            out
        }
        (3, 32) => {
            let frame_bytes = 4 * ch;
            let mut out = Vec::with_capacity(data.len() / frame_bytes);
            for frame in data.chunks_exact(frame_bytes) {
                let mut sum = 0.0_f32;
                for c in 0..ch {
                    let s = f32::from_le_bytes([
                        frame[c * 4],
                        frame[c * 4 + 1],
                        frame[c * 4 + 2],
                        frame[c * 4 + 3],
                    ]);
                    sum += s;
                }
                out.push(sum / (ch as f32));
            }
            out
        }
        _ => {
            return Err(format!(
                "Unsupported WAV format (tag={format_tag}, bits={bits_per_sample}) in {}",
                path.display()
            ));
        }
    };

    Ok((samples, sample_rate))
}
