//! The user's API key, in the Windows Credential Manager only: never in a file, log or message.
#![allow(unsafe_code)]

use std::fmt;
use std::hint::black_box;

use atc_contracts::ui::ApiKey;
use windows::Win32::Foundation::ERROR_NOT_FOUND;
use windows::Win32::Security::Credentials::{
    CRED_MAX_CREDENTIAL_BLOB_SIZE, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW,
    CredDeleteW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{HSTRING, PWSTR};

const TARGET: &str = "ATC-AI/anthropic";

/// A key in memory: hidden from `Debug` and erased when dropped.
pub struct Secret(Vec<u8>);

impl Secret {
    /// Refuses what cannot go in an HTTP header.
    pub fn new(key: ApiKey) -> Result<Self, String> {
        let raw = Secret(key.0.into_bytes());
        let key = raw.0.trim_ascii();
        if key.is_empty() {
            return Err("A chave está vazia.".into());
        }
        if key.len() > CRED_MAX_CREDENTIAL_BLOB_SIZE as usize
            || !key.iter().all(u8::is_ascii_graphic)
        {
            return Err("A chave tem caracteres ou tamanho inválidos.".into());
        }
        Ok(Secret(key.to_vec()))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        erase(&mut self.0);
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(***)")
    }
}

fn erase(bytes: &mut [u8]) {
    bytes.fill(0);
    // Keeps the compiler from dropping a write nobody reads.
    black_box(bytes);
}

pub fn save(key: ApiKey) -> Result<(), String> {
    save_at(TARGET, &Secret::new(key)?)
}

/// `None` when no key was saved.
pub fn load() -> Result<Option<Secret>, String> {
    load_at(TARGET)
}

/// Fine when there is nothing to delete.
pub fn clear() -> Result<(), String> {
    clear_at(TARGET)
}

fn save_at(target: &str, key: &Secret) -> Result<(), String> {
    let (target, user) = (HSTRING::from(target), HSTRING::from("ATC-AI"));
    let credential = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_ptr().cast_mut()),
        UserName: PWSTR(user.as_ptr().cast_mut()),
        CredentialBlobSize: key.0.len() as u32,
        CredentialBlob: key.0.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: Windows only reads the structure and the buffers, which live through the call.
    unsafe { CredWriteW(&credential, 0) }
        .map_err(|e| format!("O Windows não guardou a chave: {}", e.message()))
}

fn load_at(target: &str) -> Result<Option<Secret>, String> {
    let mut found: *mut CREDENTIALW = std::ptr::null_mut();
    // SAFETY: `found` receives a block owned by Windows, released below by `CredFree`.
    let read = unsafe { CredReadW(&HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut found) };
    match read {
        Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
        Err(e) => return Err(format!("O Windows não leu a chave: {}", e.message())),
        Ok(()) => {}
    }
    // SAFETY: after success `found` points to a valid credential whose blob has the given size (null
    // when empty); it is ours to write until `CredFree`, and is not used afterwards.
    let secret = unsafe {
        let (blob, size) = (
            (*found).CredentialBlob,
            (*found).CredentialBlobSize as usize,
        );
        let secret = (!blob.is_null()).then(|| {
            let blob = std::slice::from_raw_parts_mut(blob, size);
            let copy = Secret(blob.to_vec());
            erase(blob);
            copy
        });
        CredFree(found.cast());
        secret
    };
    // Someone may have edited it by hand.
    Ok(secret.filter(|s| !s.0.is_empty() && s.0.iter().all(u8::is_ascii_graphic)))
}

fn clear_at(target: &str) -> Result<(), String> {
    // SAFETY: Windows only reads the target name, which lives through the call.
    match unsafe { CredDeleteW(&HSTRING::from(target), CRED_TYPE_GENERIC, None) } {
        Err(e) if e.code() != ERROR_NOT_FOUND.to_hresult() => {
            Err(format!("O Windows não apagou a chave: {}", e.message()))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secret(s: &str) -> Result<Secret, String> {
        Secret::new(ApiKey(s.into()))
    }

    /// Deletes the test credential even when the test fails.
    struct Cleanup(String);

    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = clear_at(&self.0);
        }
    }

    #[test]
    fn saves_replaces_loads_and_deletes() {
        let target = Cleanup(format!("ATC-AI/test-{}", std::process::id()));
        assert!(load_at(&target.0).unwrap().is_none());
        for key in ["canary-1", "canary-22"] {
            save_at(&target.0, &secret(key).unwrap()).unwrap();
            let loaded = load_at(&target.0).unwrap().unwrap();
            assert_eq!(loaded.as_bytes(), key.as_bytes());
        }
        clear_at(&target.0).unwrap();
        assert!(load_at(&target.0).unwrap().is_none());
        clear_at(&target.0).unwrap();
    }

    #[test]
    fn refuses_bad_keys_without_repeating_them() {
        assert_eq!(secret("  canary\r\n").unwrap().as_bytes(), b"canary");
        for bad in ["", " \n", "canary\r\nx-other: 1", "canaryç"] {
            assert!(!secret(bad).unwrap_err().contains("canary"));
        }
        assert!(secret(&"k".repeat(5000)).is_err());
        assert_eq!(format!("{:?}", secret("canary").unwrap()), "Secret(***)");
    }
}
