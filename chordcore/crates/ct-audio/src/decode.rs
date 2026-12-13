//! File decoding into mono `f32` PCM.
//!
//! Everything the CLI can open goes through Symphonia: mp3, aac, flac, wav,
//! ogg/vorbis and mp4 containers. The output is mono at the file's own rate;
//! [`AudioFile::canonical`] performs the rate conversion the engine needs.

use ct_cqt::RationalResampler;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Errors raised while turning a file into PCM.
#[derive(Debug)]
pub enum AudioError {
    /// The file could not be opened or read.
    Io(String),
    /// The container or codec is not supported, or the stream is malformed.
    Format(String),
    /// The file decoded to nothing usable.
    Empty,
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioError::Io(msg) => write!(f, "{msg}"),
            AudioError::Format(msg) => write!(f, "{msg}"),
            AudioError::Empty => write!(f, "the file contains no audio samples"),
        }
    }
}

impl std::error::Error for AudioError {}

type Result<T> = std::result::Result<T, AudioError>;

/// What the decoder found in the file.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioInfo {
    /// Sample rate of the decoded PCM, before rate conversion.
    pub sample_rate: u32,
    /// Channel count of the source stream.
    pub channels: usize,
    /// Mono frames decoded.
    pub frames: usize,
}

impl AudioInfo {
    /// Duration in seconds at the source rate.
    pub fn duration_seconds(&self) -> f64 {
        if self.sample_rate == 0 {
            0.0
        } else {
            self.frames as f64 / self.sample_rate as f64
        }
    }
}

/// Mono PCM at the source rate plus a description of the source.
#[derive(Debug, Clone)]
pub struct AudioFile {
    pub samples: Vec<f32>,
    pub info: AudioInfo,
}

impl AudioFile {
    /// Resample to the engine's canonical 22050 Hz.
    pub fn canonical(&self) -> Vec<f32> {
        let rate = self.info.sample_rate;
        if rate == ct_cqt::SAMPLE_RATE {
            return self.samples.clone();
        }
        RationalResampler::new(rate, ct_cqt::SAMPLE_RATE).process(&self.samples)
    }
}

/// Decode `path` to mono `f32` PCM at its own sample rate.
pub fn decode_file(path: impl AsRef<Path>) -> Result<AudioFile> {
    let path = path.as_ref();
    let file = std::fs::File::open(path)
        .map_err(|e| AudioError::Io(format!("{}: {e}", path.display())))?;

    let stream = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            stream,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| AudioError::Format(format!("{}: {e}", path.display())))?;

    let mut format = probed.format;

    let track = format
        .default_track()
        .ok_or_else(|| AudioError::Format(format!("{}: no audio track", path.display())))?;
    let track_id = track.id;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(0);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| AudioError::Format(format!("{}: {e}", path.display())))?;

    let mut mono: Vec<f32> = Vec::new();
    let mut channels = 0usize;
    let mut buffer: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            // End of stream.
            Err(SymphoniaError::IoError(e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            // A stream that asks to be reset cannot be resumed here.
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(AudioError::Format(format!("{}: {e}", path.display()))),
        };

        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // Damaged frames are skipped rather than failing the whole file.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(e) => return Err(AudioError::Format(format!("{}: {e}", path.display()))),
        };

        let spec = *decoded.spec();
        if sample_rate == 0 {
            sample_rate = spec.rate;
        }
        channels = spec.channels.count();
        if channels == 0 {
            continue;
        }

        let frames = decoded.capacity() as u64;
        let sample_buffer = buffer.get_or_insert_with(|| SampleBuffer::<f32>::new(frames, spec));
        sample_buffer.copy_interleaved_ref(decoded);

        let interleaved = sample_buffer.samples();
        mono.reserve(interleaved.len() / channels);
        for frame in interleaved.chunks_exact(channels) {
            let sum: f32 = frame.iter().sum();
            mono.push(sum / channels as f32);
        }
    }

    if mono.is_empty() {
        return Err(AudioError::Empty);
    }

    Ok(AudioFile {
        info: AudioInfo {
            sample_rate,
            channels,
            frames: mono.len(),
        },
        samples: mono,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Write a 16-bit PCM WAV with the given interleaved samples.
    fn write_wav(path: &Path, rate: u32, channels: u16, frames: &[i16]) {
        let data_len = (frames.len() * 2) as u32;
        let byte_rate = rate * channels as u32 * 2;
        let block_align = channels * 2;

        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVE");
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes()); // PCM
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&byte_rate.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for sample in frames {
            out.extend_from_slice(&sample.to_le_bytes());
        }

        let mut file = std::fs::File::create(path).unwrap();
        file.write_all(&out).unwrap();
    }

    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("ct-audio-{name}-{}.wav", std::process::id()))
    }

    #[test]
    fn decodes_a_stereo_wav_to_mono() {
        let path = temp_path("stereo");
        let rate = 44_100u32;
        let frames: Vec<i16> = (0..rate as usize)
            .flat_map(|i| {
                let value = (0.5 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin()
                    * i16::MAX as f32) as i16;
                [value, value]
            })
            .collect();
        write_wav(&path, rate, 2, &frames);

        let file = decode_file(&path).expect("wav decodes");
        let _ = std::fs::remove_file(&path);

        assert_eq!(file.info.sample_rate, rate);
        assert_eq!(file.info.channels, 2);
        assert_eq!(file.info.frames, rate as usize);
        assert!((file.info.duration_seconds() - 1.0).abs() < 1e-9);

        let canonical = file.canonical();
        assert_eq!(canonical.len(), (rate / 2) as usize);
        assert!(!crate::is_silent(&canonical));
    }

    #[test]
    fn canonical_is_a_passthrough_at_the_target_rate() {
        let path = temp_path("native");
        let rate = ct_cqt::SAMPLE_RATE;
        let frames: Vec<i16> = (0..rate as usize / 4)
            .map(|i| ((i as f32 * 0.01).sin() * 8000.0) as i16)
            .collect();
        write_wav(&path, rate, 1, &frames);

        let file = decode_file(&path).expect("wav decodes");
        let _ = std::fs::remove_file(&path);

        assert_eq!(file.info.sample_rate, rate);
        assert_eq!(file.canonical(), file.samples);
    }

    #[test]
    fn a_missing_file_is_an_io_error() {
        let err = decode_file("definitely-not-a-real-file.wav").unwrap_err();
        assert!(matches!(err, AudioError::Io(_)), "{err}");
    }
}
