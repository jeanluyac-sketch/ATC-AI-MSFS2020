//! `--fetch`: official packages, checked against sizes and hashes fixed here, moved in place whole.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde_json::json;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::ffi::sha256;
use crate::speech::bpe_vocab;

struct Package {
    /// Folder inside the voice folder.
    name: &'static str,
    /// Release tag and file name; the archive's only top folder is `top`.
    tag: &'static str,
    top: &'static str,
    size: u64,
    sha256: &'static str,
    /// Folder of the files inside `top`, with a final slash, or empty.
    sub: &'static str,
    files: &'static [&'static str],
}

const STT_FILES: &[&str] = &[
    "encoder.int8.onnx",
    "decoder.int8.onnx",
    "joiner.int8.onnx",
    "tokens.txt",
];

const PACKAGES: [Package; 4] = [
    Package {
        name: "lib",
        tag: "v2.0.4",
        top: "sherpa-onnx-v2.0.4-win-x64-shared-MT-Release",
        size: 33_731_595,
        sha256: "111d4a471e049b65137bef589837f4fdcab4d4732cc4e4a7f2412f16063d41bc",
        sub: "lib/",
        files: &["sherpa-onnx-c-api.dll", "onnxruntime.dll"],
    },
    Package {
        name: "tts",
        tag: "tts-models",
        top: "sherpa-onnx-supertonic-tts-int8-2026-03-06",
        size: 84_692_981,
        sha256: "8c74359f63edd5045d47747f65331f0f6dbcbc91d7e898dd756d631295fe3259",
        sub: "",
        files: &[
            "duration_predictor.int8.onnx",
            "text_encoder.int8.onnx",
            "vector_estimator.int8.onnx",
            "vocoder.int8.onnx",
            "tts.json",
            "unicode_indexer.bin",
            "voice.bin",
            "LICENSE",
        ],
    },
    Package {
        name: "en",
        tag: "asr-models",
        top: "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8",
        size: 108_035_095,
        sha256: "f628312e9fdf8686374cb01a69425c41732529d540860311f16f37cbc32cfe9b",
        sub: "",
        files: STT_FILES,
    },
    Package {
        name: "pt",
        tag: "asr-models",
        top: "sherpa-onnx-nemo-transducer-stt_pt_fastconformer_hybrid_large_pc-int8",
        size: 106_541_116,
        sha256: "870714949ac14c5a81a14e9f87f3e5e1bc81b127e23daff40c935de690a91bd2",
        sub: "",
        files: STT_FILES,
    },
];

const CREDITS: &str = "\
Arquivos de voz baixados dos lançamentos oficiais de https://github.com/k2-fsa/sherpa-onnx
Uma pasta só existe aqui se o pacote foi instalado.

lib - sherpa-onnx 2.0.4
  Origem: https://github.com/k2-fsa/sherpa-onnx
  Licença: Apache-2.0. Inclui ONNX Runtime (Microsoft), licença MIT:
  https://github.com/microsoft/onnxruntime

tts - Supertonic 2, de Supertone Inc. (síntese de voz, inglês e português)
  Origem: https://huggingface.co/Supertone/supertonic-2
  Licença: OpenRAIL (modelo), MIT (código; arquivo tts/LICENSE)
  Convertido para int8 pelo projeto sherpa-onnx.

en - Parakeet TDT 110M, da NVIDIA (reconhecimento de fala, inglês)
  Origem: https://huggingface.co/nvidia/parakeet-tdt_ctc-110m
  Licença: CC BY 4.0, https://creativecommons.org/licenses/by/4.0/
  Convertido para ONNX int8 pelo projeto sherpa-onnx.

pt - STT PT FastConformer Hybrid Large PC, da NVIDIA (reconhecimento de fala, português)
  Origem: https://huggingface.co/nvidia/stt_pt_fastconformer_hybrid_large_pc
  Licença: CC BY-NC 4.0 (USO COMERCIAL PROIBIDO), https://creativecommons.org/licenses/by-nc/4.0/
  Convertido para ONNX int8 pelo projeto sherpa-onnx.
