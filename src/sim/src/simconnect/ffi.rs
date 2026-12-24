//! The only unsafe code: loading SimConnect.dll, calling it and reading its packets.
//! Signatures, structures and enum orders: docs.flightsimulator.com/html/Programming_Tools/SimConnect/API_Reference (MSFS 2020 tree).

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::Path;
use std::ptr;
use std::sync::Arc;

use libloading::Library;

type Handle = *mut c_void;
type Hresult = i32;

const E_FAIL: Hresult = 0x8000_4005_u32 as i32;
/// Larger than any real packet; anything above is treated as garbage.
const MAX_PACKET: usize = 4 << 20;

pub const PERIOD_ONCE: u32 = 1;
pub const PERIOD_SIM_FRAME: u32 = 3;
pub const PERIOD_SECOND: u32 = 4;
// UNCONFIRMED: the 2020 pages name these three without values; the numbers come from the open source node-simconnect.
pub const FLAG_CHANGED: u32 = 1;
const EVENT_FLAG_GROUPID_IS_PRIORITY: u32 = 0x10;
const GROUP_PRIORITY_HIGHEST: u32 = 1;
/// The RequestDataOnSimObject page names SIMCONNECT_OBJECT_ID_USER; its samples pass 0.
const OBJECT_ID_USER: u32 = 0;
const SIMOBJECT_TYPE_AIRCRAFT: u32 = 2;
const FACILITY_LIST_TYPE_AIRPORT: u32 = 0;
const UNUSED: u32 = u32::MAX;

pub const EXCEPTION_VERSION_MISMATCH: u32 = 5;

