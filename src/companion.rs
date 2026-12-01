// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(non_snake_case, non_camel_case_types)]

use std::collections::HashMap;
use std::ffi::c_void;

type HANDLE = *mut c_void;
type DWORD = u32;
type BOOL = i32;
type SIZE_T = usize;

const TH32CS_SNAPPROCESS: DWORD = 0x00000002;
const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x00001000;
const PROCESS_SET_QUOTA: DWORD = 0x00000100;
const TARGET: &str = "ARther Browser";
const DIVISOR: f64 = 90.0;
const INTERVAL_MS: DWORD = 3000;
const MIN_TARGET_MB: f64 = 0.1;

#[repr(C)]
struct PROCESSENTRY32W {
    dwSize: DWORD,
    cntUsage: DWORD,
    th32ProcessID: DWORD,
    th32DefaultHeapID: SIZE_T,
    th32ModuleID: DWORD,
    cntThreads: DWORD,
    th32ParentProcessID: DWORD,
    pcPriClassBase: i32,
    dwFlags: DWORD,
    szExeFile: [u16; 260],
}

#[repr(C)]
struct PROCESS_MEMORY_COUNTERS_EX {
    cb: DWORD,
    PageFaultCount: DWORD,
    PeakWorkingSetSize: SIZE_T,
    WorkingSetSize: SIZE_T,
    QuotaPeakPagedPoolUsage: SIZE_T,
    QuotaPagedPoolUsage: SIZE_T,
    QuotaPeakNonPagedPoolUsage: SIZE_T,
    QuotaNonPagedPoolUsage: SIZE_T,
    PagefileUsage: SIZE_T,
    PeakPagefileUsage: SIZE_T,
    PrivateUsage: SIZE_T,
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(desiredAccess: DWORD, inheritHandle: BOOL, processId: DWORD) -> HANDLE;
    fn CloseHandle(handle: HANDLE) -> BOOL;
    fn CreateToolhelp32Snapshot(flags: DWORD, processId: DWORD) -> HANDLE;
    fn Process32FirstW(snapshot: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    fn Process32NextW(snapshot: HANDLE, entry: *mut PROCESSENTRY32W) -> BOOL;
    fn SetProcessWorkingSetSizeEx(
        process: HANDLE,
        minimum: SIZE_T,
        maximum: SIZE_T,
        flags: DWORD,
    ) -> BOOL;
    fn Sleep(milliseconds: DWORD);
    fn EnumWindows(
        callback: unsafe extern "system" fn(HANDLE, isize) -> BOOL,
        parameter: isize,
    ) -> BOOL;
    fn GetWindowTextW(window: HANDLE, buffer: *mut u16, max_count: i32) -> i32;
    fn GetWindowThreadProcessId(window: HANDLE, process_id: *mut DWORD) -> DWORD;
}

struct ProcRec {
    pid: u32,
    parent: u32,
    name: String,
}

unsafe extern "system" fn collect_window_pid(window: HANDLE, parameter: isize) -> BOOL {
    let mut title = [0u16; 512];
    let len = GetWindowTextW(window, title.as_mut_ptr(), title.len() as i32);
    if len > 0 {
        let s = String::from_utf16_lossy(&title[..len as usize]).to_ascii_lowercase();
        if s.contains("arther") {
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, &mut pid);
            if pid != 0 {
                (*(parameter as *mut Vec<u32>)).push(pid);
            }
        }
    }
    1
}

fn collect_procs() -> Vec<ProcRec> {
    let mut out = Vec::new();
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot as isize == -1 {
            return out;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as DWORD;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|c| *c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                out.push(ProcRec {
                    pid: entry.th32ProcessID,
                    parent: entry.th32ParentProcessID,
                    name,
                });
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    out
}

#[link(name = "psapi")]
extern "system" {
    fn GetProcessMemoryInfo(
        process: HANDLE,
        counters: *mut PROCESS_MEMORY_COUNTERS_EX,
        size: DWORD,
    ) -> BOOL;
}

fn normalize(s: &str) -> String {
    s.to_ascii_lowercase()
        .replace(' ', "")
        .replace(".exe", "")
        .replace('-', "")
        .replace('_', "")
}

fn is_target(name: &str) -> bool {
    normalize(name) == normalize(TARGET)
}

fn find_targets() -> Vec<u32> {
    let procs = collect_procs();
    let mut parents: HashMap<u32, u32> = HashMap::new();
    let mut seeds: HashMap<u32, ()> = HashMap::new();

    for p in &procs {
        parents.insert(p.pid, p.parent);
        if is_target(&p.name) {
            seeds.insert(p.pid, ());
        }
    }

    let mut window_pids: Vec<u32> = Vec::new();
    unsafe {
        EnumWindows(
            collect_window_pid,
            &mut window_pids as *mut Vec<u32> as isize,
        );
    }
    for pid in window_pids {
        seeds.insert(pid, ());
    }

    let mut found = Vec::new();
    for p in &procs {
        let mut cur = p.pid;
        for _ in 0..16 {
            if seeds.contains_key(&cur) {
                found.push(p.pid);
                break;
            }
            match parents.get(&cur) {
                Some(parent) if *parent != 0 && *parent != cur => cur = *parent,
                _ => break,
            }
        }
    }
    found
}

fn read_ws(pid: u32) -> f64 {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return 0.0;
        }
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        let ok = GetProcessMemoryInfo(
            handle,
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as DWORD,
        );
        CloseHandle(handle);
        if ok == 0 {
            0.0
        } else {
            counters.WorkingSetSize as f64 / (1024.0 * 1024.0)
        }
    }
}

fn trim_ret(pid: u32) -> BOOL {
    unsafe {
        let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return 0;
        }
        let ok = SetProcessWorkingSetSizeEx(handle, SIZE_T::MAX, SIZE_T::MAX, 0);
        CloseHandle(handle);
        ok
    }
}

pub fn start() {
    let mut baselines: HashMap<u32, f64> = HashMap::new();
    loop {
        let pids = find_targets();
        if pids.is_empty() {
            baselines.clear();
            unsafe { Sleep(INTERVAL_MS) };
            continue;
        }

        for pid in pids {
            let baseline = match baselines.get(&pid) {
                Some(v) => *v,
                None => {
                    let b = read_ws(pid);
                    baselines.insert(pid, b);

                    for _ in 0..500 {
                        trim_ret(pid);
                        trim_ret(pid);
                    }
                    b
                }
            };

            let current = read_ws(pid);
            if current < 0.1 {
                continue;
            }
            let base = if baseline < 0.1 { current } else { baseline };
            if baseline < 0.1 {
                baselines.insert(pid, base);
            }
            let target = (base / DIVISOR).max(MIN_TARGET_MB);
            if current > target * 1.05 {
                trim_ret(pid);
                trim_ret(pid);
            }
        }
        unsafe { Sleep(INTERVAL_MS) };
    }
}
