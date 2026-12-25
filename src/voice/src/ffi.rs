//! Everything `unsafe`: the sherpa-onnx 2.0.4 C API and three Windows calls.

use std::ffi::{CStr, CString, c_char, c_void};
use std::io::Read;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::rc::Rc;

use libloading::os::windows::{
    LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, Library,
};
use windows::Win32::Security::Cryptography::{
    BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALG_HANDLE, BCryptCreateHash, BCryptDestroyHash,
    BCryptFinishHash, BCryptHashData,
};
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::SystemInformation::{
    GetLogicalProcessorInformation, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
};
use windows::Win32::System::Threading::GetCurrentProcess;

type Str = *const c_char;

// `_unused_*` fields stand for parts of the C structures this program leaves zeroed; the layout
// tests hold offsets printed by a C compiler from the 2.0.4 header.

#[repr(C)]
struct RecognizerConfig {
    sample_rate: i32,
    feature_dim: i32,
    encoder: Str,
    decoder: Str,
    joiner: Str,
    _unused_models: [usize; 9],
    tokens: Str,
    num_threads: i32,
    debug: i32,
    provider: Str,
    model_type: Str,
    modeling_unit: Str,
    bpe_vocab: Str,
    _unused_more_models: [usize; 47],
    _unused_lm: [usize; 2],
    decoding_method: Str,
    max_active_paths: i32,
    hotwords_file: Str,
    hotwords_score: f32,
    _unused_rules: [usize; 8],
}

#[repr(C)]
struct TtsConfig {
    _unused_vits: [usize; 7],
    num_threads: i32,
    debug: i32,
    provider: Str,
    _unused_models: [usize; 37],
    duration_predictor: Str,
    text_encoder: Str,
    vector_estimator: Str,
    vocoder: Str,
    tts_json: Str,
    unicode_indexer: Str,
    voice_style: Str,
    rule_fsts: Str,
    max_num_sentences: i32,
    rule_fars: Str,
    silence_scale: f32,
}

#[repr(C)]
struct GenerationConfig {
    silence_scale: f32,
    speed: f32,
    sid: i32,
    _unused_reference: [usize; 3],
    num_steps: i32,
    extra: Str,
    _unused_phonemes: [usize; 6],
}

#[repr(C)]
struct GeneratedAudio {
    samples: *const f32,
    n: i32,
    sample_rate: i32,
}

/// Only the first field of the C structure is read, always through a pointer the library returned.
#[repr(C)]
struct RecognizerResult {
    text: Str,
}

