//! Frames exchanged with `atc-voice.exe`: u32 LE JSON size, u32 LE binary size, JSON, binary.

use std::io::{self, ErrorKind, Read, Write};

use serde::{Deserialize, Serialize, Serializer, de::DeserializeOwned, ser::Error};

use crate::atc::Lang;

pub const MAX_JSON: usize = 64 * 1024;
pub const MAX_BINARY: usize = 32 * 1024 * 1024;

/// `Transcribe` carries PCM i16 mono 16 kHz in the binary part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VoiceRequest {
    Load {
        stt: Option<Lang>,
        tts: Option<Lang>,
    },
    Transcribe {
        id: u64,
        lang: Lang,
        hints: Vec<String>,
    },
    Speak {
        id: u64,
        lang: Lang,
        voice: u32,
        #[serde(serialize_with = "finite")]
        speed: f32,
        text: String,
    },
    Quit,
}

/// `Audio` carries PCM i16 mono at `rate` in the binary part.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum VoiceReply {
    Ready {
        stt: Option<Lang>,
        tts: Option<Lang>,
    },
    Transcript {
        id: u64,
        text: String,
        ms: u32,
    },
    Audio {
        id: u64,
        rate: u32,
        ms: u32,
    },
    Error {
        id: Option<u64>,
        message: String,
    },
}

/// JSON has no NaN or infinity: serde_json would write `null`, which the other side cannot read.
fn finite<S: Serializer>(v: &f32, s: S) -> Result<S::Ok, S::Error> {
    if v.is_finite() {
        s.serialize_f32(*v)
    } else {
        Err(S::Error::custom("non-finite number"))
    }
}

/// Writes and flushes one frame; an oversized one is refused before any byte goes out.
pub fn write_frame(w: &mut impl Write, msg: &impl Serialize, binary: &[u8]) -> io::Result<()> {
    let json = serde_json::to_vec(msg)?;
    check(json.len(), binary.len(), ErrorKind::InvalidInput)?;
    w.write_all(&(json.len() as u32).to_le_bytes())?;
    w.write_all(&(binary.len() as u32).to_le_bytes())?;
    w.write_all(&json)?;
    w.write_all(binary)?;
    w.flush()
}

/// Reads one frame; `None` when the stream ends between frames.
pub fn read_frame<T: DeserializeOwned>(r: &mut impl Read) -> io::Result<Option<(T, Vec<u8>)>> {
    let mut head = [0u8; 8];
    loop {
        match r.read(&mut head[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    r.read_exact(&mut head[1..])?;
    let [a, b, c, d, e, f, g, h] = head;
    let json_len = u32::from_le_bytes([a, b, c, d]) as usize;
    let binary_len = u32::from_le_bytes([e, f, g, h]) as usize;
    check(json_len, binary_len, ErrorKind::InvalidData)?;
    let mut json = vec![0; json_len];
    r.read_exact(&mut json)?;
    let mut binary = vec![0; binary_len];
    r.read_exact(&mut binary)?;
    Ok(Some((serde_json::from_slice(&json)?, binary)))
}

fn check(json: usize, binary: usize, kind: ErrorKind) -> io::Result<()> {
    if json > MAX_JSON || binary > MAX_BINARY {
        return Err(io::Error::new(
            kind,
            format!("voice frame too large: {json} + {binary} bytes"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speak(text: String) -> VoiceRequest {
        VoiceRequest::Speak {
            id: 7,
            lang: Lang::Pt,
            voice: 3,
            speed: 1.0,
            text,
        }
    }

    #[test]
    fn round_trip_then_end_of_stream() {
        let mut buf = Vec::new();
        write_frame(&mut buf, &speak("táxi".into()), &[1, 2, 3]).unwrap();
        write_frame(&mut buf, &VoiceRequest::Quit, &[]).unwrap();
        let mut r = &buf[..];
        assert_eq!(
            read_frame(&mut r).unwrap(),
            Some((speak("táxi".into()), vec![1, 2, 3]))
        );
        assert_eq!(
            read_frame(&mut r).unwrap(),
            Some((VoiceRequest::Quit, vec![]))
        );
        assert_eq!(read_frame::<VoiceRequest>(&mut r).unwrap(), None);
    }

    #[test]
    fn truncated_anywhere_is_an_error() {
        let mut buf = Vec::new();
        write_frame(&mut buf, &VoiceRequest::Quit, &[9; 4]).unwrap();
        for n in 1..buf.len() {
            let err = read_frame::<VoiceRequest>(&mut &buf[..n]).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::UnexpectedEof, "cut at {n}");
        }
    }

    #[test]
    fn too_large_is_refused_both_ways() {
        let mut out = Vec::new();
        assert!(write_frame(&mut out, &speak("x".repeat(MAX_JSON)), &[]).is_err());
        assert!(write_frame(&mut out, &VoiceRequest::Quit, &vec![0; MAX_BINARY + 1]).is_err());
        assert!(out.is_empty());

        for (json, binary) in [(MAX_JSON + 1, 0), (2, MAX_BINARY + 1)] {
            let mut head = (json as u32).to_le_bytes().to_vec();
            head.extend((binary as u32).to_le_bytes());
            let err = read_frame::<VoiceRequest>(&mut &head[..]).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::InvalidData);
        }
    }
}