";

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `what`: `en`, `pt` or `all`. Library and synthesiser serve both languages.
pub fn run(dir: &Path, what: &str) -> Result<(), String> {
    if !["en", "pt", "all"].contains(&what) {
        return Err("--fetch takes en, pt or all".into());
    }
    let result = install_all(dir, what);
    report(match &result {
        Ok(()) => json!({"event": "done"}),
        Err(e) => json!({"event": "error", "message": e}),
    });
    result
}

fn install_all(dir: &Path, what: &str) -> Result<(), String> {
    let tmp = dir.join(".download");
    fs::create_dir_all(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    for p in &PACKAGES {
        if ["en", "pt"].contains(&p.name) && what != "all" && what != p.name {
            continue;
        }
        if is_installed(dir, p) {
            report(json!({"event": "installed", "package": p.name}));
            continue;
        }
        let archive = tmp.join(format!("{}.tar.bz2", p.name));
        // An archive left by an interrupted run is used if it is whole.
        if check(&archive, p).is_err() {
            download(&archive, p)?;
            check(&archive, p)?;
        }
        report(json!({"event": "extract", "package": p.name}));
        install(dir, &tmp, &archive, p)?;
        report(json!({"event": "installed", "package": p.name}));
    }
    fs::write(dir.join("CREDITOS.txt"), CREDITS).map_err(|e| e.to_string())?;
    // Leftovers only waste disk.
    let _ = fs::remove_dir_all(&tmp);
    Ok(())
}

/// The mark is written before the folder is moved in place, so it also proves the move finished.
fn is_installed(dir: &Path, p: &Package) -> bool {
    let dir = dir.join(p.name);
    fs::read_to_string(dir.join("sha256.txt")).is_ok_and(|s| s == p.sha256)
        && p.files.iter().all(|f| dir.join(f).is_file())
}

fn url(p: &Package) -> String {
    format!(
        "https://github.com/k2-fsa/sherpa-onnx/releases/download/{}/{}.tar.bz2",
        p.tag, p.top
    )
}

fn open(p: &Package) -> Result<ureq::Body, String> {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    let agent = ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .https_only(true)
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(60)))
            .build(),
    );
    let response = agent
        .get(url(p))
        .call()
        .map_err(|e| format!("download of {} failed: {e}", p.name))?;
    Ok(response.into_body())
}

fn download(to: &Path, p: &Package) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("download of {} failed: {e}", p.name);
    // One byte more than expected is enough for `check` to refuse it.
    let mut body = open(p)?.into_with_config().limit(p.size + 1).reader();
    let mut file = File::create(to).map_err(|e| fail(&e))?;
    let mut buf = vec![0; 256 * 1024];
    let (mut bytes, mut shown) = (0u64, None);
    loop {
        let n = body.read(&mut buf).map_err(|e| fail(&e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| fail(&e))?;
        bytes += n as u64;
        let percent = bytes * 100 / p.size;
        if shown != Some(percent) {
            shown = Some(percent);
            report(
                json!({"event": "download", "package": p.name, "bytes": bytes, "total": p.size}),
            );
        }
    }
    Ok(())
}

fn check(archive: &Path, p: &Package) -> Result<(), String> {
    let mut file = File::open(archive).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    if size != p.size || sha256(&mut file)? != p.sha256 {
        return Err(format!(
            "the downloaded package {} is not the expected one (size or SHA-256 differs)",
            p.name
        ));
    }
    Ok(())
}