/// SIMCONNECT_RECV_ID members this client reads.
pub mod recv_id {
    pub const NULL: u32 = 0;
    pub const EXCEPTION: u32 = 1;
    pub const OPEN: u32 = 2;
    pub const QUIT: u32 = 3;
    pub const EVENT: u32 = 4;
    pub const EVENT_FILENAME: u32 = 6;
    pub const SIMOBJECT_DATA: u32 = 8;
    pub const SIMOBJECT_DATA_BYTYPE: u32 = 9;
    pub const SYSTEM_STATE: u32 = 15;
    pub const AIRPORT_LIST: u32 = 18;
    // UNCONFIRMED: the documented list has PICK before this, giving 29; node-simconnect, used
    // against the real simulator, has 28. FACILITY_DATA_END is the next number.
    // Packet size tells them apart (`facility_kind`).
    pub const FACILITY_DATA: u32 = 28;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FacilityKind {
    Data,
    End,
}

/// Recognises facility packets under both numberings of SIMCONNECT_RECV_ID.
pub fn facility_kind(id: u32, len: usize) -> Option<FacilityKind> {
    let end = len == size_of::<RecvFacilityDataEnd>();
    match id.checked_sub(recv_id::FACILITY_DATA)? {
        0 | 1 if !end => Some(FacilityKind::Data),
        1 | 2 if end => Some(FacilityKind::End),
        _ => None,
    }
}

/// Types for which every bit pattern is a valid value.
///
/// # Safety
/// Implement only for plain data without padding, references, `bool` or enums.
pub unsafe trait Pod: Copy {}

macro_rules! pod {
    ($($t:ty),* $(,)?) => { $(
        // SAFETY: integers, floats, byte arrays or packed structures of those.
        unsafe impl Pod for $t {}
    )* };
}

/// Copies a `T` out of `bytes`, or `None` when it does not fit.
pub fn read<T: Pod>(bytes: &[u8], at: usize) -> Option<T> {
    let s = bytes.get(at..at.checked_add(size_of::<T>())?)?;
    // SAFETY: `s` has exactly size_of::<T>() bytes, any alignment is accepted, and `T: Pod` accepts any bits.
    Some(unsafe { ptr::read_unaligned(s.as_ptr().cast()) })
}

macro_rules! packed {
    ($($(#[$m:meta])* $name:ident { $($f:ident: $t:ty),* $(,)? })*) => { $(
        $(#[$m])*
        #[repr(C, packed)]
        #[derive(Clone, Copy)]
        pub struct $name { $(pub $f: $t),* }
        pod!($name);
    )* };
}

// Field names follow the documentation, which has one page per structure.
packed! {
    Recv { size: u32, version: u32, id: u32 }
    RecvOpen {
        head: Recv,
        application_name: [u8; 256],
        application_version_major: u32,
        application_version_minor: u32,
        application_build_major: u32,
        application_build_minor: u32,
        simconnect_version_major: u32,
        simconnect_version_minor: u32,
        simconnect_build_major: u32,
        simconnect_build_minor: u32,
        reserved1: u32,
        reserved2: u32,
    }
    RecvException { head: Recv, exception: u32, send_id: u32, index: u32 }
    RecvEvent { head: Recv, group_id: u32, event_id: u32, data: u32 }
    RecvEventFilename { event: RecvEvent, file_name: [u8; 260], flags: u32 }
    /// Followed by the data; SIMCONNECT_RECV_SIMOBJECT_DATA_BYTYPE is identical.
    RecvSimobjectData {
        head: Recv,
        request_id: u32,
        object_id: u32,
        define_id: u32,
        flags: u32,
        entry_number: u32,
        out_of: u32,
        define_count: u32,
    }
    RecvSystemState { head: Recv, request_id: u32, integer: u32, float: f32, string: [u8; 260] }
    /// Followed by `array_size` elements.
    RecvFacilitiesList { head: Recv, request_id: u32, array_size: u32, entry_number: u32, out_of: u32 }
    DataFacilityAirport { ident: [u8; 6], region: [u8; 3], latitude: f64, longitude: f64, altitude: f64 }
    /// Followed by the data. The page types `is_list_item` as `bool`; see `facility_payload`.
    RecvFacilityData {
        head: Recv,
        user_request_id: u32,
        unique_request_id: u32,
        parent_unique_request_id: u32,
        kind: u32,
        is_list_item: u32,
        item_index: u32,
        list_size: u32,
    }
    RecvFacilityDataEnd { head: Recv, request_id: u32 }
}
pod!(i32, u32, f32, f64, u8);

/// Header and data of a facility packet whose data takes `payload` bytes.
///
/// UNCONFIRMED: the page says `bool IsListItem`, node-simconnect reads 4 bytes there. The data size
/// is known, so the header size (40 or 37) settles it.
pub fn facility_payload(packet: &[u8], payload: usize) -> Option<(RecvFacilityData, &[u8])> {
    const WIDE: usize = size_of::<RecvFacilityData>();
    if packet.len() == WIDE - 3 + payload {
        let mut head = [0; WIDE];
        head[..29].copy_from_slice(&packet[..29]);
        head[32..].copy_from_slice(&packet[29..37]);
        return Some((read(&head, 0)?, &packet[37..]));
    }
    Some((read(packet, 0)?, packet.get(WIDE..WIDE + payload)?))
}

/// Text up to the first NUL; UTF-8, else one character per byte.
pub fn text(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let s = &bytes[..end];
    match std::str::from_utf8(s) {
        Ok(t) => t.trim().to_owned(),
        Err(_) => s
            .iter()
            .map(|&b| b as char)
            .collect::<String>()
            .trim()
            .to_owned(),
    }
}

macro_rules! api {
    ($($field:ident = $symbol:literal: fn($($arg:ty),*);)*) => {
        /// Functions of a loaded SimConnect.dll.
        pub struct Api {
            $($field: unsafe extern "system" fn($($arg),*) -> Hresult,)*
            // Keeps the code behind the pointers above mapped.
            _lib: Library,
        }

        impl Api {
            pub fn load(path: &Path) -> Result<Arc<Api>, String> {
                // SAFETY: runs the DLL's initialisation; the path is absolute and chosen by the user or the SDK.
                let lib = unsafe { Library::new(path) }
                    .map_err(|e| format!("não foi possível carregar {}: {e}", path.display()))?;
                $(
                    // SAFETY: the type repeats the documented signature of this function.
                    let $field = unsafe {
                        lib.get::<unsafe extern "system" fn($($arg),*) -> Hresult>($symbol)
                    }
                    .map(|f| *f)
                    .map_err(|_| format!(
                        "{} não tem a função {}; use a SimConnect.dll do SDK do MSFS 2020",
                        path.display(),
                        String::from_utf8_lossy($symbol).trim_end_matches('\0'),
                    ))?;
                )*
                Ok(Arc::new(Api { $($field,)* _lib: lib }))
            }
        }
    };
}

api! {
    open = b"SimConnect_Open\0": fn(*mut Handle, *const c_char, *mut c_void, u32, *mut c_void, u32);
    close = b"SimConnect_Close\0": fn(Handle);
    next_dispatch = b"SimConnect_GetNextDispatch\0": fn(Handle, *mut *const u8, *mut u32);
    last_sent = b"SimConnect_GetLastSentPacketID\0": fn(Handle, *mut u32);
    add_datum = b"SimConnect_AddToDataDefinition\0": fn(Handle, u32, *const c_char, *const c_char, u32, f32, u32);
    request_data = b"SimConnect_RequestDataOnSimObject\0": fn(Handle, u32, u32, u32, u32, u32, u32, u32, u32);
    request_by_type = b"SimConnect_RequestDataOnSimObjectType\0": fn(Handle, u32, u32, u32, u32);
    subscribe = b"SimConnect_SubscribeToSystemEvent\0": fn(Handle, u32, *const c_char);
    request_state = b"SimConnect_RequestSystemState\0": fn(Handle, u32, *const c_char);
    map_event = b"SimConnect_MapClientEventToSimEvent\0": fn(Handle, u32, *const c_char);
    transmit = b"SimConnect_TransmitClientEvent\0": fn(Handle, u32, u32, u32, u32, u32);
    // Spelled like this in the SDK.
    request_list = b"SimConnect_RequestFacilitesList\0": fn(Handle, u32, u32);
    add_facility = b"SimConnect_AddToFacilityDefinition\0": fn(Handle, u32, *const c_char);
    request_facility = b"SimConnect_RequestFacilityData\0": fn(Handle, u32, u32, *const c_char, *const c_char);
}

/// The connection no longer accepts calls.
#[derive(Debug)]
pub struct SendFailed;

pub enum Next {
    /// The packet is in the caller's buffer.
    Packet,
    Empty,
    /// Impossible size or pointer; nothing was read.
    Invalid,
    Lost,
}

/// One open connection. Not thread safe: `&mut self` serialises every call.
pub struct Conn {
    api: Arc<Api>,
    // An address, so that the owner can move to another thread.
    handle: usize,
}

type Sent = Result<(), SendFailed>;

impl Conn {
    /// `None` when the simulator is not running.
    pub fn open(api: &Arc<Api>) -> Option<Conn> {
        let mut h: Handle = ptr::null_mut();
        // SAFETY: `h` outlives the call, the name is NUL terminated and the null handles are documented as optional.
        let hr = unsafe {
            (api.open)(
                &mut h,
                c"ATC-AI".as_ptr(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                0,
            )
        };
        (hr >= 0 && !h.is_null()).then(|| Conn {
            api: api.clone(),
            handle: h as usize,
        })
    }

    fn h(&self) -> Handle {
        self.handle as Handle
    }

    /// Copies the next packet to `buf`; never waits.
    pub fn next(&mut self, buf: &mut Vec<u8>) -> Next {
        let (mut data, mut len): (*const u8, u32) = (ptr::null(), 0);
        // SAFETY: the handle is open and both out pointers outlive the call.
        let hr = unsafe { (self.api.next_dispatch)(self.h(), &mut data, &mut len) };
        if hr < 0 {
            // An empty queue also answers E_FAIL.
            return if hr == E_FAIL {
                Next::Empty
            } else {
                Next::Lost
            };
        }
        if data.is_null() {
            return Next::Empty;
        }
        let len = len as usize;
        if !(size_of::<Recv>()..=MAX_PACKET).contains(&len) {
            return Next::Invalid;
        }
        buf.clear();
        // SAFETY: the DLL keeps `len` readable bytes at the non-null `data` until the next call, and they are copied here.
        buf.extend_from_slice(unsafe { std::slice::from_raw_parts(data, len) });
        match read::<Recv>(buf, 0) {
            Some(head) if head.id == recv_id::NULL => Next::Empty,
            Some(head) if (size_of::<Recv>()..=len).contains(&(head.size as usize)) => {
                buf.truncate(head.size as usize);
                Next::Packet
            }
            _ => Next::Invalid,
        }
    }

    /// Identifies the last call in a later exception packet.
    pub fn last_sent(&mut self) -> Option<u32> {
        let mut id = 0;
        // SAFETY: the handle is open and `id` outlives the call.
        let hr = unsafe { (self.api.last_sent)(self.h(), &mut id) };
        (hr >= 0).then_some(id)
    }

    /// `unit` is `None` for strings.
    pub fn add_datum(
        &mut self,
        define: u32,
        name: &str,
        unit: Option<&str>,
        datatype: u32,
        epsilon: f32,
    ) -> Sent {
        let (name, unit) = (cstring(name), unit.map(cstring));
        let unit = unit.as_deref().map_or(ptr::null(), CStr::as_ptr);
        // SAFETY: the handle is open and both strings outlive the call; a null unit is documented for strings.
        ok(unsafe {
            (self.api.add_datum)(
                self.h(),
                define,
                name.as_ptr(),
                unit,
                datatype,
                epsilon,
                UNUSED,
            )
        })
    }

    /// Data of the user aircraft; the request id equals the definition id.
    pub fn request_data(&mut self, define: u32, period: u32, flags: u32, interval: u32) -> Sent {
        // SAFETY: the handle is open; the other arguments are plain numbers.
        ok(unsafe {
            (self.api.request_data)(
                self.h(),
                define,
                define,
                OBJECT_ID_USER,
                period,
                flags,
                0,
                interval,
                0,
            )
        })
    }

    pub fn request_aircraft_around(&mut self, define: u32, radius_m: u32) -> Sent {
        // SAFETY: the handle is open; the other arguments are plain numbers.
        ok(unsafe {
            (self.api.request_by_type)(self.h(), define, define, radius_m, SIMOBJECT_TYPE_AIRCRAFT)
        })
    }

    pub fn subscribe(&mut self, event: u32, name: &str) -> Sent {
        let name = cstring(name);
        // SAFETY: the handle is open and the string outlives the call.
        ok(unsafe { (self.api.subscribe)(self.h(), event, name.as_ptr()) })
    }

    pub fn request_state(&mut self, request: u32, name: &str) -> Sent {
        let name = cstring(name);
        // SAFETY: the handle is open and the string outlives the call.
        ok(unsafe { (self.api.request_state)(self.h(), request, name.as_ptr()) })
    }

    pub fn map_event(&mut self, event: u32, name: &str) -> Sent {
        let name = cstring(name);
        // SAFETY: the handle is open and the string outlives the call.
        ok(unsafe { (self.api.map_event)(self.h(), event, name.as_ptr()) })
    }

    pub fn transmit(&mut self, event: u32, data: u32) -> Sent {
        // SAFETY: the handle is open; the other arguments are plain numbers.
        ok(unsafe {
            (self.api.transmit)(
                self.h(),
                OBJECT_ID_USER,
                event,
                data,
                GROUP_PRIORITY_HIGHEST,
                EVENT_FLAG_GROUPID_IS_PRIORITY,
            )
        })
    }

    pub fn request_airport_list(&mut self, request: u32) -> Sent {
        // SAFETY: the handle is open; the other arguments are plain numbers.
        ok(unsafe { (self.api.request_list)(self.h(), FACILITY_LIST_TYPE_AIRPORT, request) })
    }

    pub fn add_facility_field(&mut self, define: u32, field: &str) -> Sent {
        let field = cstring(field);
        // SAFETY: the handle is open and the string outlives the call.
        ok(unsafe { (self.api.add_facility)(self.h(), define, field.as_ptr()) })
    }

    pub fn request_facility(&mut self, define: u32, request: u32, icao: &str) -> Sent {
        let icao = cstring(icao);
        // SAFETY: the handle is open and both strings outlive the call; "" is the documented default region.
        ok(unsafe {
            (self.api.request_facility)(self.h(), define, request, icao.as_ptr(), c"".as_ptr())
        })
    }
}

impl Drop for Conn {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by `open` and nothing uses it after this.
        unsafe { (self.api.close)(self.h()) };
    }
}

fn ok(hr: Hresult) -> Sent {
    if hr < 0 { Err(SendFailed) } else { Ok(()) }
}

/// Every caller passes a constant or a validated ICAO; a NUL would only empty the string.
fn cstring(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::offset_of;

    #[test]
    fn structures_match_the_documented_layout() {
        assert_eq!(size_of::<Recv>(), 12);
        assert_eq!(offset_of!(Recv, id), 8);
        assert_eq!(size_of::<RecvOpen>(), 308);
        assert_eq!(offset_of!(RecvOpen, application_name), 12);
        assert_eq!(offset_of!(RecvOpen, application_version_major), 268);
        assert_eq!(offset_of!(RecvOpen, simconnect_version_major), 284);
        assert_eq!(offset_of!(RecvOpen, reserved2), 304);
        assert_eq!(size_of::<RecvException>(), 24);
        assert_eq!(offset_of!(RecvException, send_id), 16);
        assert_eq!(size_of::<RecvEvent>(), 24);
        assert_eq!(offset_of!(RecvEvent, event_id), 16);
        assert_eq!(offset_of!(RecvEvent, data), 20);
        assert_eq!(size_of::<RecvEventFilename>(), 288);
        assert_eq!(offset_of!(RecvEventFilename, file_name), 24);
        assert_eq!(size_of::<RecvSimobjectData>(), 40);
        assert_eq!(offset_of!(RecvSimobjectData, entry_number), 28);
        assert_eq!(offset_of!(RecvSimobjectData, define_count), 36);
        assert_eq!(size_of::<RecvSystemState>(), 284);
        assert_eq!(offset_of!(RecvSystemState, string), 24);
        assert_eq!(size_of::<RecvFacilitiesList>(), 28);
        assert_eq!(offset_of!(RecvFacilitiesList, out_of), 24);
        assert_eq!(size_of::<DataFacilityAirport>(), 33);
        assert_eq!(offset_of!(DataFacilityAirport, region), 6);
        assert_eq!(offset_of!(DataFacilityAirport, latitude), 9);
        assert_eq!(size_of::<RecvFacilityData>(), 40);
        assert_eq!(offset_of!(RecvFacilityData, kind), 24);
        assert_eq!(offset_of!(RecvFacilityData, list_size), 36);
        assert_eq!(size_of::<RecvFacilityDataEnd>(), 16);
    }

    #[test]
    fn reads_never_leave_the_packet() {
        let b = [1, 0, 0, 0, 2];
        assert_eq!(read::<u32>(&b, 0), Some(1));
        assert_eq!(read::<u32>(&b, 1), Some(0x0200_0000));
        assert_eq!(read::<u32>(&b, 2), None);
        assert_eq!(read::<u32>(&b, usize::MAX), None);
        assert_eq!(text(b"ZZAA\0lixo"), "ZZAA");
        assert_eq!(text(&[b'S', 0xE3, b'o']), "São");
    }

    #[test]
    fn both_facility_layouts_are_read() {
        let mut wide = vec![0u8; 44];
        wide[24] = 14;
        wide[28] = 1;
        wide[32] = 7;
        wide[36] = 9;
        wide[40] = 42;
        let mut narrow = wide.clone();
        narrow.drain(29..32);
        for p in [&wide, &narrow] {
            let (h, data) = facility_payload(p, 4).unwrap();
            let (kind, list, index, size) = (h.kind, h.is_list_item, h.item_index, h.list_size);
            assert_eq!((kind, list, index, size), (14, 1, 7, 9));
            assert_eq!(data, [42, 0, 0, 0]);
        }
        assert!(facility_payload(&wide, 8).is_none());
        assert!(facility_payload(&wide[..20], 4).is_none());
        assert_eq!(facility_kind(28, 44), Some(FacilityKind::Data));
        assert_eq!(facility_kind(29, 44), Some(FacilityKind::Data));
        assert_eq!(facility_kind(29, 16), Some(FacilityKind::End));
        assert_eq!(facility_kind(30, 16), Some(FacilityKind::End));
        assert_eq!(facility_kind(30, 44), None);
        assert_eq!(facility_kind(4, 24), None);
    }
}
