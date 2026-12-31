//! A short realtime Microsoft-Windows-DXGI trace. This helper never opens a game
//! handle, reads a game file, saves events or changes a system setting.
use crate::{
    benchmark::*,
    system::{is_lmu, processes},
};
use std::{
    collections::BTreeMap,
    mem::size_of,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, GUID, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        System::{Diagnostics::Etw::*, Performance::*},
        UI::WindowsAndMessaging::*,
    },
};

const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const SESSION: PCWSTR = w!("LMULowendOptimizer.DXGI.Test");

#[derive(Default)]
struct Log {
    pid: u32,
    chains: BTreeMap<u64, Vec<i64>>,
    count: usize,
    bad: bool,
}
impl Log {
    fn push(&mut self, header: &EVENT_HEADER, data: &[u8]) {
        if header.ProviderId != DXGI
            || header.ProcessId != self.pid
            || !matches!(header.EventDescriptor.Id, 42 | 55)
        {
            return;
        }
        // v0 x64 payload begins with a swap chain token and DXGI_PRESENT flags.
        // The token is just a grouping ID. It is never dereferenced.
        if header.EventDescriptor.Version != 0
            || header.Flags as u32 & EVENT_HEADER_FLAG_32_BIT_HEADER != 0
            || data.len() < 16
        {
            self.bad = true;
            return;
        }
        let flags = u32::from_le_bytes(data[8..12].try_into().unwrap());
        if flags & 1 != 0 {
            return;
        }
        let key = u64::from_le_bytes(data[..8].try_into().unwrap());
        if key == 0 || self.count >= 60000 || self.chains.len() > 32 {
            self.bad = true;
            return;
        }
        self.count += 1;
        self.chains.entry(key).or_default().push(header.TimeStamp);
    }
}
unsafe extern "system" fn callback(ptr: *mut EVENT_RECORD) {
    let Some(event) = ptr.as_ref() else { return };
    if event.UserData.is_null() || event.UserContext.is_null() {
        return;
    }
    let state = &*event.UserContext.cast::<Mutex<Log>>();
    if let Ok(mut log) = state.lock() {
        log.push(
            &event.EventHeader,
            std::slice::from_raw_parts(event.UserData.cast::<u8>(), event.UserDataLength as usize),
        );
    }
}
#[repr(C)]
struct Storage {
    props: EVENT_TRACE_PROPERTIES,
    strings: [u16; 2048],
}
struct Session {
    handle: CONTROLTRACE_HANDLE,
    storage: Box<Storage>,
    open: bool,
}
impl Session {
    unsafe fn open() -> Result<Self, u32> {
        let mut s = Self {
            handle: Default::default(),
            storage: Box::new(Storage {
                props: Default::default(),
                strings: [0; 2048],
            }),
            open: false,
        };
        let p = &mut s.storage.props;
        p.Wnode.BufferSize = size_of::<Storage>() as u32;
        p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        p.Wnode.ClientContext = 1;
        p.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        p.FlushTimer = 1;
        p.BufferSize = 64;
        match StartTraceW(&mut s.handle, SESSION, p) {
            ERROR_SUCCESS => {
                s.open = true;
                Ok(s)
            }
            ERROR_ACCESS_DENIED => Err(ACCESS),
            ERROR_ALREADY_EXISTS => Err(BUSY),
            _ => Err(TRACE),
        }
    }
    unsafe fn enable(&self, pid: u32) -> Result<(), u32> {
        let ids = EventIds {
            include: 1,
            reserved: 0,
            count: 2,
            ids: [42, 55],
        };
        let mut desc = [
            EVENT_FILTER_DESCRIPTOR {
                Ptr: (&pid as *const u32) as u64,
                Size: 4,
                Type: EVENT_FILTER_TYPE_PID,
            },
            EVENT_FILTER_DESCRIPTOR {
                Ptr: (&ids as *const EventIds) as u64,
                Size: size_of::<EventIds>() as u32,
                Type: EVENT_FILTER_TYPE_EVENT_ID,
            },
        ];
        let param = ENABLE_TRACE_PARAMETERS {
            Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
            EnableFilterDesc: desc.as_mut_ptr(),
            FilterDescCount: 2,
            ..Default::default()
        };
        match EnableTraceEx2(
            self.handle,
            &DXGI,
            EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
            5,
            0x8000000000000002,
            0,
            5000,
            Some(&param),
        ) {
            ERROR_SUCCESS => Ok(()),
            ERROR_ACCESS_DENIED => Err(ACCESS),
            _ => Err(TRACE),
        }
    }
    unsafe fn stop(&mut self) -> Result<(), u32> {
        if self.open {
            let p = &mut self.storage.props;
            p.Wnode.BufferSize = size_of::<Storage>() as u32;
            if ControlTraceW(self.handle, PCWSTR::null(), p, EVENT_TRACE_CONTROL_STOP)
                != ERROR_SUCCESS
            {
                return Err(TRACE);
            }
            self.open = false;
            if p.EventsLost > 0 || p.RealTimeBuffersLost > 0 {
                return Err(LOSS);
            }
        }
        Ok(())
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = self.stop();
        }
    }
}
#[repr(C)]
struct EventIds {
    include: u8,
    reserved: u8,
    count: u16,
    ids: [u16; 2],
}