macro_rules! api {
    ($($field:ident = $symbol:literal: fn($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        struct Api {
            $($field: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)*
            // Last: dropped after nothing can call it any more.
            _sherpa: Library,
            _onnx: Library,
        }

        impl Api {
            fn load(dir: &Path) -> Result<Api, String> {
                let open = |name: &str| {
                    let path = dir.join(name);
                    let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
                    // SAFETY: full path inside the voice folder; these DLLs have no special
                    // requirement on the thread that loads them.
                    unsafe { Library::load_with_flags(&path, flags) }
                        .map_err(|e| format!("cannot load {name} from the voice folder: {e}"))
                };
                // First, so that Windows' own onnxruntime.dll is never picked.
                let onnx = open("onnxruntime.dll")?;
                let sherpa = open("sherpa-onnx-c-api.dll")?;
                // SAFETY: signatures copied from the 2.0.4 header; the libraries live in `Api`.
                unsafe {
                    Ok(Api {
                        $($field: *sherpa
                            .get(concat!("SherpaOnnx", $symbol, "\0").as_bytes())
                            .map_err(|e| format!("voice library lacks {}: {e}", $symbol))?,)*
                        _sherpa: sherpa,
                        _onnx: onnx,
                    })
                }
            }
        }
    };
}

type Handle = *const c_void;

api! {
    version = "GetVersionStr": fn() -> Str;
    recognizer_new = "CreateOfflineRecognizer": fn(*const RecognizerConfig) -> Handle;
    recognizer_free = "DestroyOfflineRecognizer": fn(Handle);
    stream_new = "CreateOfflineStream": fn(Handle) -> Handle;
    stream_new_hot = "CreateOfflineStreamWithHotwords": fn(Handle, Str) -> Handle;
    stream_free = "DestroyOfflineStream": fn(Handle);
    accept = "AcceptWaveformOffline": fn(Handle, i32, *const f32, i32);
    decode = "DecodeOfflineStream": fn(Handle, Handle);
    result = "GetOfflineStreamResult": fn(Handle) -> *const RecognizerResult;
    result_free = "DestroyOfflineRecognizerResult": fn(*const RecognizerResult);
    tts_new = "CreateOfflineTts": fn(*const TtsConfig) -> Handle;
    tts_free = "DestroyOfflineTts": fn(Handle);
    tts_voices = "OfflineTtsNumSpeakers": fn(Handle) -> i32;
    generate = "OfflineTtsGenerateWithConfig":
        fn(Handle, Str, *const GenerationConfig, *const c_void, *mut c_void) -> *const GeneratedAudio;
    audio_free = "DestroyOfflineTtsGeneratedAudio": fn(*const GeneratedAudio);
}

/// The structures above are only right for this version.
const VERSION: &str = "2.0.4";

#[derive(Clone)]
pub struct Sherpa(Rc<Api>);

impl Sherpa {
    /// `dir` must be absolute.
    pub fn load(dir: &Path) -> Result<Sherpa, String> {
        let api = Api::load(dir)?;
        // SAFETY: returns a static string.
        let version = unsafe { text((api.version)()) };
        if version != VERSION {
            return Err(format!("voice library is {version}, expected {VERSION}"));
        }
        Ok(Sherpa(Rc::new(api)))
    }

    /// Paths are relative to the current folder and ASCII: the library does not open others reliably.
    pub fn recognizer(&self, dir: &str, threads: i32) -> Result<Recognizer, String> {
        let file = |name: &str| cstr(&format!("{dir}/{name}"));
        let (encoder, decoder, joiner) = (
            file("encoder.int8.onnx")?,
            file("decoder.int8.onnx")?,
            file("joiner.int8.onnx")?,
        );
        let (tokens, vocab) = (file("tokens.txt")?, file("bpe.vocab")?);
        let config = RecognizerConfig {
            sample_rate: 16_000,
            feature_dim: 80,
            encoder: encoder.as_ptr(),
            decoder: decoder.as_ptr(),
            joiner: joiner.as_ptr(),
            _unused_models: [0; 9],
            tokens: tokens.as_ptr(),
            num_threads: threads,
            debug: 0,
            provider: c"cpu".as_ptr(),
            model_type: c"nemo_transducer".as_ptr(),
            modeling_unit: c"bpe".as_ptr(),
            bpe_vocab: vocab.as_ptr(),
            _unused_more_models: [0; 47],
            _unused_lm: [0; 2],
            decoding_method: c"modified_beam_search".as_ptr(),
            max_active_paths: 4,
            hotwords_file: null(),
            hotwords_score: 1.5,
            _unused_rules: [0; 8],
        };
        // SAFETY: every pointer in `config` outlives the call; the library copies what it keeps.
        let ptr = unsafe { (self.0.recognizer_new)(&config) };
        if ptr.is_null() {
            return Err(format!("cannot open the speech recognition model {dir}"));
        }
        Ok(Recognizer {
            api: self.0.clone(),
            ptr,
        })
    }

    pub fn tts(&self, dir: &str, threads: i32) -> Result<Tts, String> {
        let file = |name: &str| cstr(&format!("{dir}/{name}"));
        let (duration, encoder, estimator, vocoder) = (
            file("duration_predictor.int8.onnx")?,
            file("text_encoder.int8.onnx")?,
            file("vector_estimator.int8.onnx")?,
            file("vocoder.int8.onnx")?,
        );
        let (json, indexer, style) = (
            file("tts.json")?,
            file("unicode_indexer.bin")?,
            file("voice.bin")?,
        );
        let config = TtsConfig {
            _unused_vits: [0; 7],
            num_threads: threads,
            debug: 0,
            provider: c"cpu".as_ptr(),
            _unused_models: [0; 37],
            duration_predictor: duration.as_ptr(),
            text_encoder: encoder.as_ptr(),
            vector_estimator: estimator.as_ptr(),
            vocoder: vocoder.as_ptr(),
            tts_json: json.as_ptr(),
            unicode_indexer: indexer.as_ptr(),
            voice_style: style.as_ptr(),
            rule_fsts: null(),
            max_num_sentences: 1,
            rule_fars: null(),
            silence_scale: 0.2,
        };
        // SAFETY: as in `recognizer`.
        let ptr = unsafe { (self.0.tts_new)(&config) };
        if ptr.is_null() {
            return Err(format!("cannot open the speech synthesis model {dir}"));
        }
        Ok(Tts {
            api: self.0.clone(),
            ptr,
        })
    }
}

pub struct Recognizer {
    api: Rc<Api>,
    ptr: Handle,
}

impl Recognizer {
    /// `hotwords`: phrases separated by `/`; empty for none.
    pub fn transcribe(&self, rate: i32, pcm: &[f32], hotwords: &str) -> Result<String, String> {
        let hotwords = cstr(hotwords)?;
        let n = i32::try_from(pcm.len()).map_err(|_| "audio too long")?;
        let api = &*self.api;
        // SAFETY: `self.ptr` is live; the stream and the result are used and freed only here, and
        // the text is copied before its owner is freed.
        unsafe {
            let stream = if hotwords.is_empty() {
                (api.stream_new)(self.ptr)
            } else {
                (api.stream_new_hot)(self.ptr, hotwords.as_ptr())
            };
            if stream.is_null() {
                return Err("cannot start speech recognition".into());
            }
            (api.accept)(stream, rate, pcm.as_ptr(), n);
            (api.decode)(self.ptr, stream);
            let result = (api.result)(stream);
            let out = if result.is_null() {
                Err("speech recognition gave no result".into())
            } else {
                let out = text((*result).text);
                (api.result_free)(result);
                Ok(out)
            };
            (api.stream_free)(stream);
            out
        }
    }
}

impl Drop for Recognizer {
    fn drop(&mut self) {
        // SAFETY: created by `recognizer_new`, freed once.
        unsafe { (self.api.recognizer_free)(self.ptr) }
    }
}

pub struct Tts {
    api: Rc<Api>,
    ptr: Handle,
}

impl Tts {
    pub fn voices(&self) -> u32 {
        // SAFETY: `self.ptr` is live.
        unsafe { (self.api.tts_voices)(self.ptr) }.max(0) as u32
    }

    /// Returns samples in -1..1 and their rate.
    pub fn speak(
        &self,
        words: &str,
        voice: i32,
        speed: f32,
        steps: i32,
        extra: &str,
    ) -> Result<(Vec<f32>, u32), String> {
        let (words, extra) = (cstr(words)?, cstr(extra)?);
        let config = GenerationConfig {
            silence_scale: 0.2,
            speed,
            sid: voice,
            _unused_reference: [0; 3],
            num_steps: steps,
            extra: extra.as_ptr(),
            _unused_phonemes: [0; 6],
        };
        // SAFETY: inputs outlive the call; no callback; the samples are copied before being freed.
        unsafe {
            let audio = (self.api.generate)(self.ptr, words.as_ptr(), &config, null(), null_mut());
            if audio.is_null() {
                return Err("speech synthesis failed".into());
            }
            let (samples, n, rate) = ((*audio).samples, (*audio).n, (*audio).sample_rate);
            let out = if samples.is_null() || n <= 0 || rate <= 0 {
                Err("speech synthesis gave no audio".into())
            } else {
                Ok((
                    std::slice::from_raw_parts(samples, n as usize).to_vec(),
                    rate as u32,
                ))
            };
            (self.api.audio_free)(audio);
            out
        }
    }
}

impl Drop for Tts {
    fn drop(&mut self) {
        // SAFETY: created by `tts_new`, freed once.
        unsafe { (self.api.tts_free)(self.ptr) }
    }
}

fn cstr(s: &str) -> Result<CString, String> {
    CString::new(s).map_err(|_| "text contains a zero byte".into())
}

/// # Safety
/// `p` is null or points to a zero-terminated string.
unsafe fn text(p: Str) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: promised by the caller.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Private memory of this process, in MB.
pub fn memory_mb() -> usize {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let p = (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>();
    // SAFETY: Windows accepts the extended structure, told apart by its size. On failure `m` stays 0.
    let _ = unsafe { GetProcessMemoryInfo(GetCurrentProcess(), p, size) };
    m.PrivateUsage >> 20
}

/// Half of the physical cores, 1 to 4.
pub fn threads() -> i32 {
    const ONE: usize = size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
    let mut all = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); 1024];
    let mut bytes = (all.len() * ONE) as u32;
    // SAFETY: `bytes` is the real size of the buffer.
    let read = unsafe { GetLogicalProcessorInformation(Some(all.as_mut_ptr()), &mut bytes) };
    all.truncate(if read.is_ok() {
        bytes as usize / ONE
    } else {
        0
    });
    let cores = all
        .iter()
        .filter(|p| p.Relationship == RelationProcessorCore)
        .count();
    (cores / 2).clamp(1, 4) as i32
}

/// SHA-256 of everything in `r`, in lowercase hexadecimal.
pub fn sha256(r: &mut impl Read) -> Result<String, String> {
    struct Hash(BCRYPT_HASH_HANDLE);
    impl Drop for Hash {
        fn drop(&mut self) {
            // SAFETY: created below, destroyed once.
            let _ = unsafe { BCryptDestroyHash(self.0) };
        }
    }
    let err = |e: windows::core::Error| format!("SHA-256: {e}");
    let mut h = Hash(BCRYPT_HASH_HANDLE::default());
    // SAFETY: the algorithm pseudo-handle is always valid; Windows allocates the hash object.
    unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h.0, None, None, 0) }
        .ok()
        .map_err(err)?;
    let mut buf = vec![0; 64 * 1024];
    loop {
        let n = r.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        // SAFETY: live handle, valid slice.
        unsafe { BCryptHashData(h.0, &buf[..n], 0) }
            .ok()
            .map_err(err)?;
    }
    let mut out = [0u8; 32];
    // SAFETY: 32 bytes is the size of a SHA-256.
    unsafe { BCryptFinishHash(h.0, &mut out, 0) }
        .ok()
        .map_err(err)?;
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use super::*;

    #[test]
    fn layout_matches_the_c_header() {
        assert_eq!(size_of::<RecognizerConfig>(), 640);
        assert_eq!(offset_of!(RecognizerConfig, encoder), 8);
        assert_eq!(offset_of!(RecognizerConfig, tokens), 104);
        assert_eq!(offset_of!(RecognizerConfig, num_threads), 112);
        assert_eq!(offset_of!(RecognizerConfig, provider), 120);
        assert_eq!(offset_of!(RecognizerConfig, model_type), 128);
        assert_eq!(offset_of!(RecognizerConfig, bpe_vocab), 144);
        assert_eq!(offset_of!(RecognizerConfig, _unused_lm), 528);
        assert_eq!(offset_of!(RecognizerConfig, decoding_method), 544);
        assert_eq!(offset_of!(RecognizerConfig, max_active_paths), 552);
        assert_eq!(offset_of!(RecognizerConfig, hotwords_file), 560);
        assert_eq!(offset_of!(RecognizerConfig, hotwords_score), 568);
        assert_eq!(offset_of!(RecognizerConfig, _unused_rules), 576);

        assert_eq!(size_of::<TtsConfig>(), 456);
        assert_eq!(offset_of!(TtsConfig, num_threads), 56);
        assert_eq!(offset_of!(TtsConfig, provider), 64);
        assert_eq!(offset_of!(TtsConfig, _unused_models), 72);
        assert_eq!(offset_of!(TtsConfig, duration_predictor), 368);
        assert_eq!(offset_of!(TtsConfig, rule_fsts), 424);
        assert_eq!(offset_of!(TtsConfig, max_num_sentences), 432);
        assert_eq!(offset_of!(TtsConfig, silence_scale), 448);

        assert_eq!(size_of::<GenerationConfig>(), 104);
        assert_eq!(offset_of!(GenerationConfig, sid), 8);
        assert_eq!(offset_of!(GenerationConfig, _unused_reference), 16);
        assert_eq!(offset_of!(GenerationConfig, num_steps), 40);
        assert_eq!(offset_of!(GenerationConfig, extra), 48);
        assert_eq!(offset_of!(GenerationConfig, _unused_phonemes), 56);
        assert_eq!(size_of::<GeneratedAudio>(), 16);
        assert_eq!(offset_of!(GeneratedAudio, sample_rate), 12);
    }

    #[test]
    fn windows_calls_work() {
        assert_eq!(
            sha256(&mut &b"abc"[..]).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert!(memory_mb() > 0);
        assert!((1..=4).contains(&threads()));
    }
}