fn install(dir: &Path, tmp: &Path, archive: &Path, p: &Package) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("installation of {} failed: {e}", p.name);
    let (out, ready) = (tmp.join("extract"), tmp.join("ready"));
    for d in [&out, &ready] {
        if d.exists() {
            fs::remove_dir_all(d).map_err(fail)?;
        }
        fs::create_dir_all(d).map_err(fail)?;
    }

    let root = std::env::var_os("SystemRoot").ok_or("SystemRoot is not set")?;
    let tar = Command::new(PathBuf::from(root).join(r"System32\tar.exe"))
        .current_dir(&out)
        .arg("-xf")
        .arg(Path::new("..").join(archive.file_name().unwrap_or_default()))
        .args(p.files.iter().map(|f| format!("*/{}{f}", p.sub)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(fail)?;
    if !tar.success() {
        return Err(format!("cannot extract package {}: {tar}", p.name));
    }
    let from = out.join(p.top).join(p.sub);
    for f in p.files {
        fs::rename(from.join(f), ready.join(f)).map_err(fail)?;
    }
    if p.files.contains(&"tokens.txt") {
        let tokens = fs::read_to_string(ready.join("tokens.txt")).map_err(fail)?;
        fs::write(ready.join("bpe.vocab"), bpe_vocab(&tokens)).map_err(fail)?;
    }
    fs::write(ready.join("sha256.txt"), p.sha256).map_err(fail)?;
    replace(&ready, &dir.join(p.name), &tmp.join("old")).map_err(fail)?;
    // Not needed any more; frees the disk before the next download.
    let _ = fs::remove_file(archive);
    Ok(())
}

/// Moves `new` to `place`, keeping what was there if the move fails.
fn replace(new: &Path, place: &Path, old: &Path) -> std::io::Result<()> {
    if old.exists() {
        fs::remove_dir_all(old)?;
    }
    let had = place.exists();
    if had {
        fs::rename(place, old)?;
    }
    fs::rename(new, place).inspect_err(|_| {
        if had {
            let _ = fs::rename(old, place);
        }
    })
}

fn report(line: serde_json::Value) {
    // Nobody listening is no reason to stop.
    let _ = writeln!(std::io::stdout(), "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("atc-voice-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_wrong_archive_is_refused() {
        let dir = temp("check");
        let file = dir.join("x");
        fs::write(&file, "abc").unwrap();
        let mut p = Package {
            size: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ..PACKAGES[0]
        };
        assert!(check(&file, &p).is_ok());
        fs::write(&file, "abd").unwrap();
        assert!(check(&file, &p).is_err());
        p.size = 4;
        assert!(check(&file, &p).is_err());
        assert!(check(&dir.join("absent"), &p).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_installation_keeps_the_old_one() {
        let dir = temp("replace");
        let (new, place, old) = (dir.join("new"), dir.join("place"), dir.join("old"));
        fs::create_dir(&place).unwrap();
        fs::write(place.join("f"), "1").unwrap();
        assert!(replace(&new, &place, &old).is_err());
        assert_eq!(fs::read_to_string(place.join("f")).unwrap(), "1");
        fs::create_dir(&new).unwrap();
        fs::write(new.join("f"), "2").unwrap();
        replace(&new, &place, &old).unwrap();
        assert_eq!(fs::read_to_string(place.join("f")).unwrap(), "2");

        // Not an archive: nothing appears in the voice folder.
        let archive = dir.join("bad.tar.bz2");
        fs::write(&archive, "junk").unwrap();
        assert!(install(&dir, &dir, &archive, &PACKAGES[2]).is_err());
        assert!(!dir.join("en").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    /// Reads only the first bytes of each package.
    #[test]
    #[ignore = "needs the internet"]
    fn official_addresses_answer_with_the_expected_size() {
        for p in &PACKAGES {
            let mut body = open(p).unwrap();
            assert_eq!(body.content_length(), Some(p.size), "{}", p.name);
            let mut head = [0; 3];
            body.as_reader().read_exact(&mut head).unwrap();
            assert_eq!(&head, b"BZh");
        }
    }
}