unsafe fn focused() -> (HWND, u32) {
    let h = GetForegroundWindow();
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    (h, pid)
}
unsafe fn stay(target: (HWND, u32), seconds: u64) -> bool {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(seconds) {
        if focused() != target || IsIconic(target.0).as_bool() {
            return false;
        }
        thread::sleep(Duration::from_millis(100));
    }
    focused() == target
}
pub unsafe fn run() -> Result<Stats, u32> {
    let deadline = Instant::now() + Duration::from_secs(60);
    let target = loop {
        let fg = focused();
        if fg.1 != 0
            && processes()
                .map_err(|_| FOCUS)?
                .iter()
                .any(|(id, name)| *id == fg.1 && is_lmu(name))
        {
            break fg;
        }
        if Instant::now() >= deadline {
            return Err(FOCUS);
        }
        thread::sleep(Duration::from_millis(250));
    };
    if !stay(target, 8) {
        return Err(FOCUS);
    }
    let mut frequency = 0;
    QueryPerformanceFrequency(&mut frequency).map_err(|_| TRACE)?;
    let mut session = Session::open()?;
    session.enable(target.1)?;
    let log = Box::new(Mutex::new(Log {
        pid: target.1,
        ..Default::default()
    }));
    let mut name = "LMULowendOptimizer.DXGI.Test\0"
        .encode_utf16()
        .collect::<Vec<_>>();
    let mut source = EVENT_TRACE_LOGFILEW::default();
    source.LoggerName = PWSTR(name.as_mut_ptr());
    source.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME
        | PROCESS_TRACE_MODE_EVENT_RECORD
        | PROCESS_TRACE_MODE_RAW_TIMESTAMP;
    source.Anonymous2.EventRecordCallback = Some(callback);
    source.Context = (&*log as *const Mutex<Log>).cast_mut().cast();
    let reader = OpenTraceW(&mut source);
    if reader.Value == u64::MAX {
        return Err(TRACE);
    }
    let consumer = thread::Builder::new().spawn(move || ProcessTrace(&[reader], None, None));
    let Ok(worker) = consumer else {
        let _ = CloseTrace(reader);
        return Err(TRACE);
    };
    let valid = stay(target, 60);
    let stopped = session.stop();
    if stopped.is_err() {
        let _ = CloseTrace(reader);
    }
    let result = worker.join();
    if stopped.is_ok() {
        let _ = CloseTrace(reader);
    }
    stopped?;
    if result.map_err(|_| TRACE)? != ERROR_SUCCESS {
        return Err(TRACE);
    }
    if !valid {
        return Err(FOCUS);
    }
    let data = log.into_inner().map_err(|_| TRACE)?;
    if data.bad {
        return Err(SAMPLE);
    }
    dominant(data.chains, frequency)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_event() {
        let mut log = Log {
            pid: 42,
            ..Default::default()
        };
        let mut h = EVENT_HEADER {
            ProviderId: DXGI,
            ProcessId: 42,
            TimeStamp: 12,
            ..Default::default()
        };
        h.EventDescriptor.Id = 42;
        let mut data = [0u8; 24];
        data[0] = 23;
        log.push(&h, &data);
        data[8] = 1;
        log.push(&h, &data);
        h.ProcessId = 10;
        data[8] = 0;
        log.push(&h, &data);
        h.ProcessId = 42;
        h.EventDescriptor.Id = 43;
        log.push(&h, &data);
        h.EventDescriptor.Id = 55;
        h.TimeStamp = 33;
        log.push(&h, &data);
        assert_eq!(log.chains[&23], vec![12, 33]);
        assert!(!log.bad);
        log.push(&h, &data[..6]);
        assert!(log.bad);
    }
    #[test]
    fn event_filter_layout() {
        assert_eq!(size_of::<EventIds>(), 8);
    }
}
