//! Synthesizes the app's tones as WAV files (MicroSIP ships its own .wav
//! resources; generating them keeps this repository free of binary assets).

use std::f32::consts::PI;
use std::path::{Path, PathBuf};

const RATE: u32 = 16000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// Incoming call.
    Ringtone,
    /// Second incoming call while already in a call.
    CallWaiting,
    /// Ringback while the far end is alerting.
    Ringback,
    /// Remote party hung up.
    Hangup,
    MessageIn,
    MessageOut,
}

impl Sound {
    fn file_name(self) -> &'static str {
        match self {
            Sound::Ringtone => "ringtone.wav",
            Sound::CallWaiting => "callwaiting.wav",
            Sound::Ringback => "ringback.wav",
            Sound::Hangup => "hangup.wav",
            Sound::MessageIn => "message-in.wav",
            Sound::MessageOut => "message-out.wav",
        }
    }

    pub fn loops(self) -> bool {
        matches!(self, Sound::Ringtone | Sound::Ringback | Sound::CallWaiting)
    }

    fn samples(self) -> Vec<i16> {
        let mut s = Vec::new();
        match self {
            Sound::Ringtone => {
                // Two short melodic bursts, then silence: E5-G#5 arpeggio.
                for _ in 0..2 {
                    for f in [659.25, 830.61, 987.77, 830.61] {
                        tone(&mut s, &[f], 0.09, 0.45);
                    }
                    silence(&mut s, 0.12);
                }
                silence(&mut s, 2.0);
            }
            Sound::CallWaiting => {
                tone(&mut s, &[440.0], 0.2, 0.3);
                silence(&mut s, 0.2);
                tone(&mut s, &[440.0], 0.2, 0.3);
                silence(&mut s, 3.0);
            }
            Sound::Ringback => {
                // ETSI: 425 Hz, 1 s on, 4 s off.
                tone(&mut s, &[425.0], 1.0, 0.25);
                silence(&mut s, 4.0);
            }
            Sound::Hangup => {
                for _ in 0..3 {
                    tone(&mut s, &[425.0], 0.2, 0.3);
                    silence(&mut s, 0.2);
                }
            }
            Sound::MessageIn => {
                tone(&mut s, &[880.0], 0.08, 0.35);
                tone(&mut s, &[1318.5], 0.14, 0.35);
            }
            Sound::MessageOut => {
                tone(&mut s, &[1318.5], 0.06, 0.25);
                tone(&mut s, &[880.0], 0.08, 0.25);
            }
        }
        s
    }
}

fn tone(out: &mut Vec<i16>, freqs: &[f32], secs: f32, amp: f32) {
    let n = (secs * RATE as f32) as usize;
    let fade = (0.008 * RATE as f32) as usize;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let v: f32 = freqs.iter().map(|f| (2.0 * PI * f * t).sin()).sum::<f32>() / freqs.len() as f32;
        let env = (i.min(n - i) as f32 / fade as f32).min(1.0);
        out.push((v * amp * env * i16::MAX as f32) as i16);
    }
}

fn silence(out: &mut Vec<i16>, secs: f32) {
    out.extend(std::iter::repeat_n(0, (secs * RATE as f32) as usize));
}

fn wav_bytes(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&1u16.to_le_bytes()); // mono
    b.extend_from_slice(&RATE.to_le_bytes());
    b.extend_from_slice(&(RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b
}

/// Writes the sound into `dir` if it is not there yet and returns its path.
pub fn ensure(dir: &Path, sound: Sound) -> PathBuf {
    let path = dir.join("sounds").join(sound.file_name());
    if !path.exists() {
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let _ = std::fs::write(&path, wav_bytes(&sound.samples()));
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header() {
        let b = wav_bytes(&[0, 1, 2]);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(b.len(), 44 + 6);
        assert!(!Sound::Ringtone.samples().is_empty());
    }
}
