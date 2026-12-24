//! Memory used by this process and by the voice process.
#![allow(unsafe_code)]

use std::os::windows::io::{FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub private_bytes: u64,
    pub working_set_bytes: u64,
}

pub fn own() -> Result<Usage, String> {
    // SAFETY: returns a constant that means "this process" and needs no closing.
    measure(unsafe { GetCurrentProcess() })
}

pub fn of(pid: u32) -> Result<Usage, String> {
    // SAFETY: the new handle has a single owner, which closes it after the measurement.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map_err(message)?;
        let _close = OwnedHandle::from_raw_handle(handle.0);
        measure(handle)
    }
}

fn message(e: windows::core::Error) -> String {
    format!("Não foi possível medir a memória: {}", e.message())
}

fn measure(process: HANDLE) -> Result<Usage, String> {
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    // SAFETY: Windows accepts the extended structure here and tells it apart by the size given.
    unsafe { GetProcessMemoryInfo(process, (&raw mut m).cast(), size_of_val(&m) as u32) }
        .map_err(message)?;
    Ok(Usage {
        private_bytes: m.PrivateUsage as u64,
        working_set_bytes: m.WorkingSetSize as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_itself_both_ways() {
        let block = std::hint::black_box(vec![1u8; 32 << 20]);
        for usage in [own().unwrap(), of(std::process::id()).unwrap()] {
            assert!(usage.private_bytes > block.len() as u64, "{usage:?}");
            // The working set can be trimmed at any time: only its presence is certain.
            assert!(usage.working_set_bytes > 0, "{usage:?}");
        }
        assert!(of(0).is_err());
    }

    #[test]
    fn measures_a_child() {
        let mut child = std::process::Command::new("cmd")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let usage = of(child.id());
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(usage.unwrap().private_bytes > 0);
    }
}
