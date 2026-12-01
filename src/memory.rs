// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "windows")]
#![allow(non_snake_case)]

use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Duration;

static LAST_INPUT: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn touch() {
    LAST_INPUT.store(now_ms(), Ordering::Relaxed);
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn GetCurrentProcessId() -> u32;
    fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> isize;
    fn CloseHandle(handle: isize) -> i32;
    fn SetProcessWorkingSetSizeEx(
        process: isize,
        minimum: usize,
        maximum: usize,
        flags: u32,
    ) -> i32;
    fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> isize;
    fn Process32FirstW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
    fn Process32NextW(snapshot: isize, entry: *mut ProcessEntry32W) -> i32;
}

#[repr(C)]
struct ProcessEntry32W {
    dw_size: u32,
    cnt_usage: u32,
    th32_process_id: u32,
    th32_default_heap_id: usize,
    th32_module_id: u32,
    cnt_threads: u32,
    th32_parent_process_id: u32,
    pc_pri_class_base: i32,
    dw_flags: u32,
    sz_exe_file: [u16; 260],
}

const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
const PROCESS_SET_QUOTA: u32 = 0x0100;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const INVALID_HANDLE_VALUE: isize = -1;

unsafe fn trim_pid(pid: u32) {
    let handle = OpenProcess(
        PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION,
        0,
        pid,
    );
    if handle == 0 || handle == INVALID_HANDLE_VALUE {
        return;
    }
    let max = usize::MAX;
    SetProcessWorkingSetSizeEx(handle, max, max, 0);
    SetProcessWorkingSetSizeEx(handle, max, max, 0);
    CloseHandle(handle);
}

fn family() -> Vec<u32> {
    let me = unsafe { GetCurrentProcessId() };
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return vec![me];
        }
        let mut entry: ProcessEntry32W = std::mem::zeroed();
        entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                pairs.push((entry.th32_process_id, entry.th32_parent_process_id));
                entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }

    let mut known: HashSet<u32> = HashSet::new();
    known.insert(me);
    let mut out = vec![me];
    let mut i = 0usize;
    while i < out.len() {
        let parent = out[i];
        for &(pid, ppid) in &pairs {
            if ppid == parent && pid != parent && known.insert(pid) {
                out.push(pid);
            }
        }
        i += 1;
        if out.len() > 256 {
            break;
        }
    }
    out
}

pub fn trim_once() {
    unsafe {
        SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
        SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0);
    }
    for pid in family() {
        unsafe { trim_pid(pid) };
    }
}

pub fn start() {
    LAST_INPUT.store(now_ms(), Ordering::Relaxed);
    thread::spawn(|| {
        thread::sleep(Duration::from_millis(1200));

        for _ in 0..3 {
            trim_once();
            thread::sleep(Duration::from_millis(60));
        }
        loop {
            let idle = now_ms().saturating_sub(LAST_INPUT.load(Ordering::Relaxed));
            if idle >= 3_000 {
                trim_once();
            }
            thread::sleep(Duration::from_millis(1000));
        }
    });
}

#[cfg(not(target_os = "windows"))]
pub fn start() {}
#[cfg(not(target_os = "windows"))]
pub fn touch() {}
