#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

static DOWNLOAD_WATCH: AtomicBool = AtomicBool::new(false);

static FULLSCREEN_ACTIVE: AtomicBool = AtomicBool::new(false);

static PANEL_OPEN: AtomicBool = AtomicBool::new(false);

use tao::{
    dpi::{LogicalPosition, LogicalSize},
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::{Fullscreen, Icon, Window, WindowBuilder},
};
use wry::{
    PageLoadEvent, Rect, WebView, WebViewBuilder, WebViewBuilderExtWindows,
};

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};

mod memory;
mod store;

use store::{ExtensionRecord, Profile};

mod vault;

#[cfg(target_os = "windows")]
mod companion;

#[cfg(target_os = "windows")]
mod companion_dll {
    pub fn load_companion() {
        let _ = std::thread::Builder::new()
            .name("memory-trim".to_string())
            .spawn(super::companion::start);
    }
}

#[cfg(not(target_os = "windows"))]
mod companion_dll {
    pub fn load_companion() {}
}

const HOME: &str = "https://www.google.com";
const APP_NAME: &str = "ARther";
const APP_VERSION: &str = "1.0";
const MAX_MENU_ITEMS: usize = 12;

const THEMES: &[(&str, &str, &str, &str, &str, &str)] = &[
    ("midnight", "Midnight", "#7c6bff", "#3ed9e8", "#050810", "#0b1020"),
    ("ocean", "Ocean", "#2f9bff", "#22e6c8", "#030b16", "#071a2e"),
    ("aurora", "Aurora", "#8b5cf6", "#34d399", "#050a14", "#0c1a2b"),
    ("sunset", "Sunset", "#ff7a45", "#ff4d94", "#12060a", "#24101a"),
    ("emerald", "Emerald", "#22c55e", "#a3e635", "#04100a", "#0a1f14"),
    ("crimson", "Crimson", "#ff4d6d", "#ffb347", "#12050a", "#23090f"),
    ("mono", "Graphite", "#9aa4bf", "#e2e8ff", "#08090d", "#14161f"),
    ("light", "Daylight", "#5b6cff", "#14b8a6", "#f4f6fc", "#e7ecf8"),
];

fn theme_def(id: &str) -> (&'static str, &'static str, &'static str, &'static str, &'static str) {
    THEMES
        .iter()
        .find(|t| t.0 == id)
        .map(|t| (t.2, t.3, t.4, t.5, t.1))
        .unwrap_or((THEMES[0].2, THEMES[0].3, THEMES[0].4, THEMES[0].5, THEMES[0].1))
}

fn is_light_theme(id: &str) -> bool {
    id == "light"
}

const PANEL_SIZES: &[(&str, f64, f64)] = &[
    ("site-info", 340.0, 380.0),
    ("shields", 360.0, 440.0),
    ("menu", 300.0, 480.0),
    ("extensions", 420.0, 540.0),
    ("passwords", 400.0, 520.0),
    ("downloads", 400.0, 520.0),
    ("history", 400.0, 560.0),
    ("bookmarks", 400.0, 560.0),
    ("settings", 440.0, 620.0),
    ("account", 320.0, 580.0),
];

fn panel_size(mode: &str) -> (f64, f64) {
    PANEL_SIZES
        .iter()
        .find(|p| p.0 == mode)
        .map(|p| (p.1, p.2))
        .unwrap_or((400.0, 520.0))
}

fn panel_mode_for_action(action: &str) -> Option<&'static str> {
    match action {
        "site-info" => Some("site-info"),
        "shields" => Some("shields"),
        "history" => Some("history"),
        "bookmarks" => Some("bookmarks"),
        "downloads" => Some("downloads"),
        "extensions" => Some("extensions"),
        "passwords" => Some("passwords"),
        "open-settings" | "settings" => Some("settings"),
        "menu" => Some("menu"),
        "account" => Some("account"),
        _ => None,
    }
}

#[derive(Clone, Debug)]
enum Action {
    NewTab,
    CloseTab,
    CloseTabAt(usize),
    CloseOthers(usize),
    CloseTabsToRight(usize),
    ReopenClosed,
    SelectTab(usize),
    NextTab,
    PrevTab,
    Address,
    Search,
    Find,
    FindNext,
    FindPrev,
    Go(String),
    Bookmark,
    Mute(usize),
    Pin(usize),
    SuspendAllOthers,
    Duplicate(usize),
    DetachTab(usize),
    Back,
    Forward,
    Reload,
    Source,
    Devtools,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Fullscreen,
    ExitFullscreen,
    ClosePanel,
    HistoryClear,
    ClearData,
    OpenDownloads,
    PickDownloads,
    OpenPasswords,
    OpenExtensions,
    SetSuspend(u32),
    SetMaxLive(u32),
    ToggleRestore,
    ToggleBookmarksBar,
    OpenHistory,
    OpenBookmarks,
    OpenShields,
    OpenSettings,
    Print,
    Screenshot,
    ClearCookies,
    OpenAbout,
    Quit,
}

enum UserEvent {
    Title(usize, String),
    Location(usize, String),
    LoadStart(usize),
    LoadEnd(usize, String),
    Open(String),
    Source(String),
    DownloadStarted(String, String),
    DownloadProgress(String, u64, u64),
    Download(String, String, bool),
    DownloadPause(String),
    DownloadResume(String),
    DownloadCancel(String),
    DownloadCopy(String),
    DownloadTick,
    SuspendTick,

    WarmOverlay,

    GoogleAccountDetected(String),

    Notice(String),
    Action(Action),
    Menu(String),
    Toolbar(String),
    PageIpc(usize, String),

    ExtensionEvent(String, String),
}

enum Target {
    Url(String),
    Html(String),
}

struct ActiveDownload {
    url: String,
    name: String,
    path: PathBuf,
    received: u64,
    total: u64,
    paused: bool,
}

struct Tab {
    id: usize,
    title: String,
    url: String,
    html: Option<String>,
    view: Option<WebView>,
    pinned: bool,
    muted: bool,
    loading: bool,
    zoom: f64,
    last_active: Instant,
    shields_blocked: u32,

    media_playing: bool,
}

impl Tab {
    fn is_local(&self) -> bool {
        self.html.is_some()
    }

    fn is_suspended(&self) -> bool {
        self.view.is_none()
    }

    fn display(&self) -> String {
        if !self.title.is_empty() {
            self.title.clone()
        } else {
            self.url.clone()
        }
    }
}

struct Menus {
    tabs_items: Vec<MenuItem>,
    bm_items: Vec<MenuItem>,
    hist_items: Vec<MenuItem>,
    mute_item: MenuItem,
    pin_item: MenuItem,
    susp_checks: Vec<(u32, CheckMenuItem)>,
    max_checks: Vec<(u32, CheckMenuItem)>,
    restore_check: CheckMenuItem,
}

fn build_menus() -> (Menu, Menus) {
    let ka = |ctrl: bool, shift: bool, key: Code| -> Option<Accelerator> {
        let mut mods = Modifiers::empty();
        if ctrl {
            mods |= Modifiers::CONTROL;
        }
        if shift {
            mods |= Modifiers::SHIFT;
        }
        Some(Accelerator::new(mods, key))
    };
    let digit = |n: usize| -> Code {
        match n {
            0 => Code::Digit1,
            1 => Code::Digit2,
            2 => Code::Digit3,
            3 => Code::Digit4,
            4 => Code::Digit5,
            5 => Code::Digit6,
            6 => Code::Digit7,
            7 => Code::Digit8,
            _ => Code::Digit9,
        }
    };

    let menu = Menu::new();

    let file = Submenu::new("File", true);
    let _ = file.append(&MenuItem::with_id("new_tab", "New tab", true, ka(true, false, Code::KeyT)));
    let _ = file.append(&MenuItem::with_id("address", "Open address or search…", true, ka(true, false, Code::KeyL)));
    let _ = file.append(&MenuItem::with_id("close_tab", "Close current tab", true, ka(true, false, Code::KeyW)));
    let _ = file.append(&MenuItem::with_id("reopen", "Reopen closed tab", true, ka(true, true, Code::KeyT)));
    let _ = file.append(&PredefinedMenuItem::separator());
    let _ = file.append(&MenuItem::with_id("print", "Print page…", true, ka(true, false, Code::KeyP)));
    let _ = file.append(&MenuItem::with_id("screenshot", "Screenshot", true, ka(true, true, Code::KeyS)));
    let _ = file.append(&PredefinedMenuItem::separator());
    let _ = file.append(&MenuItem::with_id("downloads", "Downloads", true, ka(true, false, Code::KeyJ)));
    let _ = file.append(&MenuItem::with_id("exit", "Exit", true, None));
    let _ = menu.append(&file);

    let tabs_sub = Submenu::new("Tabs", true);
    let mut tabs_items = Vec::new();
    for i in 0..MAX_MENU_ITEMS {
        let accel = if i < 9 { ka(true, false, digit(i)) } else { None };
        let it = MenuItem::with_id(format!("tab_{i}"), format!("{}. —", i + 1), false, accel);
        let _ = tabs_sub.append(&it);
        tabs_items.push(it);
    }
    let _ = tabs_sub.append(&PredefinedMenuItem::separator());
    let mute_item = MenuItem::with_id("mute", "Mute tab", true, ka(true, false, Code::KeyM));
    let pin_item = MenuItem::with_id("pin", "Pin tab", true, None);
    let _ = tabs_sub.append(&mute_item);
    let _ = tabs_sub.append(&pin_item);
    let _ = tabs_sub.append(&MenuItem::with_id("suspend_now", "Suspend other tabs now", true, None));
    let _ = tabs_sub.append(&MenuItem::with_id("duplicate", "Duplicate tab", true, None));
    let _ = tabs_sub.append(&MenuItem::with_id("detach", "Open tab in new window", true, None));
    let _ = tabs_sub.append(&MenuItem::with_id("close_others", "Close other tabs", true, None));
    let _ = menu.append(&tabs_sub);

    let nav = Submenu::new("Navigate", true);
    let _ = nav.append(&MenuItem::with_id("back", "Back", true, ka(false, false, Code::ArrowLeft)));
    let _ = nav.append(&MenuItem::with_id("forward", "Forward", true, ka(false, false, Code::ArrowRight)));
    let _ = nav.append(&MenuItem::with_id("reload", "Reload", true, ka(false, false, Code::F5)));
    let _ = nav.append(&PredefinedMenuItem::separator());
    let _ = nav.append(&MenuItem::with_id("bookmarks", "Manage bookmarks", true, ka(true, true, Code::KeyO)));
    let _ = nav.append(&MenuItem::with_id("source", "Page source", true, ka(true, false, Code::KeyU)));
    let _ = nav.append(&MenuItem::with_id("devtools", "Developer tools", true, ka(false, false, Code::F12)));
    let _ = menu.append(&nav);

    let view = Submenu::new("View", true);
    let _ = view.append(&MenuItem::with_id("zoom_in", "Zoom in", true, ka(true, false, Code::Equal)));
    let _ = view.append(&MenuItem::with_id("zoom_out", "Zoom out", true, ka(true, false, Code::Minus)));
    let _ = view.append(&MenuItem::with_id("zoom_reset", "Reset zoom", true, ka(true, false, Code::Digit0)));
    let _ = view.append(&PredefinedMenuItem::separator());
    let _ = view.append(&MenuItem::with_id("toggle_bm_bar", "Show bookmarks bar", true, ka(true, true, Code::KeyB)));
    let _ = view.append(&MenuItem::with_id("fullscreen", "Fullscreen", true, ka(false, false, Code::F11)));
    let _ = menu.append(&view);

    let find = Submenu::new("Search", true);
    let _ = find.append(&MenuItem::with_id("find", "Find in page…", true, ka(true, false, Code::KeyF)));
    let _ = find.append(&MenuItem::with_id("find_next", "Next match", true, ka(false, false, Code::F3)));
    let _ = find.append(&MenuItem::with_id("find_prev", "Previous match", true, ka(false, true, Code::F3)));
    let _ = find.append(&PredefinedMenuItem::separator());
    let _ = find.append(&MenuItem::with_id("search", "Search…", true, ka(true, false, Code::KeyK)));
    let _ = menu.append(&find);

    let bm_sub = Submenu::new("Bookmarks", true);
    let _ = bm_sub.append(&MenuItem::with_id("bookmark", "Bookmark this page", true, ka(true, false, Code::KeyD)));
    let _ = bm_sub.append(&PredefinedMenuItem::separator());
    let mut bm_items = Vec::new();
    for i in 0..MAX_MENU_ITEMS {
        let it = MenuItem::with_id(format!("bm_{i}"), "—", false, None);
        let _ = bm_sub.append(&it);
        bm_items.push(it);
    }
    let _ = menu.append(&bm_sub);

    let hist_sub = Submenu::new("History", true);
    let _ = hist_sub.append(&MenuItem::with_id("history", "Show full history", true, ka(true, false, Code::KeyH)));
    let _ = hist_sub.append(&PredefinedMenuItem::separator());
    let mut hist_items = Vec::new();
    for i in 0..MAX_MENU_ITEMS {
        let it = MenuItem::with_id(format!("hist_{i}"), "—", false, None);
        let _ = hist_sub.append(&it);
        hist_items.push(it);
    }
    let _ = hist_sub.append(&PredefinedMenuItem::separator());
    let _ = hist_sub.append(&MenuItem::with_id("hist_clear", "Clear history", true, None));
    let _ = menu.append(&hist_sub);

    let set = Submenu::new("Settings", true);
    let susp_sub = Submenu::new("Suspend tabs after…", true);
    let mut susp_checks = Vec::new();
    for (min, label) in [(0, "Never"), (1, "1 minute"), (2, "2 minutes"), (5, "5 minutes"), (15, "15 minutes"), (30, "30 minutes")] {
        let it = CheckMenuItem::with_id(format!("susp_{min}"), label, true, false, None);
        let _ = susp_sub.append(&it);
        susp_checks.push((min as u32, it));
    }
    let max_sub = Submenu::new("Maximum live tabs…", true);
    let mut max_checks = Vec::new();
    for (n, label) in [(1u32, "1 live tab (Ultra low RAM)"), (2, "2 live tabs"), (3, "3 live tabs"), (5, "5 live tabs")] {
        let it = CheckMenuItem::with_id(format!("max_{n}"), label, true, false, None);
        let _ = max_sub.append(&it);
        max_checks.push((n, it));
    }
    let restore_check = CheckMenuItem::with_id("restore", "Restore previous session", true, true, None);
    let _ = set.append(&susp_sub);
    let _ = set.append(&max_sub);
    let _ = set.append(&PredefinedMenuItem::separator());
    let _ = set.append(&restore_check);
    let _ = set.append(&PredefinedMenuItem::separator());
    let _ = set.append(&MenuItem::with_id("pick_downloads", "Downloads folder…", true, None));
    let _ = set.append(&MenuItem::with_id("passwords", "Password manager…", true, ka(true, true, Code::KeyP)));
    let _ = set.append(&MenuItem::with_id("clear_data", "Clear browsing data…", true, None));
    let _ = set.append(&MenuItem::with_id("clear_cookies", "Clear cookies", true, None));
    let _ = set.append(&MenuItem::with_id("shields", "ARther Shields control…", true, None));
    let _ = set.append(&MenuItem::with_id("settings", "Preferences & Settings…", true, None));
    let _ = set.append(&PredefinedMenuItem::separator());
    let _ = set.append(&MenuItem::with_id("about", "About ARther", true, None));
    let _ = menu.append(&set);

    (
        menu,
        Menus {
            tabs_items,
            bm_items,
            hist_items,
            mute_item,
            pin_item,
            susp_checks,
            max_checks,
            restore_check,
        },
    )
}

#[cfg(target_os = "windows")]
mod memtrim {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetCurrentProcessId() -> u32;
        fn SetProcessWorkingSetSize(handle: isize, min: usize, max: usize) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
        fn CloseHandle(handle: isize) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, pid: u32) -> isize;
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
    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    const INVALID_HANDLE_VALUE: isize = -1;

    fn trim_pid(pid: u32) {
        unsafe {
            let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_INFORMATION, 0, pid);
            if handle != 0 {
                SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX);
                CloseHandle(handle);
            }
        }
    }

    pub fn trim_self() {
        unsafe {
            SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        }
    }

    pub fn trim_webview() {
        let me = unsafe { GetCurrentProcessId() };
        let mut procs: Vec<(u32, u32, String)> = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return;
            }
            let mut entry: ProcessEntry32W = std::mem::zeroed();
            entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    let len = entry
                        .sz_exe_file
                        .iter()
                        .position(|c| *c == 0)
                        .unwrap_or(entry.sz_exe_file.len());
                    let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]).to_ascii_lowercase();
                    procs.push((entry.th32_process_id, entry.th32_parent_process_id, name));
                    entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }

        let mut seen: Vec<u32> = vec![me];
        let mut frontier: Vec<u32> = vec![me];
        while let Some(parent) = frontier.pop() {
            for (pid, ppid, name) in &procs {
                if *ppid == parent && !seen.contains(pid) {
                    seen.push(*pid);
                    frontier.push(*pid);
                    if name == "msedgewebview2.exe" {
                        trim_pid(*pid);
                    }
                }
            }
        }
    }

    #[link(name = "psapi")]
    extern "system" {
        fn GetProcessMemoryInfo(
            handle: isize,
            counters: *mut ProcessMemoryCountersEx2,
            cb: u32,
        ) -> i32;
    }

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCountersEx2 {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
        private_working_set_size: usize,
        shared_commit_usage: u64,
    }

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

    pub fn total_ram_mb() -> u64 {
        let me = unsafe { GetCurrentProcessId() };
        let mut procs: Vec<(u32, u32)> = Vec::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return 0;
            }
            let mut entry: ProcessEntry32W = std::mem::zeroed();
            entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    procs.push((entry.th32_process_id, entry.th32_parent_process_id));
                    entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
        }

        let mut family: Vec<u32> = vec![me];
        let mut i = 0usize;
        while i < family.len() {
            let parent = family[i];
            for &(pid, ppid) in &procs {
                if ppid == parent && !family.contains(&pid) {
                    family.push(pid);
                }
            }
            i += 1;
        }

        let mut total: u64 = 0;
        for pid in family {
            unsafe {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if handle == 0 || handle == INVALID_HANDLE_VALUE {
                    continue;
                }
                let mut counters = ProcessMemoryCountersEx2::default();
                counters.cb = std::mem::size_of::<ProcessMemoryCountersEx2>() as u32;
                let ok = GetProcessMemoryInfo(
                    handle,
                    &mut counters,
                    std::mem::size_of::<ProcessMemoryCountersEx2>() as u32,
                );
                CloseHandle(handle);
                if ok != 0 {
                    total = total.saturating_add(counters.private_working_set_size as u64);
                }
            }
        }
        (total / (1024 * 1024)) as u64
    }

    pub fn ram_breakdown_mb() -> (u64, u64) {
        let total = total_ram_mb();
        let mut host_mb = 0u64;
        unsafe {
            let mut counters = ProcessMemoryCountersEx2::default();
            counters.cb = std::mem::size_of::<ProcessMemoryCountersEx2>() as u32;
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, GetCurrentProcessId());
            if handle != 0 && handle != INVALID_HANDLE_VALUE {
                if GetProcessMemoryInfo(
                    handle,
                    &mut counters,
                    std::mem::size_of::<ProcessMemoryCountersEx2>() as u32,
                ) != 0 {
                    host_mb = (counters.private_working_set_size / (1024 * 1024)) as u64;
                }
                CloseHandle(handle);
            }
        }
        host_mb = host_mb.min(total);
        (host_mb, total.saturating_sub(host_mb))
    }
}

#[cfg(not(target_os = "windows"))]
mod memtrim {
    pub fn trim_self() {}
    pub fn trim_webview() {}
    pub fn total_ram_mb() -> u64 { 0 }
    pub fn ram_breakdown_mb() -> (u64, u64) { (0, 0) }
}

#[cfg(target_os = "windows")]
fn window_webviews(window: &Window) -> Vec<isize> {
    use tao::platform::windows::WindowExtWindows;

    #[link(name = "user32")]
    extern "system" {
        fn EnumChildWindows(
            parent: isize,
            cb: Option<unsafe extern "system" fn(isize, isize) -> i32>,
            lparam: isize,
        ) -> i32;
        fn GetClassNameW(hwnd: isize, buf: *mut u16, max: i32) -> i32;
    }

    unsafe extern "system" fn collect(hwnd: isize, lparam: isize) -> i32 {
        let out = &mut *(lparam as *mut Vec<isize>);
        let mut name = [0u16; 64];
        let len = GetClassNameW(hwnd, name.as_mut_ptr(), name.len() as i32);
        if len > 0 && String::from_utf16_lossy(&name[..len as usize]).eq_ignore_ascii_case("WRY_WEBVIEW") {
            out.push(hwnd);
        }
        1
    }

    let mut out = Vec::new();
    unsafe {
        EnumChildWindows(window.hwnd(), Some(collect), &mut out as *mut _ as isize);
    }
    out
}

#[cfg(not(target_os = "windows"))]
fn window_webviews(_window: &Window) -> Vec<isize> {
    Vec::new()
}

#[cfg(target_os = "windows")]
fn raise_webview(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    #[link(name = "user32")]
    extern "system" {
        fn SetWindowPos(hwnd: isize, after: isize, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
    }
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;
    unsafe {

        SetWindowPos(hwnd, 0, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

#[cfg(not(target_os = "windows"))]
fn raise_webview(_hwnd: isize) {}

#[cfg(target_os = "windows")]
thread_local! {
    static DOWNLOAD_OPS: std::cell::RefCell<std::collections::HashMap<String, webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

#[cfg(target_os = "windows")]
fn register_download_op(url: &str, op: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation) {
    DOWNLOAD_OPS.with(|m| m.borrow_mut().insert(url.to_string(), op));
}

#[cfg(target_os = "windows")]
fn get_download_op(url: &str) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation> {
    DOWNLOAD_OPS.with(|m| m.borrow().get(url).cloned())
}

#[cfg(target_os = "windows")]
fn remove_download_op(url: &str) {
    DOWNLOAD_OPS.with(|m| m.borrow_mut().remove(url));
}

#[cfg(not(target_os = "windows"))]
fn register_download_op(_url: &str, _op: ()) {}
#[cfg(not(target_os = "windows"))]
fn get_download_op(_url: &str) -> Option<()> { None }
#[cfg(not(target_os = "windows"))]
fn remove_download_op(_url: &str) {}

#[cfg(target_os = "windows")]
fn extension_profile(
    view: &WebView,
) -> Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Profile7> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows::core::Interface;
    use wry::WebViewExtWindows;
    unsafe {
        let controller = view.controller();
        let core = controller.CoreWebView2().ok()?;
        let core13 = core.cast::<ICoreWebView2_13>().ok()?;
        let profile = core13.Profile().ok()?;
        profile.cast::<ICoreWebView2Profile7>().ok()
    }
}

#[cfg(target_os = "windows")]
fn read_extension(
    ext: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2BrowserExtension,
) -> serde_json::Value {
    use webview2_com::take_pwstr;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::BOOL;
    unsafe {
        let mut id = PWSTR::null();
        let mut name = PWSTR::null();
        let mut enabled = BOOL(0);
        let _ = ext.Id(&mut id);
        let _ = ext.Name(&mut name);
        let _ = ext.IsEnabled(&mut enabled);
        serde_json::json!({
            "id": take_pwstr(id),
            "name": take_pwstr(name),
            "enabled": enabled.as_bool(),
        })
    }
}

#[cfg(target_os = "windows")]
fn request_add_extension(
    view: &WebView,
    proxy: EventLoopProxy<UserEvent>,
    folder: &Path,
    source: &str,
) -> Result<(), String> {
    use webview2_com::ProfileAddBrowserExtensionCompletedHandler;
    use windows::core::HSTRING;
    let profile = extension_profile(view)
        .ok_or_else(|| "Extension API unavailable - update ARther".to_string())?;
    if !folder.join("manifest.json").is_file() {
        return Err("No manifest.json in that folder".into());
    }
    let folder_hs = HSTRING::from(folder.to_string_lossy().to_string());
    let folder_owned = folder.to_path_buf();
    let p = proxy.clone();
    let src = source.to_string();
    unsafe {
        profile
            .AddBrowserExtension(
                &folder_hs,
                &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, ext| {
                    let payload = if hr.is_ok() {
                        if let Some(e) = ext {
                            let mut info = read_extension(&e);
                            if let Some(obj) = info.as_object_mut() {
                                obj.insert("source".into(), serde_json::json!(src));
                                obj.insert("path".into(), serde_json::json!(folder_owned.to_string_lossy()));
                                obj.insert("ok".into(), serde_json::json!(true));
                            }
                            info
                        } else {
                            serde_json::json!({"ok": false, "error": "No extension returned"})
                        }
                    } else {
                        let detail = hr.err().map(|e| format!("{e:?}")).unwrap_or_default();
                        serde_json::json!({"ok": false, "error": detail})
                    };
                    let _ = p.send_event(UserEvent::ExtensionEvent(
                        "installed".into(),
                        payload.to_string(),
                    ));
                    Ok(())
                })),
            )
            .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "windows")]
fn request_list_extensions(view: &WebView, proxy: EventLoopProxy<UserEvent>) -> Result<(), String> {
    use webview2_com::ProfileGetBrowserExtensionsCompletedHandler;
    let profile = extension_profile(view)
        .ok_or_else(|| "Extension API unavailable - update ARther".to_string())?;
    unsafe {
        profile
            .GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
                move |hr, list| {
                    let mut items = Vec::new();
                    if hr.is_ok() {
                        if let Some(list) = list {
                            let mut count = 0u32;
                            let _ = list.Count(&mut count);
                            for i in 0..count {
                                if let Ok(ext) = list.GetValueAtIndex(i) {
                                    items.push(read_extension(&ext));
                                }
                            }
                        }
                    }
                    let payload = serde_json::json!({ "items": items });
                    let _ = proxy.send_event(UserEvent::ExtensionEvent(
                        "listed".into(),
                        payload.to_string(),
                    ));
                    Ok(())
                },
            )))
            .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "windows")]
fn request_remove_extension(
    view: &WebView,
    proxy: EventLoopProxy<UserEvent>,
    id: &str,
) -> Result<(), String> {
    use webview2_com::{
        BrowserExtensionRemoveCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler,
    };
    let profile = extension_profile(view)
        .ok_or_else(|| "Extension API unavailable - update ARther".to_string())?;
    let wanted = id.to_string();
    let report = id.to_string();
    unsafe {
        profile
            .GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
                move |hr, list| {
                    let mut found = false;
                    if hr.is_ok() {
                        if let Some(list) = list {
                            let mut count = 0u32;
                            let _ = list.Count(&mut count);
                            for i in 0..count {
                                if let Ok(ext) = list.GetValueAtIndex(i) {
                                    let matches = read_extension(&ext)
                                        .get("id")
                                        .and_then(|x| x.as_str())
                                        == Some(wanted.as_str());
                                    if matches {
                                        let p = proxy.clone();
                                        let rid = report.clone();
                                        let _ = ext.Remove(Some(
                                            &BrowserExtensionRemoveCompletedHandler::create(Box::new(
                                                move |hr| {
                                                    let _ = p.send_event(UserEvent::ExtensionEvent(
                                                        "removed".into(),
                                                        serde_json::json!({
                                                            "id": rid,
                                                            "ok": hr.is_ok(),
                                                        })
                                                        .to_string(),
                                                    ));
                                                    Ok(())
                                                },
                                            ))),
                                        );
                                        found = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if !found {
                        let _ = proxy.send_event(UserEvent::ExtensionEvent(
                            "removed".into(),
                            serde_json::json!({
                                "id": report,
                                "ok": false,
                                "error": "Extension is not available in this session",
                            })
                            .to_string(),
                        ));
                    }
                    Ok(())
                },
            )))
            .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "windows")]
fn request_toggle_extension(
    view: &WebView,
    proxy: EventLoopProxy<UserEvent>,
    id: &str,
    enable: bool,
) -> Result<(), String> {
    use webview2_com::{
        BrowserExtensionEnableCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler,
    };
    let profile = extension_profile(view)
        .ok_or_else(|| "Extension API unavailable - update ARther".to_string())?;
    let wanted = id.to_string();
    let report = id.to_string();
    unsafe {
        profile
            .GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(
                move |hr, list| {
                    let mut found = false;
                    if hr.is_ok() {
                        if let Some(list) = list {
                            let mut count = 0u32;
                            let _ = list.Count(&mut count);
                            for i in 0..count {
                                if let Ok(ext) = list.GetValueAtIndex(i) {
                                    let matches = read_extension(&ext)
                                        .get("id")
                                        .and_then(|x| x.as_str())
                                        == Some(wanted.as_str());
                                    if matches {
                                        let p = proxy.clone();
                                        let rid = report.clone();
                                        let _ = ext.Enable(
                                            enable,
                                            Some(&BrowserExtensionEnableCompletedHandler::create(
                                                Box::new(move |hr| {
                                                    let _ = p.send_event(UserEvent::ExtensionEvent(
                                                        "toggled".into(),
                                                        serde_json::json!({
                                                            "id": rid,
                                                            "ok": hr.is_ok(),
                                                            "enabled": enable,
                                                        })
                                                        .to_string(),
                                                    ));
                                                    Ok(())
                                                }),
                                            )),
                                        );
                                        found = true;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    if !found {
                        let _ = proxy.send_event(UserEvent::ExtensionEvent(
                            "toggled".into(),
                            serde_json::json!({
                                "id": report,
                                "ok": false,
                                "error": "Extension is not available in this session",
                            })
                            .to_string(),
                        ));
                    }
                    Ok(())
                },
            )))
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(target_os = "windows"))]
fn request_add_extension(
    _view: &WebView,
    _proxy: EventLoopProxy<UserEvent>,
    _folder: &Path,
    _source: &str,
) -> Result<(), String> {
    Err("Extensions are only available on Windows".into())
}
#[cfg(not(target_os = "windows"))]
fn request_list_extensions(_view: &WebView, _proxy: EventLoopProxy<UserEvent>) -> Result<(), String> {
    Err("Extensions are only available on Windows".into())
}
#[cfg(not(target_os = "windows"))]
fn request_remove_extension(
    _view: &WebView,
    _proxy: EventLoopProxy<UserEvent>,
    _id: &str,
) -> Result<(), String> {
    Err("Extensions are only available on Windows".into())
}
#[cfg(not(target_os = "windows"))]
fn request_toggle_extension(
    _view: &WebView,
    _proxy: EventLoopProxy<UserEvent>,
    _id: &str,
    _enable: bool,
) -> Result<(), String> {
    Err("Extensions are only available on Windows".into())
}

#[cfg(target_os = "windows")]
const AD_HOSTS: &[&str] = &[

    "doubleclick.net", "googleadservices.com", "googlesyndication.com",
    "google-analytics.com", "googletagmanager.com", "googletagservices.com",
    "adservice.google.com", "pagead2.googlesyndication.com", "2mdn.net",
    "imasdk.googleapis.com", "doubleverify.com", "adsafeprotected.com",

    "connect.facebook.net", "pixel.facebook.com", "analytics.facebook.com",
    "analytics.twitter.com", "static.ads-twitter.com", "bat.bing.com",
    "clarity.ms", "hotjar.com", "mouseflow.com", "fullstory.com",
    "crazyegg.com", "scorecardresearch.com", "quantserve.com", "chartbeat.com",
    "newrelic.com", "sentry.io", "segment.io", "mixpanel.com", "amplitude.com",
    "appsflyer.com", "branch.io", "adjust.com", "kochava.com",

    "adnxs.com", "adsrvr.org", "criteo.com", "criteo.net", "taboola.com",
    "outbrain.com", "rubiconproject.com", "pubmatic.com", "openx.net",
    "casalemedia.com", "indexww.com", "moatads.com", "smartadserver.com",
    "bidswitch.net", "advertising.com", "adtechus.com", "adroll.com",
    "amazon-adsystem.com", "aax.amazon-adsystem.com", "yieldmo.com",
    "media.net", "undertone.com", "sovrn.com", "infolinks.com", "zergnet.com",
    "mgid.com", "revcontent.com", "sharethrough.com", "triplelift.com",
    "teads.tv", "adform.net", "districtm.io", "gumgum.com", "33across.com",
    "pubmatic.com", "spotxchange.com", "tremorhub.com", "freewheel.tv",
    "innovid.com", "flashtalking.com", "serving-sys.com", "connatix.com",
    "primis.tech", "aniview.com", "unrulymedia.com", "vidazoo.com",

    "popads.net", "popcash.net", "propellerads.com", "adsterra.com",
    "exoclick.com", "trafficjunky.com", "juicyads.com", "onclickads.net",
    "adcash.com", "hilltopads.net", "clickadu.com",

    "adcolony.com", "unityads.unity3d.com", "vungle.com", "applovin.com",
    "inmobi.com", "ironsrc.com", "supersonicads.com", "chartboost.com",
    "leadbolt.com", "cpmstar.com", "gamemonetize.com", "gamedistribution.com",
    "adinplay.com", "a.poki-cdn.com", "poki-gdn.com",

    "adnxs-simple.com", "adentifi.com", "bluekai.com", "demdex.net",
    "krxd.net", "exelator.com", "rlcdn.com", "agkn.com", "mathtag.com",
    "turn.com", "tapad.com", "crwdcntrl.net", "lijit.com",
];

#[cfg(target_os = "windows")]
fn adblock_payload() -> String {
    use std::sync::OnceLock;
    static PAYLOAD: OnceLock<String> = OnceLock::new();
    PAYLOAD
        .get_or_init(|| {
            let mut patterns: Vec<serde_json::Value> = Vec::with_capacity(AD_HOSTS.len() * 2);
            for host in AD_HOSTS {
                patterns.push(serde_json::json!({ "urlPattern": format!("*://{host}/*"), "block": true }));
                patterns.push(serde_json::json!({ "urlPattern": format!("*://*.{host}/*"), "block": true }));
            }
            serde_json::json!({ "urlPatterns": patterns }).to_string()
        })
        .clone()
}

#[cfg(target_os = "windows")]
fn unique_download_path(dir: &PathBuf, name: &str) -> PathBuf {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim();
    let clean = if clean.is_empty() { "download" } else { clean };
    let first = dir.join(clean);
    if !first.exists() {
        return first;
    }
    let path = std::path::Path::new(clean);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("download");
    let ext = path.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    for n in 1..1000 {
        let candidate = dir.join(format!("{stem} ({n}){ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

#[cfg(target_os = "windows")]
fn apply_webview2_adblock(view: &WebView) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;
    use wry::WebViewExtWindows;

    let controller = view.controller();
    unsafe {
        let Ok(core) = controller.CoreWebView2() else {
            return;
        };
        let method = HSTRING::from("Network.setBlockedURLs");
        let params = HSTRING::from(adblock_payload());
        let _ = core.CallDevToolsProtocolMethod(
            &method,
            &params,
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_webview2_adblock(_view: &WebView) {}

#[cfg(target_os = "windows")]
fn cdp_call(view: &WebView, method: &str, params: &str) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;
    use wry::WebViewExtWindows;

    unsafe {
        let Ok(core) = view.controller().CoreWebView2() else {
            return;
        };
        let _ = core.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from(params),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}

#[cfg(target_os = "windows")]
fn capture_screenshot(view: &WebView, path: PathBuf, proxy: EventLoopProxy<UserEvent>) {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;
    use wry::WebViewExtWindows;

    unsafe {
        let Ok(core) = view.controller().CoreWebView2() else {
            let _ = proxy.send_event(UserEvent::Notice("Screenshot unavailable on this page".into()));
            return;
        };
        let proxy_err = proxy.clone();
        let result = core.CallDevToolsProtocolMethod(
            &HSTRING::from("Page.captureScreenshot"),
            &HSTRING::from(r#"{"format":"png","fromSurface":true}"#),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
                let mut ok = false;
                if hr.is_ok() {
                    if let Ok(value) = serde_json::from_str::<serde_json::Value>(&json) {
                        if let Some(data) = value.get("data").and_then(|d| d.as_str()) {
                            use base64::Engine;
                            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) {
                                ok = fs::write(&path, bytes).is_ok();
                            }
                        }
                    }
                }
                let msg = if ok {
                    format!("Screenshot saved to {}", path.display())
                } else {
                    "Could not capture this page".to_string()
                };
                let _ = proxy.send_event(UserEvent::Notice(msg));
                Ok(())
            })),
        );
        if result.is_err() {
            let _ = proxy_err.send_event(UserEvent::Notice("Could not start screenshot capture".into()));
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn cdp_call(_view: &WebView, _method: &str, _params: &str) {}
#[cfg(not(target_os = "windows"))]
fn capture_screenshot(_view: &WebView, _path: PathBuf, _proxy: EventLoopProxy<UserEvent>) {}

#[cfg(target_os = "windows")]
fn attach_webview2_ext(
    view: &WebView,
    id: usize,
    proxy: EventLoopProxy<UserEvent>,
    download_dir: Arc<Mutex<PathBuf>>,
    adblock: bool,
    https_only: bool,
) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::{
        take_pwstr, BytesReceivedChangedEventHandler, DownloadStartingEventHandler,
        NavigationStartingEventHandler, SourceChangedEventHandler, StateChangedEventHandler,
    };
    use windows::core::{Interface, HSTRING, PWSTR};
    use windows::Win32::Foundation::BOOL;
    use windows::Win32::System::WinRT::EventRegistrationToken;
    use wry::WebViewExtWindows;

    let controller = view.controller();

    unsafe {
        let Ok(core) = controller.CoreWebView2() else {
            return;
        };

        {
            let p = proxy.clone();
            let core_src = core.clone();
            let mut token = EventRegistrationToken::default();
            let _ = core.add_SourceChanged(&SourceChangedEventHandler::create(Box::new(
                move |_, _| {
                    let mut uri = PWSTR::null();
                    if core_src.Source(&mut uri).is_ok() {
                        let url = take_pwstr(uri);
                        let _ = p.send_event(UserEvent::Location(id, url));
                    }
                    Ok(())
                },
            )), &mut token);
        }

        if https_only {
            let core_nav = core.clone();
            let mut token = EventRegistrationToken::default();
            let _ = core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut raw = PWSTR::null();
                    if args.Uri(&mut raw).is_err() {
                        return Ok(());
                    }
                    let uri = take_pwstr(raw);
                    if uri.starts_with("http://") {
                        let rest = &uri[7..];
                        let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
                        let host = host.rsplit('@').next().unwrap_or(host);
                        let hostname = host.split(':').next().unwrap_or(host);

                        if !hostname.eq_ignore_ascii_case("localhost")
                            && hostname.parse::<std::net::IpAddr>().is_err()
                        {
                            args.SetCancel(BOOL(1))?;
                            let secure = format!("https://{rest}");
                            core_nav.Navigate(&HSTRING::from(secure))?;
                        }
                    }
                    Ok(())
                })),
                &mut token,
            );
        }

        if let Ok(core4) = core.cast::<ICoreWebView2_4>() {
            let p = proxy.clone();
            let dir = download_dir;
            let _ = core4.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let op = args.DownloadOperation()?;

                    let uri = {
                        let mut u = PWSTR::null();
                        op.Uri(&mut u)?;
                        take_pwstr(u)
                    };
                    let suggested = {
                        let mut path = PWSTR::null();
                        args.ResultFilePath(&mut path)?;
                        take_pwstr(path)
                    };
                    let name = PathBuf::from(&suggested)
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "download".to_string());

                    let base = dir
                        .lock()
                        .map(|d| d.clone())
                        .unwrap_or_else(|_| store::downloads_dir());
                    let _ = fs::create_dir_all(&base);
                    let target = unique_download_path(&base, &name);

                    args.SetResultFilePath(&HSTRING::from(target.to_string_lossy().to_string()))?;
                    args.SetHandled(BOOL(1))?;

                    register_download_op(&uri, op.clone());

                    let p_prog = p.clone();
                    let uri_prog = uri.clone();
                    let mut last_emit = Instant::now()
                        .checked_sub(Duration::from_secs(1))
                        .unwrap_or_else(Instant::now);
                    op.add_BytesReceivedChanged(
                        &BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                            let Some(op) = op else { return Ok(()) };
                            let mut received = 0i64;
                            let mut total = 0i64;
                            let _ = op.BytesReceived(&mut received);
                            let _ = op.TotalBytesToReceive(&mut total);
                            let now = Instant::now();
                            if now.duration_since(last_emit) >= Duration::from_millis(200)
                                || (total > 0 && received >= total)
                            {
                                last_emit = now;
                                let _ = p_prog.send_event(UserEvent::DownloadProgress(
                                    uri_prog.clone(),
                                    received.max(0) as u64,
                                    total.max(0) as u64,
                                ));
                            }
                            Ok(())
                        })),
                        &mut EventRegistrationToken::default(),
                    )?;

                    let p_done = p.clone();
                    let uri_done = uri.clone();
                    op.add_StateChanged(
                        &StateChangedEventHandler::create(Box::new(move |op, _| {
                            let Some(op) = op else { return Ok(()) };
                            let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
                            let _ = op.State(&mut state);
                            if state != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                                let ok = state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED;
                                let mut path = PWSTR::null();
                                let _ = op.ResultFilePath(&mut path);
                                let _ = p_done.send_event(UserEvent::Download(
                                    uri_done.clone(),
                                    take_pwstr(path),
                                    ok,
                                ));
                            }
                            Ok(())
                        })),
                        &mut EventRegistrationToken::default(),
                    )?;

                    let _ = p.send_event(UserEvent::DownloadStarted(
                        uri,
                        target.to_string_lossy().to_string(),
                    ));
                    Ok(())
                })),
                &mut EventRegistrationToken::default(),
            );
        }

    }

    if adblock {
        apply_webview2_adblock(view);
    }
}

const ARTHER_SHIELDS_JS: &str = include_str!("assets/arther_shields_js.js");

const DNT_JS: &str = r#"
(function(){
  try {
    Object.defineProperty(navigator, 'doNotTrack', { get: function() { return '1'; }, configurable: true });
  } catch(e) {}
})();
"#;

const SMOOTH_SCROLL_JS: &str = r#"
(function(){
  if (!document.documentElement.style.scrollBehavior)
    document.documentElement.style.scrollBehavior = 'smooth';
})();
"#;

const POPUP_BLOCK_JS: &str = r#"
(function(){
  var allowed=false, timer=null;
  function mark(){ allowed=true; if(timer) clearTimeout(timer); timer=setTimeout(function(){allowed=false;},1500); }
  ['mousedown','keydown','click','touchstart'].forEach(function(e){ document.addEventListener(e,mark,true); });
  var real=window.open;
  window.open=function(){ if(!allowed) return null; return real.apply(this,arguments); };
})();
"#;

const FINGERPRINT_BLOCK_JS: &str = include_str!("assets/fingerprint_block_js.js");

const PAGE_FULLSCREEN_JS: &str = include_str!("assets/page_fullscreen_js.js");

const PANEL_DISMISS_JS: &str = include_str!("assets/panel_dismiss_js.js");

fn page_style_js(profile: &Profile) -> String {
    let scale = profile.text_scale.clamp(50, 200);
    let family = if profile.font_family.trim().is_empty()
        || profile.font_family.eq_ignore_ascii_case("system")
    {
        "system-ui, 'Segoe UI', sans-serif".to_string()
    } else {
        profile.font_family.clone()
    };
    let font = serde_json::to_string(&family).unwrap_or_else(|_| "\"system-ui\"".into());
    format!(
        r#"(function(){{
  function apply(){{
    if (document.getElementById('arther-page-style')) return;
    var s=document.createElement('style');
    s.id='arther-page-style';
    s.textContent='html{{zoom:{scale}% !important}}body,input,textarea,button,select{{font-family:{font} !important}}';
    (document.head||document.documentElement).appendChild(s);
  }}
  apply();
  if (document.readyState==='loading') document.addEventListener('DOMContentLoaded',apply);
}})();"#
    )
}

struct Browser {
    window: Window,
    toolbar: WebView,
    overlay: Option<WebView>,
    overlay_hwnd: isize,
    overlay_open: bool,
    overlay_mode: String,

    panel_anchors: HashMap<String, (f64, f64)>,
    account_json: String,
    chrome_extra: f64,
    chrome_hwnd: isize,

    overlay_ready: bool,
    pending_panel: Option<String>,

    ext_popup_window: Option<Window>,
    ext_popup_view: Option<WebView>,
    profile: Profile,
    download_dir: Arc<Mutex<PathBuf>>,
    tabs: Vec<Tab>,
    active: usize,
    next_id: usize,
    proxy: EventLoopProxy<UserEvent>,
    fullscreen: bool,

    page_fullscreen: bool,

    page_fullscreen_tab: Option<usize>,

    fs_before_page: bool,
    last_find: String,
    bm_urls: Vec<String>,
    hist_urls: Vec<String>,

    vault: Option<vault::Session>,

    google_detect_tab: Option<usize>,

    pending_recovery: Option<String>,

    active_downloads: Vec<ActiveDownload>,
    last_toolbar_state: String,

    last_pinned_json: String,
    last_title: String,
    menus: Menus,
    last_focus_lost: Option<Instant>,
    last_input: Instant,

    last_window_size: Option<(u32, u32)>,
    startup_trimmed: bool,

    ram_mb: u64,

    ram_breakdown: (u64, u64),
}

impl Browser {
    fn toolbar_height(&self) -> f64 {

        if self.fullscreen {
            return 0.0;
        }
        if self.profile.show_bookmarks_bar {
            124.0
        } else {
            92.0
        }
    }

    fn toolbar_rect(&self) -> Rect {
        let s = logical(&self.window);
        rect(0.0, 0.0, s.width, (self.toolbar_height() + self.chrome_extra).min(s.height))
    }

    fn content_rect(&self) -> Rect {
        let s = logical(&self.window);
        let th = self.toolbar_height();
        rect(0.0, th, s.width, (s.height - th).max(0.0))
    }

    fn overlay_rect(&self, visible: bool) -> Rect {
        let s = logical(&self.window);
        let th = self.toolbar_height();
        if !visible {
            return rect((s.width - 1.0).max(0.0), th - 1.0, 1.0, 1.0);
        }
        let (pref_w, pref_h) = panel_size(&self.overlay_mode);
        let anchor = self.panel_anchors.get(&self.overlay_mode).copied();
        let (x, y, width, height) = match anchor {
            Some((right, bottom)) => {

                let width = pref_w.min((s.width - 16.0).max(240.0));
                let y = bottom + 6.0;
                let x = (right - width).clamp(8.0, (s.width - width - 8.0).max(8.0));
                let height = pref_h.min((s.height - y - 12.0).max(180.0));
                (x, y, width, height)
            }
            None => {

                let width = 450.0_f64.min((s.width - 24.0).max(320.0));
                let height = (s.height - th - 16.0).max(280.0).min(680.0);
                let x = (s.width - width - 12.0).max(0.0);
                (x, th + 4.0, width, height)
            }
        };
        rect(x, y, width, height)
    }

    fn build_view(&self, target: &Target, id: usize) -> wry::Result<WebView> {
        let bounds = self.content_rect();
        self.build_view_in(&self.window, target, id, bounds)
    }

    fn build_view_in(
        &self,
        window: &Window,
        target: &Target,
        id: usize,
        bounds: Rect,
    ) -> wry::Result<WebView> {

        let p_title = self.proxy.clone();
        let p_loc = self.proxy.clone();
        let p_load = self.proxy.clone();
        let p_open = self.proxy.clone();
        let p_ipc = self.proxy.clone();
        let mut builder = WebViewBuilder::new_as_child(window)
            .with_devtools(true)
            .with_browser_extensions_enabled(true)
            .with_bounds(bounds)
            .with_document_title_changed_handler(move |t| {
                let _ = p_title.send_event(UserEvent::Title(id, t));
            })
            .with_on_page_load_handler(move |ev, u| {
                match ev {
                    PageLoadEvent::Started => {
                        let _ = p_load.send_event(UserEvent::LoadStart(id));
                        let _ = p_loc.send_event(UserEvent::Location(id, u));
                    }
                    PageLoadEvent::Finished => {
                        let _ = p_loc.send_event(UserEvent::Location(id, u.clone()));
                        let _ = p_load.send_event(UserEvent::LoadEnd(id, u));
                    }
                }
            })
            .with_new_window_req_handler(move |u| {
                let _ = p_open.send_event(UserEvent::Open(u));
                false
            })
            .with_ipc_handler(move |request| {
                let msg = request.body().to_string();
                let _ = p_ipc.send_event(UserEvent::PageIpc(id, msg));
            });

        builder = builder.with_initialization_script(MEDIA_ACTIVITY_JS);

        if self.profile.shields_enabled {
            let cfg = serde_json::json!({
                "adblockMode": self.profile.shields_adblock_mode,
                "blockPopups": self.profile.block_popups,
                "youtube": self.profile.shields_youtube_adblock,
                "cookies": self.profile.shields_cookie_block,
                "fingerprint": self.profile.shields_fingerprint_block,
            });
            let config = format!(
                "window.__artherShieldsConfig={};",
                serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".into())
            );
            builder = builder.with_initialization_script(&config);

            if let Some(js) = identity_init_script(&self.profile) {
                builder = builder.with_initialization_script(&js);
            }
            builder = builder.with_initialization_script(ARTHER_SHIELDS_JS);
        }
        if self.profile.shields_enabled && self.profile.shields_fingerprint_block {
            builder = builder.with_initialization_script(FINGERPRINT_BLOCK_JS);
        }
        if !self.profile.shields_enabled && self.profile.block_popups {
            builder = builder.with_initialization_script(POPUP_BLOCK_JS);
        }

        let style = page_style_js(&self.profile);
        builder = builder.with_initialization_script(&style);

        let arsenal = webstore_arsenal_js(&self.profile);
        builder = builder.with_initialization_script(&arsenal);

        if self.profile.do_not_track {
            builder = builder.with_initialization_script(DNT_JS);
        }

        if self.profile.enable_smooth_scrolling {
            builder = builder.with_initialization_script(SMOOTH_SCROLL_JS);
        }

        builder = builder.with_initialization_script(PAGE_FULLSCREEN_JS);

        builder = builder.with_initialization_script(PANEL_DISMISS_JS);

        builder = match target {
            Target::Url(u) => builder.with_url(u.clone()),
            Target::Html(h) => builder.with_html(h.clone()),
        };

        let view = builder.build()?;

        #[cfg(target_os = "windows")]
        attach_webview2_ext(
            &view,
            id,
            self.proxy.clone(),
            self.download_dir.clone(),
            self.profile.shields_enabled
                && self.profile.block_trackers
                && self.profile.shields_adblock_mode != "off",
            self.profile.https_only,
        );

        install_accelerator_shortcuts(&view, self.proxy.clone());

        Ok(view)
    }

    fn new_tab(&mut self, target: Target) -> wry::Result<()> {
        if self.page_fullscreen {
            self.exit_page_fullscreen();
        }
        let id = self.next_id;
        self.next_id += 1;

        let (url, title, html) = match &target {
            Target::Url(u) => (u.clone(), "Loading…".to_string(), None),
            Target::Html(h) => (String::new(), "New tab".to_string(), Some(h.clone())),
        };

        if self.overlay_open {
            self.hide_overlay();
        }
        let view = self.build_view(&target, id)?;

        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == self.active) {
            t.last_active = Instant::now();
        }

        self.tabs.push(Tab {
            id,
            title,
            url,
            html,
            view: Some(view),
            pinned: false,
            muted: false,
            loading: false,
            zoom: 1.0,
            last_active: Instant::now(),
            shields_blocked: 0,
            media_playing: false,
        });
        self.active = id;
        self.show_active();
        self.enforce_cap_auto();
        self.sync_ui();
        Ok(())
    }

    fn active_tab(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == self.active)
    }

    fn tab_mut(&mut self, id: usize) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    fn show_active(&self) {
        for t in &self.tabs {
            let visible = t.id == self.active;
            if let Some(v) = t.view.as_ref() {
                let _ = v.set_visible(visible);
                if visible {
                    let _ = v.focus();
                }
            }
        }

        if self.overlay_open {
            raise_webview(self.overlay_hwnd);
        }
    }

    fn select(&mut self, id: usize) {
        if !self.tabs.iter().any(|t| t.id == id) {
            return;
        }

        if self.page_fullscreen && self.page_fullscreen_tab != Some(id) {
            self.exit_page_fullscreen();
        }
        if let Some(t) = self.tab_mut(self.active) {
            t.last_active = Instant::now();
        }
        self.resume(id);
        self.active = id;
        if let Some(t) = self.tab_mut(id) {
            t.last_active = Instant::now();
        }
        self.enforce_cap_auto();
        self.show_active();

        if self.overlay_open {
            if let Some(v) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                let _ = v.evaluate_script("window.__artherPanelOpen=true;");
            }
        }
        self.sync_ui();
    }

    fn cycle(&mut self, prev: bool) {
        if self.tabs.is_empty() {
            return;
        }
        let n = self.tabs.len();
        let idx = self.tabs.iter().position(|t| t.id == self.active).unwrap_or(0);
        let next = if prev { (idx + n - 1) % n } else { (idx + 1) % n };
        let id = self.tabs[next].id;
        self.select(id);
    }

    fn resume(&mut self, id: usize) {
        let needs_resume = self.tabs.iter().any(|t| t.id == id && t.view.is_none());
        if !needs_resume {
            return;
        }

        let target = match self.tabs.iter().find(|t| t.id == id) {
            Some(t) if t.html.is_some() => Target::Html(t.html.clone().unwrap_or_default()),
            Some(t) => Target::Url(if t.url.is_empty() { HOME.into() } else { t.url.clone() }),
            None => return,
        };

        let view = match self.build_view(&target, id) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("resume failed: {e}");
                return;
            }
        };

        let (zoom, muted) = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| (t.zoom, t.muted))
            .unwrap_or((1.0, false));

        if let Some(t) = self.tab_mut(id) {
            t.view = Some(view);
            t.loading = true;
        }
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            if let Some(v) = t.view.as_ref() {
                let _ = v.set_bounds(self.content_rect());
                let _ = v.zoom(zoom);
                if muted {
                    let _ = v.evaluate_script(MUTE_JS);
                }
            }
        }
    }

    fn suspend(&mut self, id: usize) {
        if id == self.active {
            return;
        }
        if let Some(t) = self.tab_mut(id) {
            if t.view.is_some() && !t.loading && !t.media_playing {

                t.view = None;
                t.loading = false;
            }
        }
    }

    fn suspend_all_others(&mut self) {
        let ids: Vec<usize> = self
            .tabs
            .iter()
            .filter(|t| t.id != self.active && t.view.is_some() && !t.pinned && !t.loading)
            .map(|t| t.id)
            .collect();
        for id in ids {
            self.suspend(id);
        }
        self.sync_ui();
    }

    fn same_page(a: &str, b: &str) -> bool {
        fn norm(u: &str) -> String {
            let u = u.trim();
            if u.is_empty() || u.starts_with("arther:") || u == "about:blank" {
                return u.to_string();
            }
            let no_hash = u.split('#').next().unwrap_or(u);
            let trimmed = no_hash.trim_end_matches('/');
            if let Some(idx) = trimmed.find("://") {
                let (scheme, rest) = trimmed.split_at(idx + 3);
                if let Some(slash) = rest.find('/') {
                    let (host, path) = rest.split_at(slash);
                    format!("{}{}{}", scheme.to_lowercase(), host.to_lowercase(), path)
                } else {
                    format!("{}{}", scheme.to_lowercase(), rest.to_lowercase())
                }
            } else {
                trimmed.to_lowercase()
            }
        }
        !a.is_empty() && !b.is_empty() && norm(a) == norm(b)
    }

    fn suspend_duplicates_of(&mut self, keep_id: usize) {
        let keep_url = self
            .tabs
            .iter()
            .find(|t| t.id == keep_id)
            .map(|t| t.url.clone())
            .unwrap_or_default();
        if keep_url.is_empty() {
            return;
        }
        let dups: Vec<usize> = self
            .tabs
            .iter()
            .filter(|t| {
                t.id != keep_id
                    && t.view.is_some()
                    && !t.loading
                    && !t.pinned
                    && Self::same_page(&t.url, &keep_url)
            })
            .map(|t| t.id)
            .collect();
        for id in dups {
            self.suspend(id);
        }
    }

    fn enforce_cap(&mut self) {
        self.suspend_duplicates_of(self.active);

        loop {
            let live = self.tabs.iter().filter(|t| t.view.is_some()).count();
            let live_cap = (if self.profile.extreme_ram_saver { 1u32 } else { self.profile.max_live_tabs }) as usize;
            if live <= live_cap {
                break;
            }
            let cand = self
                .tabs
                .iter()
                .filter(|t| t.id != self.active && t.view.is_some() && !t.loading && !t.pinned && !t.media_playing)
                .min_by_key(|t| t.last_active)
                .map(|t| t.id);
            match cand {
                Some(id) => self.suspend(id),
                None => break,
            }
        }
    }

    fn enforce_cap_auto(&mut self) {
        if self.profile.suspend_on_new_tab {
            self.enforce_cap();
        }
    }

    fn suspend_tick(&mut self) {
        self.profile.flush_if_dirty();

        let ram = memtrim::total_ram_mb();
        let breakdown = memtrim::ram_breakdown_mb();
        if ram != self.ram_mb || breakdown != self.ram_breakdown {
            self.ram_mb = ram;
            self.ram_breakdown = breakdown;
            self.sync_ui();
        }

        let mut trim_now = false;
        if let Some(lost) = self.last_focus_lost {
            if lost.elapsed() > Duration::from_secs(if self.profile.extreme_ram_saver { 8 } else { 45 }) {
                let ids: Vec<usize> = self
                    .tabs
                    .iter()
                    .filter(|t| t.id != self.active && t.view.is_some() && !t.loading && !t.media_playing)
                    .map(|t| t.id)
                    .collect();
                for id in ids {
                    self.suspend(id);
                }

                trim_now = true;
            }
        }

        let before: Vec<bool> = self.tabs.iter().map(|t| t.is_suspended()).collect();
        if (self.profile.suspend_after_min > 0 || self.profile.extreme_ram_saver)
            && !self.profile.preload_pages
        {
            let now = Instant::now();
            let threshold = if self.profile.extreme_ram_saver { Duration::from_secs(10) } else { Duration::from_secs(60 * self.profile.suspend_after_min as u64) };
            let ids: Vec<usize> = self
                .tabs
                .iter()
                .filter(|t| {
                    t.id != self.active
                        && t.view.is_some()
                        && !t.loading
                        && !t.pinned
                        && !t.media_playing
                        && now.duration_since(t.last_active) > threshold
                })
                .map(|t| t.id)
                .collect();
            for id in ids {
                self.suspend(id);
            }
        }
        self.enforce_cap_auto();
        let after: Vec<bool> = self.tabs.iter().map(|t| t.is_suspended()).collect();
        if before != after {
            self.sync_ui();
        }

        let loading = self.tabs.iter().any(|t| t.loading);
        if !trim_now && !loading {
            if !self.startup_trimmed {

                self.startup_trimmed = true;
                trim_now = true;
            } else if self.last_input.elapsed() > Duration::from_secs(if self.profile.extreme_ram_saver { 5 } else { 30 }) {
                trim_now = true;
            }
        }
        if trim_now {
            memtrim::trim_webview();
            if self.last_focus_lost.is_some() {
                memtrim::trim_self();
            }
        }
    }

    fn close(&mut self, id: usize) -> wry::Result<()> {
        let Some(idx) = self.tabs.iter().position(|t| t.id == id) else {
            return Ok(());
        };
        if self.page_fullscreen_tab == Some(id) {
            self.exit_page_fullscreen();
        }
        let (title, url) = {
            let t = &self.tabs[idx];
            (t.title.clone(), t.url.clone())
        };
        self.profile.push_closed(&title, &url);

        self.tabs.remove(idx);
        self.save_session();
        if self.tabs.is_empty() {
            self.new_tab(Target::Html(new_tab_html(&self.profile)))?;
            return Ok(());
        }
        if self.active == id {
            let next = self.tabs[idx.min(self.tabs.len() - 1)].id;
            self.resume(next);
            self.active = next;
        }
        self.show_active();
        self.sync_ui();
        Ok(())
    }

    fn close_others(&mut self, id: usize) -> wry::Result<()> {
        let to_close: Vec<usize> = self
            .tabs
            .iter()
            .filter(|t| t.id != id)
            .map(|t| t.id)
            .collect();
        for cid in to_close {
            let (title, url) = self
                .tabs
                .iter()
                .find(|t| t.id == cid)
                .map(|t| (t.title.clone(), t.url.clone()))
                .unwrap_or_default();
            self.profile.push_closed(&title, &url);
        }
        self.tabs.retain(|t| t.id == id);
        self.active = id;
        self.save_session();
        self.show_active();
        self.sync_ui();
        Ok(())
    }

    fn close_tabs_to_right(&mut self, id: usize) -> wry::Result<()> {
        if let Some(pos) = self.tabs.iter().position(|t| t.id == id) {
            let to_close: Vec<usize> = self.tabs.iter().skip(pos + 1).map(|t| t.id).collect();
            for cid in to_close {
                self.close(cid)?;
            }
        }
        Ok(())
    }

    fn duplicate(&mut self, id: usize) -> wry::Result<()> {
        let url = self
            .tabs
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.url.clone());
        match url {
            Some(u) if !u.is_empty() => self.new_tab(Target::Url(u)),
            _ => self.new_tab(Target::Html(new_tab_html(&self.profile))),
        }
    }

    fn toggle_pin(&mut self, id: usize) {
        if let Some(t) = self.tab_mut(id) {
            t.pinned = !t.pinned;
        }
        self.sync_ui();
    }

    fn toggle_mute(&mut self, id: usize) {
        let now_muted;
        if let Some(t) = self.tab_mut(id) {
            t.muted = !t.muted;
            now_muted = t.muted;
        } else {
            return;
        }
        if let Some(t) = self.tabs.iter().find(|t| t.id == id) {
            if let Some(v) = t.view.as_ref() {
                let _ = v.evaluate_script(if now_muted { MUTE_JS } else { UNMUTE_JS });
            }
        }
        self.sync_ui();
    }

    fn reopen_closed(&mut self) -> wry::Result<()> {
        if let Some(ct) = self.profile.pop_closed() {
            self.new_tab(Target::Url(ct.url))?;
        }
        Ok(())
    }

    fn save_session(&mut self) {
        self.profile.last_session = self
            .tabs
            .iter()
            .filter(|t| !t.url.is_empty() && !t.is_local())
            .map(|t| t.url.clone())
            .collect();

        self.profile.dirty = true;
    }

    fn eval_active(&self, js: &str) {
        if let Some(t) = self.active_tab() {
            if let Some(v) = t.view.as_ref() {
                let _ = v.evaluate_script(js);
            }
        }
    }

    fn navigate(&mut self, url: String) {
        if self.page_fullscreen {
            self.exit_page_fullscreen();
        }
        let url = if self.profile.https_only && url.starts_with("http://") {
            format!("https://{}", &url[7..])
        } else {
            url
        };

        let from_local = self
            .active_tab()
            .map_or(false, |t| t.url.starts_with("file://"));
        let needs_resume = self.active_tab().map_or(false, |t| t.view.is_none());
        if let Some(t) = self.tab_mut(self.active) {
            t.url = url.clone();
            t.html = None;
            t.title = "Loading…".into();
            t.shields_blocked = 0;
        }
        if needs_resume {
            self.resume(self.active);
        } else if from_local && !url.starts_with("file://") {

            if let Ok(view) = self.build_view(&Target::Url(url.clone()), self.active) {
                if let Some(tab) = self.tab_mut(self.active) {
                    tab.view = Some(view);
                    tab.loading = true;
                }
                self.show_active();
                self.layout();
                self.sync_ui();
                return;
            }
        }
        if let Some(t) = self.active_tab() {
            if let Some(v) = t.view.as_ref() {
                let _ = v.load_url(&url);
            }
        }
        self.sync_ui();
    }

    fn toast(&self, message: &str) {
        let json = serde_json::to_string(message).unwrap_or_else(|_| "\"ARther\"".into());
        let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({json})"));
    }

    fn extensions_json(&self) -> String {
        let items: Vec<serde_json::Value> = self
            .profile
            .extensions
            .iter()
            .map(|e| {
                serde_json::json!({
                    "id": e.id,
                    "name": e.name,
                    "path": e.path,
                    "source": e.source,
                    "enabled": e.enabled,
                    "pinned": e.pinned,
                    "icon": extension_icon(e),
                })
            })
            .collect();
        serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
    }

    fn render_extensions_panel(&mut self) {
        if self.overlay_open && self.overlay_mode == "extensions" {
            let data = self.extensions_json();
            if let Some(v) = self.overlay.as_ref() {
                let _ = v.evaluate_script(&format!("extensionsPanel({data})"));
            }
        }
    }

    fn push_pinned_extensions(&mut self) {
        let items: Vec<serde_json::Value> = self
            .profile
            .extensions
            .iter()
            .filter(|e| e.pinned && e.enabled && !e.path.is_empty())
            .take(5)
            .map(|e| {
                serde_json::json!({
                    "id": e.id,
                    "name": e.name,
                    "icon": extension_icon(e),
                })
            })
            .collect();
        let json = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
        if json == self.last_pinned_json {
            return;
        }
        self.last_pinned_json = json.clone();
        let _ = self.toolbar.evaluate_script(&format!(
            "window.setPinnedExtensions && window.setPinnedExtensions({json});"
        ));
    }

    fn show_extensions_panel(&mut self) {
        if !self.open_overlay("extensions") {
            return;
        }
        self.render_extensions_panel();
    }

    fn load_unpacked_extension(&mut self) {
        let picked = tinyfiledialogs::select_folder_dialog(
            "Choose the extension folder (the one containing manifest.json)",
            "",
        );
        let Some(picked) = picked.filter(|p| !p.is_empty()) else {
            return;
        };
        let folder = PathBuf::from(picked);
        match request_add_extension(&self.toolbar, self.proxy.clone(), &folder, "folder") {
            Ok(()) => self.toast("Loading extension..."),
            Err(err) => self.toast(&err),
        }
    }

    fn install_store_extension(&mut self, input: &str, query: &str) {
        let Some(id) = parse_extension_id(input) else {
            self.toast("Paste an extension store link or a 32-character extension ID");
            return;
        };
        let root = store::data_dir().join("extensions").join(&id);
        let crx = root.with_extension("crx");
        self.toast("Downloading from the extension store in the background...");
        let proxy = self.proxy.clone();
        let download_id = id.clone();
        let query = query.to_string();
        thread::spawn(move || {
            let error = download_crx(&download_id, &crx).err();
            let payload = match &error {
                None => serde_json::json!({ "id": download_id, "query": query, "ok": true }),
                Some(e) => serde_json::json!({
                    "id": download_id,
                    "query": query,
                    "ok": false,
                    "error": e,
                }),
            };
            let _ = proxy.send_event(UserEvent::ExtensionEvent(
                "crx-downloaded".into(),
                payload.to_string(),
            ));
        });
    }

    fn install_crx_file(&mut self, file: &Path) {
        let id = file
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "local-crx".into());
        let root = store::data_dir().join("extensions").join(&id);
        match extract_crx(file, &root) {
            Ok(folder) => {
                let name = manifest_name(&folder, &id);
                match request_add_extension(&self.toolbar, self.proxy.clone(), &folder, "webstore") {
                    Ok(()) => self.toast(&format!("Installing {name}...")),
                    Err(err) => self.toast(&err),
                }
            }
            Err(err) => self.toast(&err),
        }
    }

    fn pick_crx_file(&mut self) {
        let picked = tinyfiledialogs::open_file_dialog(
            "Choose a .crx extension package",
            "",
            Some((&["*.crx"], "Extension (*.crx)")),
        );
        if let Some(file) = picked.filter(|p| !p.is_empty()) {
            self.install_crx_file(&PathBuf::from(file));
        }
    }

    fn open_extension_gui(&mut self, id: &str) {
        let found = self
            .profile
            .extensions
            .iter()
            .find(|e| e.id == id || e.path.contains(id))
            .cloned();
        let Some(record) = found else {
            self.toast("Extension not found in the list");
            return;
        };
        let id = record.id.clone();
        let manifest_path = PathBuf::from(&record.path).join("manifest.json");
        let Ok(text) = fs::read_to_string(&manifest_path) else {
            self.toast("Manifest is missing - reinstall this extension");
            return;
        };
        let Ok(manifest) = serde_json::from_str::<serde_json::Value>(&text) else {
            self.toast("Invalid extension manifest");
            return;
        };
        let page = manifest
            .pointer("/action/default_popup")
            .and_then(|x| x.as_str())
            .or_else(|| manifest.pointer("/browser_action/default_popup").and_then(|x| x.as_str()))
            .or_else(|| manifest.get("options_page").and_then(|x| x.as_str()))
            .or_else(|| manifest.pointer("/options_ui/page").and_then(|x| x.as_str()))
            .map(|s| s.trim_start_matches('/').to_string());
        let Some(page) = page else {
            self.toast("This extension has no popup or options page");
            return;
        };
        let url = format!("chrome-extension://{id}/{page}");

        let popup_window = self.ext_popup_window.take();
        let _ = self.ext_popup_view.take();
        let Some(window) = popup_window else { return };
        let view = WebViewBuilder::new_as_child(&window)
            .with_browser_extensions_enabled(true)
            .with_bounds(rect(0.0, 0.0, 420.0, 540.0))
            .with_url(&url)
            .build();
        match view {
            Ok(v) => self.ext_popup_view = Some(v),
            Err(err) => {
                self.ext_popup_window = Some(window);
                self.toast(&format!("Could not open extension UI: {err}"));
                return;
            }
        }
        let _ = window.set_title(&record.name);
        let _ = window.set_visible(true);
        let _ = window.set_focus();
        self.ext_popup_window = Some(window);
    }

    fn handle_extension_event(&mut self, kind: &str, payload: &str) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
            return;
        };
        match kind {
            "crx-downloaded" => {
                if value.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                    let id = value.get("id").and_then(|x| x.as_str()).unwrap_or_default();
                    let root = store::data_dir().join("extensions").join(id);
                    let crx = root.with_extension("crx");
                    match extract_crx(&crx, &root) {
                        Ok(folder) => {
                            let name = manifest_name(&folder, id);
                            match request_add_extension(&self.toolbar, self.proxy.clone(), &folder, "webstore") {
                                Ok(()) => self.toast(&format!("Installing {name}...")),
                                Err(err) => self.toast(&err),
                            }
                        }
                        Err(err) => self.toast(&err),
                    }
                } else {
                    let id = value.get("id").and_then(|x| x.as_str()).unwrap_or_default();
                    let query = value.get("query").and_then(|x| x.as_str()).unwrap_or("");

                    let url = format!("https://crx-downloader.com/extension/extension/{id}{query}");
                    let _ = self.new_tab(Target::Url(url));
                    self.toast("Opened CRX Downloader - press Download CRX there");
                }
            }
            "installed" => {
                if value.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                    let id = value.get("id").and_then(|x| x.as_str()).unwrap_or_default();
                    let name = value
                        .get("name")
                        .and_then(|x| x.as_str())
                        .unwrap_or("Extension");
                    let path = value.get("path").and_then(|x| x.as_str()).unwrap_or_default();
                    let source = value.get("source").and_then(|x| x.as_str()).unwrap_or("folder");
                    let pinned = self
                        .profile
                        .extensions
                        .iter()
                        .find(|e| e.id == id)
                        .map(|e| e.pinned)
                        .unwrap_or(false);
                    self.profile.upsert_extension(ExtensionRecord {
                        id: id.to_string(),
                        name: name.to_string(),
                        path: path.to_string(),
                        source: source.to_string(),
                        enabled: true,
                        pinned,
                    });
                    self.profile.save();
                    self.toast(&format!("Installed {name}"));
                } else {
                    let error = value.get("error").and_then(|x| x.as_str()).unwrap_or("Install failed");
                    self.toast(error);
                }
                self.render_extensions_panel();
                self.push_pinned_extensions();
            }
            "listed" => {
                let Some(items) = value.get("items").and_then(|x| x.as_array()) else {
                    return;
                };
                let mut ids = std::collections::HashSet::new();
                for item in items {
                    let id = item.get("id").and_then(|x| x.as_str()).unwrap_or_default();
                    if id.is_empty() {
                        continue;
                    }
                    ids.insert(id.to_string());
                    let name = item.get("name").and_then(|x| x.as_str()).unwrap_or("Extension");
                    let enabled = item.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                    let existing = self.profile.extensions.iter().find(|e| e.id == id).cloned();
                    let pinned = existing.as_ref().map(|e| e.pinned).unwrap_or(false);
                    let (path, source) = existing
                        .map(|e| (e.path, e.source))
                        .unwrap_or_else(|| (String::new(), "folder".into()));
                    self.profile.upsert_extension(ExtensionRecord {
                        id: id.to_string(),
                        name: name.to_string(),
                        path,
                        source,
                        enabled,
                        pinned,
                    });
                }
                self.profile.extensions.retain(|e| ids.contains(&e.id));
                self.profile.save();
                self.render_extensions_panel();
                self.push_pinned_extensions();
            }
            "removed" => {
                if value.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                    let id = value.get("id").and_then(|x| x.as_str()).unwrap_or_default();
                    self.profile.remove_extension(id);
                    self.profile.save();
                    self.toast("Extension removed");
                    self.render_extensions_panel();
                    self.push_pinned_extensions();
                } else if let Some(error) = value.get("error").and_then(|x| x.as_str()) {
                    self.toast(error);
                }
            }
            "toggled" => {
                if value.get("ok").and_then(|x| x.as_bool()) == Some(true) {
                    let id = value.get("id").and_then(|x| x.as_str()).unwrap_or_default();
                    let enabled = value.get("enabled").and_then(|x| x.as_bool()).unwrap_or(true);
                    if let Some(ext) = self.profile.extensions.iter_mut().find(|e| e.id == id) {
                        ext.enabled = enabled;
                    }
                    self.profile.save();
                    self.render_extensions_panel();
                    self.push_pinned_extensions();
                } else if let Some(error) = value.get("error").and_then(|x| x.as_str()) {
                    self.toast(error);
                }
            }
            _ => {}
        }
    }

    fn zoom_active(&mut self, factor: f64) {
        let id = self.active;
        if let Some(t) = self.tab_mut(id) {
            t.zoom = (t.zoom * factor).clamp(0.25, 5.0);
        }
        if let Some(t) = self.active_tab() {
            if let Some(v) = t.view.as_ref() {
                let _ = v.zoom(t.zoom);
            }
        }
        self.sync_ui();
    }

    fn zoom_reset(&mut self) {
        let id = self.active;
        if let Some(t) = self.tab_mut(id) {
            t.zoom = 1.0;
        }
        if let Some(t) = self.active_tab() {
            if let Some(v) = t.view.as_ref() {
                let _ = v.zoom(1.0);
            }
        }
        self.sync_ui();
    }

    fn reload_active(&mut self) {
        if self.page_fullscreen {
            self.exit_page_fullscreen();
        }
        let id = self.active;

        let live_page = self
            .active_tab()
            .map_or(false, |t| t.html.is_none() && !t.url.is_empty() && t.view.is_some());
        if live_page {
            if let Some(tab) = self.tab_mut(id) {
                tab.loading = true;
                tab.last_active = Instant::now();
            }
            self.eval_active("window.location.reload()");
            self.sync_ui();
            return;
        }

        if self
            .active_tab()
            .map_or(false, |t| t.html.is_some() && t.view.is_some())
        {
            let html = self
                .active_tab()
                .and_then(|t| t.html.clone())
                .unwrap_or_default();
            let json = serde_json::to_string(&html).unwrap_or_else(|_| "\"\"".into());
            let script = format!(
                "document.open();document.write({json});document.close();{}",
                page_style_js(&self.profile)
            );
            if let Some(v) = self.active_tab().and_then(|t| t.view.as_ref()) {
                if v.evaluate_script(&script).is_ok() {
                    if let Some(tab) = self.tab_mut(id) {
                        tab.last_active = Instant::now();
                    }
                    self.sync_ui();
                    return;
                }
            }

        }
        let target = match self.active_tab() {
            Some(t) if t.html.is_some() => Target::Html(t.html.clone().unwrap_or_default()),
            Some(t) if !t.url.is_empty() => Target::Url(t.url.clone()),
            Some(_) => Target::Html(new_tab_html(&self.profile)),
            None => return,
        };
        match self.build_view(&target, id) {
            Ok(view) => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.view = Some(view);
                    tab.loading = matches!(target, Target::Url(_));
                    tab.last_active = Instant::now();
                    tab.shields_blocked = 0;
                }
                self.show_active();
                self.layout();
                self.sync_ui();
            }
            Err(err) => {
                eprintln!("reload failed: {err}");
                let msg = serde_json::to_string("Unable to reload this page").unwrap_or_else(|_| "\"Reload failed\"".into());
                let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
            }
        }
    }

    fn downloads_json(&self) -> String {
        let mut items = Vec::new();
        for d in &self.active_downloads {
            let size = if d.received > 0 {
                d.received
            } else {
                fs::metadata(&d.path).map(|m| m.len()).unwrap_or(0)
            };
            let progress = if d.total > 0 {
                ((size.saturating_mul(100)) / d.total).min(100) as u32
            } else {
                0
            };
            items.push(serde_json::json!({
                "name": d.name,
                "size": size,
                "total": d.total,
                "progress": progress,
                "active": true,
                "paused": d.paused,
                "url": d.url,
                "path": d.path.display().to_string()
            }));
        }
        for rec in self.profile.downloads.iter().rev() {
            let rec_path = PathBuf::from(&rec.path);
            if self.active_downloads.iter().any(|d| d.path == rec_path) {
                continue;
            }
            if let Ok(meta) = fs::metadata(&rec_path) {
                items.push(serde_json::json!({
                    "name": rec.name,
                    "size": meta.len(),
                    "total": meta.len(),
                    "progress": 100,
                    "active": false,
                    "modified": meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(rec.ts),
                    "url": rec.url,
                    "path": rec.path
                }));
            }
        }
        items.sort_by(|a, b| {
            let active = b["active"].as_bool().unwrap_or(false).cmp(&a["active"].as_bool().unwrap_or(false));
            active.then_with(|| b["modified"].as_u64().cmp(&a["modified"].as_u64()))
        });
        serde_json::to_string(&items).unwrap_or_else(|_| "[]".into())
    }

    fn refresh_download_panel(&mut self) {
        let data = self.downloads_json();
        if self.overlay_open && self.overlay_mode == "downloads" {
            if let Some(v) = self.overlay.as_ref() {
                let _ = v.evaluate_script(&format!("downloads({data})"));
            }
        }
    }

    fn rebuild_overlay(&mut self) {
        self.overlay.take();
        self.overlay_hwnd = 0;
        self.overlay_ready = false;
        let before = window_webviews(&self.window);
        let p = self.proxy.clone();
        let overlay = WebViewBuilder::new_as_child(&self.window)
            .with_browser_extensions_enabled(true)

            .with_transparent(true)
            .with_bounds(self.overlay_rect(false))
            .with_html(overlay_html())
            .with_ipc_handler(move |request| { let _ = p.send_event(UserEvent::Toolbar(request.body().to_string())); })
            .build().expect("failed to recreate popup overlay");
        let _ = overlay.set_visible(false);
        install_accelerator_shortcuts(&overlay, self.proxy.clone());
        self.overlay_hwnd = window_webviews(&self.window)
            .into_iter()
            .find(|h| !before.contains(h))
            .unwrap_or(0);
        self.overlay = Some(overlay);
    }

    fn ensure_overlay(&mut self) {
        if self.overlay.is_none() {
            self.rebuild_overlay();
        }
    }

    fn hide_overlay(&mut self) {
        self.overlay_open = false;
        self.overlay_mode = "hidden".into();
        PANEL_OPEN.store(false, Ordering::Relaxed);
        self.publish_panel_state();
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.set_visible(false);
            let _ = v.set_bounds(self.overlay_rect(false));
        }
    }

    fn publish_panel_state(&mut self) {
        let js = if self.overlay_open {
            "window.__artherPanelOpen=true;"
        } else {
            "window.__artherPanelOpen=false;"
        };
        let _ = self.toolbar.evaluate_script(js);
        if let Some(v) = self.active_tab().and_then(|t| t.view.as_ref()) {
            let _ = v.evaluate_script(js);
        }
    }

    fn toggle_panel(&mut self, mode: &str) {
        if self.overlay_open && self.overlay_mode == mode {
            self.hide_overlay();
            return;
        }
        self.show_panel(mode);
    }

    fn open_overlay(&mut self, mode: &str) -> bool {

        if self.page_fullscreen {
            return false;
        }

        let inherited = match self.panel_anchors.get(mode) {
            Some(a) => Some(*a),
            None if self.overlay_open => self.panel_anchors.get(&self.overlay_mode).copied(),
            None => None,
        };
        if let Some(a) = inherited {
            self.panel_anchors.insert(mode.to_string(), a);
        }

        #[cfg(not(target_os = "windows"))]
        if self.overlay.is_some() {
            self.rebuild_overlay();
        }
        self.ensure_overlay();
        self.overlay_open = true;
        self.overlay_mode = mode.into();
        PANEL_OPEN.store(true, Ordering::Relaxed);
        self.publish_panel_state();
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.set_bounds(self.overlay_rect(true));
            let _ = v.set_visible(true);
            raise_webview(self.overlay_hwnd);
            let _ = v.focus();
        }
        if !self.overlay_ready {
            self.pending_panel = Some(mode.into());
            return false;
        }
        let (palette_accent, accent2, bg, bg2, _) = theme_def(&self.profile.theme);
        let accent = if self.profile.accent_color.is_empty() {
            palette_accent.to_string()
        } else {
            self.profile.accent_color.clone()
        };
        let theme = serde_json::json!({
            "accent": accent, "accent2": accent2, "bg": bg, "bg2": bg2,
            "light": is_light_theme(&self.profile.theme)
        });
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script(&format!("applyTheme({theme});"));
        }
        true
    }

    fn show_panel(&mut self, mode: &str) {
        match mode {
            "settings" => self.show_settings_panel(),
            "menu" => self.show_menu_panel(),
            "shields" => self.show_shields_panel(),
            "history" => self.show_history_panel(),
            "bookmarks" => self.show_bookmarks_panel(),
            "downloads" => self.show_downloads(),
            "site-info" => self.show_site_info_panel(),
            "passwords" => self.show_passwords_panel(),
            "extensions" => self.show_extensions_panel(),
            "account" => self.show_account_panel(),
            _ => {}
        }
    }

    fn toggle_bookmark(&mut self) {
        let (url, title, is_local) = match self.active_tab() {
            Some(t) => (t.url.clone(), t.title.clone(), t.is_local()),
            None => return,
        };
        if !url.is_empty() && !is_local && (url.starts_with("http://") || url.starts_with("https://")) {
            let added = self.profile.toggle_bookmark(&url, &title);
            self.sync_ui();
            let message = if added { "Added to bookmarks ★" } else { "Removed from bookmarks ☆" };
            let json = serde_json::to_string(message).unwrap_or_else(|_| "\"Bookmark updated\"".into());
            let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({json})"));
        } else {
            let msg = serde_json::to_string("Open a website before bookmarking it").unwrap_or_else(|_| "\"Open a website first\"".into());
            let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
        }
    }

    fn toggle_fullscreen(&mut self) {
        if self.page_fullscreen {
            self.exit_page_fullscreen();
            return;
        }
        self.set_native_fullscreen(!self.fullscreen);
    }

    fn set_native_fullscreen(&mut self, on: bool) {
        if self.fullscreen == on {
            return;
        }
        self.window.set_fullscreen(if on {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        });
        self.fullscreen = on;
        self.apply_fullscreen_layout();
    }

    fn apply_fullscreen_layout(&mut self) {
        let on = self.fullscreen;
        if on && self.overlay_open {
            self.hide_overlay();
        }
        let _ = self.toolbar.set_visible(!on);
        if !on {
            let _ = self.toolbar.set_bounds(self.toolbar_rect());
        }
        self.layout();
        FULLSCREEN_ACTIVE.store(on, Ordering::Relaxed);
        let _ = self.toolbar.evaluate_script(&format!(
            "window.setFullscreenState && window.setFullscreenState({on});"
        ));
        if on {
            if let Some(v) = self.active_tab().and_then(|t| t.view.as_ref()) {
                let _ = v.focus();
            }
        }
    }

    fn set_page_fullscreen(&mut self, tab_id: usize, on: bool) {
        if on {
            if self.page_fullscreen || tab_id != self.active {
                return;
            }
            self.page_fullscreen = true;
            self.page_fullscreen_tab = Some(tab_id);
            self.fs_before_page = self.fullscreen;
            if self.fullscreen {
                self.apply_fullscreen_layout();
            } else {
                self.set_native_fullscreen(true);
            }
            return;
        }
        if !self.page_fullscreen {
            return;
        }
        if self.page_fullscreen_tab.is_some() && self.page_fullscreen_tab != Some(tab_id) {
            return;
        }
        self.page_fullscreen = false;
        self.page_fullscreen_tab = None;
        if self.fs_before_page {
            self.apply_fullscreen_layout();
        } else {
            self.set_native_fullscreen(false);
        }
    }

    fn exit_page_fullscreen(&mut self) {
        if !self.page_fullscreen {
            return;
        }
        if let Some(id) = self.page_fullscreen_tab {
            if let Some(v) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                let _ = v.evaluate_script(
                    "(function(){try{if(document.fullscreenElement&&document.exitFullscreen)document.exitFullscreen();}catch(e){}})();",
                );
            }
        }
        self.page_fullscreen = false;
        self.page_fullscreen_tab = None;
        if self.fs_before_page {
            self.apply_fullscreen_layout();
        } else {
            self.set_native_fullscreen(false);
        }
    }

    fn toggle_devtools(&self) {
        if let Some(t) = self.active_tab() {
            if let Some(v) = t.view.as_ref() {
                if v.is_devtools_open() {
                    v.close_devtools();
                } else {
                    v.open_devtools();
                }
            }
        }
    }

    fn show_source(&self) {
        if let Some(t) = self.active_tab() {
            if let Some(v) = t.view.as_ref() {
                let p = self.proxy.clone();
                let _ = v.evaluate_script_with_callback(
                    "document.documentElement.outerHTML",
                    move |html: String| {
                        let _ = p.send_event(UserEvent::Source(html));
                    },
                );
            }
        }
    }

    fn clear_browsing_data(&mut self) {
        for t in &self.tabs {
            if let Some(v) = t.view.as_ref() {
                let _ = v.clear_all_browsing_data();
            }
        }
        self.profile.clear_history();
        self.sync_ui();
        let msg = serde_json::to_string("All browsing data cleared").unwrap_or_else(|_| "\"Data cleared\"".into());
        let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
    }

    fn clear_cookies(&mut self) {

        for t in &self.tabs {
            if let Some(v) = t.view.as_ref() {
                cdp_call(v, "Network.clearBrowserCookies", "{}");
            }
        }
        let msg = serde_json::to_string("Cookies cleared").unwrap_or_else(|_| "\"Cookies cleared\"".into());
        let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
    }

    fn print_page(&self) {
        self.eval_active("window.print()");
    }

    fn screenshot(&self) {
        let Some(view) = self.active_tab().and_then(|t| t.view.as_ref()) else {
            self.toast("Open a page before taking a screenshot");
            return;
        };
        let default = self
            .current_download_dir()
            .join(format!("arther-{}.png", now_stamp()));
        let picked = tinyfiledialogs::save_file_dialog_with_filter(
            "Save screenshot",
            &default.display().to_string(),
            &["*.png"],
            "PNG image",
        );
        let Some(path) = picked else { return };
        let mut path = PathBuf::from(path);
        if path.extension().is_none() {
            path.set_extension("png");
        }
        capture_screenshot(view, path, self.proxy.clone());
        self.toast("Capturing screenshot…");
    }

    fn show_about(&mut self) {
        let html = format!(
            r#"<!doctype html><html><head><meta charset="utf-8">
<style>
*{{margin:0;padding:0;box-sizing:border-box}}
body{{min-height:100vh;display:flex;align-items:center;justify-content:center;
background:linear-gradient(135deg,#050810,#0a1020,#050810);color:#f0f2ff;
font:15px 'Segoe UI Variable','Segoe UI',system-ui,sans-serif}}
.card{{text-align:center;padding:50px 44px;border-radius:28px;
background:rgba(18,22,36,.92);border:1px solid rgba(124,107,255,.25);
box-shadow:0 32px 80px #0008;max-width:480px}}
.logo{{width:80px;height:80px;border-radius:22px;margin:0 auto 20px;
display:grid;place-items:center;font-size:36px;font-weight:800;color:white;
background:linear-gradient(135deg,#7c6bff,#3ed9e8);
box-shadow:0 16px 48px rgba(124,107,255,.35)}}
h1{{font-size:30px;font-weight:750;letter-spacing:-1px;margin-bottom:6px}}
.ver{{color:#a99bff;font-size:14px;margin-bottom:16px;font-weight:600}}
p{{color:#8e96ad;font-size:13.5px;line-height:1.6;margin-bottom:18px}}
.badges{{display:flex;gap:8px;justify-content:center;margin-bottom:20px;flex-wrap:wrap}}
.badge{{padding:4px 10px;border-radius:8px;background:rgba(124,107,255,.12);border:1px solid rgba(124,107,255,.25);font-size:11px;color:#c8cde8;font-weight:600}}
.tech{{padding-top:18px;border-top:1px solid rgba(255,255,255,.08);font-size:11.5px;color:#6e7794;line-height:1.7}}
</style></head><body>
<div class="card">
<div class="logo">A</div>
<h1>ARther Browser</h1>
<div class="ver">Version {ver} · 64-bit</div>
<div class="badges">
<span class="badge">🛡️ ARther Shields Core</span>
<span class="badge">⚡ Ultra-Low RAM</span>
<span class="badge">🦀 100% Rust</span>
<span class="badge">🌐 Ultra-light browser</span>
</div>
<p>The featherweight desktop browser engineered for extreme speed, minimal RAM usage, complete privacy, and full modern-browser functionality.</p>
<div class="tech">
Engineered with Rust, tao & wry<br>
ARther Shields Engine: Ad, Tracker, Cookie & YouTube Video-Ad Destroyer<br>
Memory Model: Process-per-site, V8 heap capping, Auto-tab hibernation<br><br>
© 2026 ARther Project · Open Source
</div>
</div></body></html>"#,
            ver = APP_VERSION
        );
        let _ = self.new_tab(Target::Html(html));
    }

    fn current_download_dir(&self) -> PathBuf {
        self.download_dir
            .lock()
            .map(|d| d.clone())
            .unwrap_or_else(|_| store::downloads_dir())
    }

    fn set_download_dir(&mut self, dir: PathBuf) {
        if let Ok(mut d) = self.download_dir.lock() {
            *d = dir.clone();
        }
        self.profile.download_dir = dir.display().to_string();
        self.profile.save();
        self.sync_ui();
    }

    fn open_downloads(&self) {
        let dir = self.current_download_dir();
        let _ = fs::create_dir_all(&dir);
        open_in_file_manager(&dir);
    }

    fn vault_path(&self) -> PathBuf {
        store::data_dir().join("vault.json")
    }

    fn vault_state(&self, notice: Option<String>, recovery: Option<String>) -> serde_json::Value {
        let cipher = self
            .vault
            .as_ref()
            .map(|s| match s.cipher() {
                vault::Cipher::Aes256Gcm => "AES-256-GCM",
                vault::Cipher::XChaCha20Poly1305 => "XChaCha20-Poly1305",
            })
            .unwrap_or("Encrypted at rest");
        let mut st = serde_json::json!({
            "exists": self.vault_path().exists(),
            "unlocked": self.vault.is_some(),
            "cipher": cipher,
            "notice": notice,
            "recovery": recovery,
        });
        if let Some(session) = self.vault.as_ref() {
            let entries: Vec<serde_json::Value> = session
                .vault
                .entries
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "id": e.id,
                        "title": e.title,
                        "url": e.url,
                        "username": e.username,
                        "notes": e.notes,
                        "password": e.password,
                        "pwLength": e.password.chars().count(),
                    })
                })
                .collect();
            st["entries"] = serde_json::Value::Array(entries);
        }
        st
    }

    fn render_passwords(&mut self, notice: Option<String>, recovery: Option<String>) {
        let state = self.vault_state(notice, recovery);
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script(&format!("passwordsPanel({state});"));
        }
    }

    fn show_passwords_panel(&mut self) {
        if !self.open_overlay("passwords") {
            return;
        }
        let recovery = self.pending_recovery.take();
        self.render_passwords(None, recovery);
    }

    fn vault_create(&mut self, passphrase: &str, recovery: bool) {
        let path = self.vault_path();
        if path.exists() {
            self.render_passwords(
                Some("A vault already exists. Enter its encryption key to unlock.".into()),
                None,
            );
            return;
        }
        if recovery {
            match vault::create_with_random_key(&path, vault::Cipher::Aes256Gcm) {
                Ok((session, recovery_key)) => {
                    self.vault = Some(session);
                    self.pending_recovery = Some(recovery_key.clone());
                    self.render_passwords(
                        Some("Vault created. Store your recovery key somewhere safe — it is shown only now.".into()),
                        Some(recovery_key),
                    );
                }
                Err(e) => self.render_passwords(Some(format!("Could not create vault: {e}")), None),
            }
            return;
        }
        if passphrase.trim().len() < 8 {
            self.render_passwords(Some("Encryption key must be at least 8 characters.".into()), None);
            return;
        }
        match vault::create_with_passphrase(&path, passphrase, vault::Cipher::Aes256Gcm) {
            Ok(session) => {
                self.vault = Some(session);
                self.render_passwords(Some("Vault created and unlocked.".into()), None);
            }
            Err(e) => self.render_passwords(Some(format!("Could not create vault: {e}")), None),
        }
    }

    fn vault_unlock(&mut self, passphrase: &str, use_recovery: bool) {
        let path = self.vault_path();
        let result = if use_recovery {
            vault::unlock_with_recovery_key(&path, passphrase)
        } else {
            vault::unlock_with_passphrase(&path, passphrase)
        };
        match result {
            Ok(session) => {
                self.vault = Some(session);
                self.render_passwords(Some("Vault unlocked.".into()), None);
            }
            Err(_) => self.render_passwords(
                Some(if use_recovery {
                    "Wrong recovery key, or the vault was modified.".into()
                } else {
                    "Wrong encryption key, or the vault was modified.".into()
                }),
                None,
            ),
        }
    }

    fn vault_add(&mut self, v: &serde_json::Value) {
        let path = self.vault_path();
        let Some(session) = self.vault.as_mut() else {
            self.render_passwords(Some("Unlock the vault first.".into()), None);
            return;
        };
        let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let password = v.get("password").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let notes = v.get("notes").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if title.is_empty() || password.is_empty() {
            self.render_passwords(Some("A site name and a password are required.".into()), None);
            return;
        }
        session.vault.add(vault::Entry {
            id: 0,
            title,
            username,
            password,
            url,
            notes,
        });
        if let Err(e) = session.save(&path) {
            self.render_passwords(Some(format!("Could not save: {e}")), None);
            return;
        }
        self.render_passwords(Some("Password saved.".into()), None);
    }

    fn vault_update(&mut self, v: &serde_json::Value) {
        let path = self.vault_path();
        let Some(session) = self.vault.as_mut() else {
            self.render_passwords(Some("Unlock the vault first.".into()), None);
            return;
        };
        let Some(id) = v.get("id").and_then(|x| x.as_u64()) else { return };
        let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let password = v.get("password").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if title.is_empty() || password.is_empty() {
            self.render_passwords(Some("A site name and a password are required.".into()), None);
            return;
        }
        let Some(entry) = session.vault.entries.iter_mut().find(|e| e.id == id) else { return };
        entry.title = title;
        entry.username = v.get("username").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        entry.password = password;
        entry.url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        entry.notes = v.get("notes").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if let Err(e) = session.save(&path) {
            self.render_passwords(Some(format!("Could not save: {e}")), None);
            return;
        }
        self.render_passwords(Some("Password updated.".into()), None);
    }

    fn vault_delete(&mut self, id: u64) {
        let path = self.vault_path();
        if let Some(session) = self.vault.as_mut() {
            session.vault.remove(id);
            let _ = session.save(&path);
            self.render_passwords(Some("Entry deleted.".into()), None);
        }
    }

    fn vault_copy(&mut self, id: u64, field: &str) {
        let entry = self
            .vault
            .as_ref()
            .and_then(|s| s.vault.entries.iter().find(|e| e.id == id));
        let copied = match (entry, field) {
            (Some(e), "password") => copy_to_clipboard(&e.password),
            (Some(e), "username") => copy_to_clipboard(&e.username),
            (Some(e), "url") => copy_to_clipboard(&e.url),
            _ => false,
        };
        self.render_passwords(
            Some(if copied { "Copied to the clipboard.".into() } else { "Nothing copied.".into() }),
            None,
        );
    }

    fn google_signin(&mut self) {
        let _ = self.new_tab(Target::Url("https://accounts.google.com/AccountChooser".into()));
    }

    fn google_detect(&mut self) {
        let _ = self.new_tab(Target::Url("https://myaccount.google.com/".into()));
        self.google_detect_tab = self.tabs.last().map(|t| t.id);
        let msg = serde_json::to_string("Loading your Google account…").unwrap_or_else(|_| "\"Loading your Google account…\"".into());
        let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
    }

    fn detect_google_account(&mut self, id: usize) {
        let Some(view) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) else {
            return;
        };
        #[cfg(target_os = "windows")]
        {
            use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
            use wry::WebViewExtWindows;
            use windows::core::HSTRING;

            let proxy = self.proxy.clone();
            let controller = view.controller();
            unsafe {
                if let Ok(core) = controller.CoreWebView2() {
                    let method = HSTRING::from("Runtime.evaluate");
                    let expr = r#"JSON.stringify({text:document.body?document.body.innerText.slice(0,6000):'',avatar:(document.body?(document.body.innerHTML.match(/https:\/\/lh3\.googleusercontent\.com\/[^"'<> ]+/)||[])[0]||'':''})"#;
                    let params = HSTRING::from(format!(
                        r#"{{"expression":{},"returnByValue":true}}"#,
                        serde_json::to_string(expr).unwrap_or_else(|_| "\"\"".into())
                    ));
                    let _ = core.CallDevToolsProtocolMethod(
                        &method,
                        &params,
                        &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, result| {
                            let _ = proxy.send_event(UserEvent::GoogleAccountDetected(result));
                            Ok(())
                        })),
                    );
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = view;
            let msg = serde_json::to_string("Could not probe the page on this platform").unwrap_or_default();
            let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
        }
    }

    fn apply_google_account(&mut self, raw_json: &str) {
        let inner = serde_json::from_str::<serde_json::Value>(raw_json)
            .ok()
            .and_then(|v| v.get("result").and_then(|r| r.get("value")).and_then(|x| x.as_str()).map(|s| s.to_string()))
            .unwrap_or_default();
        let inner_json = serde_json::from_str::<serde_json::Value>(&inner).ok();
        let text = inner_json
            .as_ref()
            .and_then(|v| v.get("text").and_then(|x| x.as_str()))
            .unwrap_or(&inner)
            .to_string();
        let avatar = inner_json
            .as_ref()
            .and_then(|v| v.get("avatar").and_then(|x| x.as_str()))
            .unwrap_or("")
            .to_string();
        match extract_email(&text) {
            Some(email) => {
                let local = email.split('@').next().unwrap_or_default().to_string();
                let words: Vec<String> = local
                    .split(['.', '_', '-'])
                    .filter(|w| !w.is_empty())
                    .map(|w| {
                        let mut cs = w.chars();
                        match cs.next() {
                            Some(first) => first.to_uppercase().chain(cs.by_ref()).collect(),
                            None => String::new(),
                        }
                    })
                    .collect();
                if self.profile.google_name.trim().is_empty() && !words.is_empty() {
                    self.profile.google_name = words.join(" ");
                }
                self.profile.google_email = email;
                if !avatar.trim().is_empty() {
                    self.profile.google_avatar_url = avatar;
                }
                self.profile.save();
                self.sync_ui();
                let who = self.profile.google_email.clone();
                let msg = serde_json::to_string(&format!("Signed in as {who}")).unwrap_or_else(|_| "\"Google account detected\"".into());
                let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
                if self.overlay_open && self.overlay_mode == "settings" {
                    self.show_settings_panel();
                }
            }
            None => {
                let msg = serde_json::to_string("Not signed in yet — sign in on the page, then press Detect again.").unwrap_or_else(|_| "\"Not signed in\"".into());
                let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
            }
        }
    }

    fn show_account_panel(&mut self) {
        if !self.open_overlay("account") {
            return;
        }
        if self.account_json.is_empty() {
            return;
        }
        let lit = serde_json::to_string(&self.account_json).unwrap_or_default();
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script(&format!("accountPanel(JSON.parse({lit}));"));
        }
    }

    fn show_menu_panel(&mut self) {
        if !self.open_overlay("menu") {
            return;
        }
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script("menu()");
        }
    }

    fn show_settings_panel(&mut self) {
        if !self.open_overlay("settings") {
            return;
        }
        let (_, _, bg, bg2, _) = theme_def(&self.profile.theme);
        let themes: Vec<serde_json::Value> = THEMES
            .iter()
            .map(|t| {
                serde_json::json!({
                    "id": t.0, "name": t.1, "accent": t.2, "accent2": t.3, "bg": t.4, "bg2": t.5
                })
            })
            .collect();
        if let Some(v) = self.overlay.as_ref() {
            let state = serde_json::json!({
                "accent": self.profile.accent_color,
                "theme": self.profile.theme,
                "themes": themes,
                "bg": bg,
                "bg2": bg2,
                "googleName": self.profile.google_name,
                "googleEmail": self.profile.google_email,
                "dark": self.profile.dark_mode,
                "maxLive": self.profile.max_live_tabs,
                "suspendAfter": self.profile.suspend_after_min,
                "extremeRamSaver": self.profile.extreme_ram_saver,
                "suspendOnNewTab": self.profile.suspend_on_new_tab,
                "searchEngine": self.profile.search_engine,
                "homepage": self.profile.homepage,
                "startupBehavior": self.profile.startup_behavior,
                "blockTrackers": self.profile.block_trackers,
                "httpsOnly": self.profile.https_only,
                "doNotTrack": self.profile.do_not_track,
                "blockPopups": self.profile.block_popups,
                "clearOnExit": self.profile.clear_on_exit,
                "smoothScrolling": self.profile.enable_smooth_scrolling,
                "preloadPages": self.profile.preload_pages,
                "textScale": self.profile.text_scale,
                "hardwareAcceleration": self.profile.hardware_acceleration,
                "spellCheck": self.profile.enable_spell_check,
                "fontFamily": self.profile.font_family,
                "showBookmarksBar": self.profile.show_bookmarks_bar,
                "customUserAgent": self.profile.custom_user_agent,
                "shieldsEnabled": self.profile.shields_enabled,
                "shieldsAdblockMode": self.profile.shields_adblock_mode,
                "shieldsYoutubeAdblock": self.profile.shields_youtube_adblock,
                "shieldsCookieBlock": self.profile.shields_cookie_block,
                "shieldsFingerprintBlock": self.profile.shields_fingerprint_block,
                "shieldsTotalBlocked": self.profile.shields_total_blocked,
                "version": APP_VERSION
            });
            let json = serde_json::to_string(&state).unwrap_or_else(|_| "{}".into());
            let _ = v.evaluate_script(&format!("settings({json})"));
        }
    }

    fn apply_theme(&mut self) {
        let (palette_accent, accent2, bg, bg2, _) = theme_def(&self.profile.theme);
        let light = is_light_theme(&self.profile.theme);
        if self.profile.accent_color.is_empty() {
            self.profile.accent_color = palette_accent.to_string();
        }
        let accent = self.profile.accent_color.clone();
        if let Some(v) = self.overlay.as_ref() {
            let theme = serde_json::json!({
                "accent": accent, "accent2": accent2, "bg": bg, "bg2": bg2, "light": light
            });
            let _ = v.evaluate_script(&format!("applyTheme({theme});"));
        }
        let js = format!(
            "try{{var s=document.documentElement.style;s.setProperty('--accent','{accent}');s.setProperty('--accent2','{accent2}');s.setProperty('--bg','{bg}');s.setProperty('--bg2','{bg2}');document.body&&document.body.classList.toggle('light',{light});}}catch(e){{}}"
        );
        for t in &self.tabs {
            if t.html.is_some() {
                if let Some(v) = t.view.as_ref() {
                    let _ = v.evaluate_script(&js);
                }
            }
        }
        self.sync_ui();
    }

    fn show_shields_panel(&mut self) {
        if !self.open_overlay("shields") {
            return;
        }
        let blocked_now = self.active_tab().map(|t| t.shields_blocked).unwrap_or(0);
        let site_url = self.active_tab().map(|t| t.url.clone()).unwrap_or_default();
        if let Some(v) = self.overlay.as_ref() {
            let state = serde_json::json!({
                "url": site_url,
                "blockedNow": blocked_now,
                "totalBlocked": self.profile.shields_total_blocked,
                "enabled": self.profile.shields_enabled,
                "adblockMode": self.profile.shields_adblock_mode,
                "youtube": self.profile.shields_youtube_adblock,
                "cookies": self.profile.shields_cookie_block,
                "fingerprint": self.profile.shields_fingerprint_block,
                "https": self.profile.https_only,
            });
            let json = serde_json::to_string(&state).unwrap_or_else(|_| "{}".into());
            let _ = v.evaluate_script(&format!("shieldsPanel({json})"));
        }
    }

    fn show_history_panel(&mut self) {
        if !self.open_overlay("history") {
            return;
        }
        let items: Vec<serde_json::Value> = self.profile.history.iter().rev().take(100).map(|h| serde_json::json!({
            "title": h.title, "url": h.url, "ts": h.ts
        })).collect();
        let data = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script(&format!("historyPanel({data})"));
        }
    }

    fn show_bookmarks_panel(&mut self) {
        if !self.open_overlay("bookmarks") {
            return;
        }
        let items: Vec<serde_json::Value> = self
            .profile
            .bookmarks
            .iter()
            .enumerate()
            .rev()
            .map(|(i, b)| {
                serde_json::json!({
                    "index": i,
                    "title": b.title,
                    "url": b.url,
                    "ts": b.ts,
                })
            })
            .collect();
        let data = serde_json::to_string(&items).unwrap_or_else(|_| "[]".into());
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script(&format!("bookmarksPanel({data})"));
        }
    }

    fn show_site_info_panel(&mut self) {
        if !self.open_overlay("site-info") {
            return;
        }
        let (url, is_secure, scheme, host) = match self.active_tab() {
            Some(t) => {
                let url = t.url.clone();
                let (scheme, host) = match url.split_once("://") {
                    Some((s, rest)) => (
                        s.to_ascii_lowercase(),
                        rest.split(['/', '?', '#']).next().unwrap_or("").to_string(),
                    ),
                    None => ("arther".to_string(), "New tab".to_string()),
                };
                let is_secure = url.starts_with("https://");
                (url, is_secure, scheme, host)
            }
            None => (String::new(), false, "arther".into(), "New tab".into()),
        };
        let state = serde_json::json!({
            "url": url,
            "secure": is_secure,
            "scheme": scheme,
            "host": host,
            "shieldsBlocked": self.active_tab().map(|t| t.shields_blocked).unwrap_or(0),
        });
        let json = serde_json::to_string(&state).unwrap_or_else(|_| "{}".into());
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script(&format!("siteInfoPanel({json})"));
        }
    }

    fn show_downloads(&mut self) {
        if !self.open_overlay("downloads") {
            return;
        }
        let data = self.downloads_json();
        if let Some(v) = self.overlay.as_ref() {
            let _ = v.evaluate_script(&format!("downloads({data})"));
        }
    }

    fn pick_data_folder(&mut self) {
        let cur = store::data_dir();
        let picked = tinyfiledialogs::select_folder_dialog(
            "Choose where ARther keeps its data",
            &cur.display().to_string(),
        );
        if let Some(p) = picked {
            if p.is_empty() {
                return;
            }
            let target = PathBuf::from(p).join("ARther");
            let msg = match store::set_custom_data_dir(&target) {
                Ok(()) => format!(
                    "Data folder set to:\n{}\n\nRestart ARther to use it. Your settings and vault were copied. Cookies and logins start fresh there.",
                    target.display()
                ),
                Err(e) => format!("Could not use that folder: {e}"),
            };
            tinyfiledialogs::message_box_ok("ARther", &msg, tinyfiledialogs::MessageBoxIcon::Info);
        }
    }

    fn pick_downloads(&mut self) {
        let cur = self.current_download_dir();
        let picked =
            tinyfiledialogs::select_folder_dialog("Choose download folder", &cur.display().to_string());
        if let Some(p) = picked {
            if !p.is_empty() {
                self.set_download_dir(PathBuf::from(p));
            }
        }
    }

    fn find_in_page(&mut self, text: &str, forward: bool) {
        let text = text.trim();
        self.last_find = text.to_string();
        if text.is_empty() {
            self.eval_active("window.getSelection().removeAllRanges()");
            return;
        }
        let esc = js_escape(text);
        let js = if forward {
            format!("window.find(\"{esc}\",false,false,true,false,false,false)")
        } else {
            format!("window.find(\"{esc}\",false,true,true,false,false,false)")
        };
        self.eval_active(&js);
    }

    fn map_menu(&self, id: &str) -> Option<Action> {
        match id {
            "new_tab" => Some(Action::NewTab),
            "address" => Some(Action::Address),
            "search" => Some(Action::Search),
            "find" => Some(Action::Find),
            "find_next" => Some(Action::FindNext),
            "find_prev" => Some(Action::FindPrev),
            "close_tab" => Some(Action::CloseTab),
            "reopen" => Some(Action::ReopenClosed),
            "mute" => Some(Action::Mute(self.active)),
            "pin" => Some(Action::Pin(self.active)),
            "suspend_now" => Some(Action::SuspendAllOthers),
            "duplicate" => Some(Action::Duplicate(self.active)),
            "detach" => Some(Action::DetachTab(self.active)),
            "close_others" => Some(Action::CloseOthers(self.active)),
            "back" => Some(Action::Back),
            "forward" => Some(Action::Forward),
            "reload" => Some(Action::Reload),
            "source" => Some(Action::Source),
            "devtools" => Some(Action::Devtools),
            "zoom_in" => Some(Action::ZoomIn),
            "zoom_out" => Some(Action::ZoomOut),
            "zoom_reset" => Some(Action::ZoomReset),
            "toggle_bm_bar" => Some(Action::ToggleBookmarksBar),
            "fullscreen" => Some(Action::Fullscreen),
            "bookmark" => Some(Action::Bookmark),
            "history" => Some(Action::OpenHistory),
            "bookmarks" => Some(Action::OpenBookmarks),
            "downloads" => Some(Action::OpenDownloads),
            "passwords" => Some(Action::OpenPasswords),
            "extensions" => Some(Action::OpenExtensions),
            "pick_downloads" => Some(Action::PickDownloads),
            "hist_clear" => Some(Action::HistoryClear),
            "clear_data" => Some(Action::ClearData),
            "clear_cookies" => Some(Action::ClearCookies),
            "restore" => Some(Action::ToggleRestore),
            "print" => Some(Action::Print),
            "screenshot" => Some(Action::Screenshot),
            "shields" => Some(Action::OpenShields),
            "settings" => Some(Action::OpenSettings),
            "about" => Some(Action::OpenAbout),
            "exit" => Some(Action::Quit),
            other => {
                if let Some(rest) = other.strip_prefix("tab_") {
                    rest.parse::<usize>().ok().map(Action::SelectTab)
                } else if let Some(rest) = other.strip_prefix("bm_") {
                    rest.parse::<usize>()
                        .ok()
                        .and_then(|i| self.bm_urls.get(i).cloned())
                        .map(Action::Go)
                } else if let Some(rest) = other.strip_prefix("hist_") {
                    rest.parse::<usize>()
                        .ok()
                        .and_then(|i| self.hist_urls.get(i).cloned())
                        .map(Action::Go)
                } else if let Some(rest) = other.strip_prefix("susp_") {
                    rest.parse::<u32>().ok().map(Action::SetSuspend)
                } else if let Some(rest) = other.strip_prefix("max_") {
                    rest.parse::<u32>().ok().map(Action::SetMaxLive)
                } else {
                    None
                }
            }
        }
    }

    fn run(&mut self, a: Action) {
        match a {
            Action::NewTab => {
                let _ = self.new_tab(Target::Html(new_tab_html(&self.profile)));
            }
            Action::Address => {
                let _ = self.toolbar.evaluate_script("document.getElementById('url').focus();document.getElementById('url').select();");
            }
            Action::Search => {
                let _ = self.toolbar.evaluate_script("document.getElementById('url').focus();document.getElementById('url').value='? ';");
            }
            Action::Find => {
                let _ = self.toolbar.evaluate_script("window.toggleFindBar && window.toggleFindBar(true);");
            }
            Action::FindNext => self.find_in_page(&self.last_find.clone(), true),
            Action::FindPrev => self.find_in_page(&self.last_find.clone(), false),
            Action::Go(url) => self.navigate(url),
            Action::SelectTab(i) => {
                if let Some(id) = self.tabs.get(i).map(|t| t.id) {
                    self.select(id);
                }
            }
            Action::NextTab => self.cycle(false),
            Action::PrevTab => self.cycle(true),
            Action::CloseTab => {
                let id = self.active;
                let _ = self.close(id);
            }
            Action::CloseTabAt(idx) => {
                if let Some(tab) = self.tabs.get(idx) {
                    let id = tab.id;
                    let _ = self.close(id);
                }
            }
            Action::CloseOthers(id) => {
                let _ = self.close_others(id);
            }
            Action::CloseTabsToRight(id) => {
                let _ = self.close_tabs_to_right(id);
            }
            Action::ReopenClosed => {
                let _ = self.reopen_closed();
            }
            Action::Bookmark => self.toggle_bookmark(),

            Action::Mute(id) => {
                let id = if id == usize::MAX { self.active } else { id };
                self.toggle_mute(id);
            }
            Action::Pin(id) => self.toggle_pin(id),
            Action::SuspendAllOthers => self.suspend_all_others(),
            Action::Duplicate(id) => {
                let _ = self.duplicate(id);
            }
            Action::DetachTab(id) => {

                let url = self.tabs.iter().find(|t| t.id == id).map(|t| t.url.clone());
                if let Some(url) = url {
                    if let Ok(exe) = std::env::current_exe() {
                        let spawned = std::process::Command::new(exe).arg(format!("--url={url}")).spawn().is_ok();
                        if spawned {
                            let _ = self.close(id);
                        }
                    }
                }
            }
            Action::Back => self.eval_active("window.history.go(-1)"),
            Action::Forward => self.eval_active("window.history.go(1)"),
            Action::Reload => self.reload_active(),
            Action::Source => self.show_source(),
            Action::Devtools => self.toggle_devtools(),
            Action::ZoomIn => self.zoom_active(1.1),
            Action::ZoomOut => self.zoom_active(1.0 / 1.1),
            Action::ZoomReset => self.zoom_reset(),
            Action::ToggleBookmarksBar => {
                self.profile.show_bookmarks_bar = !self.profile.show_bookmarks_bar;
                self.profile.save();
                self.layout();
                self.sync_ui();
            }
            Action::OpenHistory => self.toggle_panel("history"),
            Action::OpenBookmarks => self.toggle_panel("bookmarks"),
            Action::OpenShields => self.toggle_panel("shields"),
            Action::OpenSettings => self.toggle_panel("settings"),
            Action::ClosePanel => self.hide_overlay(),
            Action::Fullscreen => self.toggle_fullscreen(),
            Action::ExitFullscreen => {
                if self.page_fullscreen {
                    self.exit_page_fullscreen();
                } else if self.fullscreen {
                    self.set_native_fullscreen(false);
                }
            }
            Action::HistoryClear => {
                self.profile.clear_history();
                self.sync_ui();
            }
            Action::ClearData => self.clear_browsing_data(),
            Action::ClearCookies => self.clear_cookies(),
            Action::Print => self.print_page(),
            Action::Screenshot => self.screenshot(),
            Action::OpenAbout => self.show_about(),
            Action::OpenDownloads => self.toggle_panel("downloads"),
            Action::PickDownloads => self.pick_downloads(),
            Action::OpenPasswords => self.toggle_panel("passwords"),
            Action::OpenExtensions => self.toggle_panel("extensions"),
            Action::SetSuspend(n) => {
                self.profile.suspend_after_min = n;
                self.profile.save();
                self.sync_ui();
            }
            Action::SetMaxLive(n) => {
                self.profile.max_live_tabs = n.max(1);
                self.profile.save();
                self.enforce_cap();
                self.sync_ui();
            }
            Action::ToggleRestore => {
                self.profile.restore_session = !self.profile.restore_session;
                self.profile.save();
                self.sync_ui();
            }
            Action::Quit => {
                if self.profile.clear_on_exit {
                    self.clear_browsing_data();
                }
                self.save_session();
                self.profile.save();
                std::process::exit(0);
            }
        }
    }

    #[cfg(target_os = "windows")]
    fn show_tab_context_menu(&mut self, x: f64, y: f64, index: usize) {
        use tao::platform::windows::WindowExtWindows;
        #[link(name = "user32")]
        extern "system" {
            fn CreatePopupMenu() -> isize;
            fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
            fn DestroyMenu(menu: isize) -> i32;
            fn TrackPopupMenu(
                menu: isize,
                flags: u32,
                x: i32,
                y: i32,
                reserved: i32,
                hwnd: isize,
                rect: *const (),
            ) -> i32;
            fn ClientToScreen(hwnd: isize, point: *mut Point) -> i32;
        }
        #[repr(C)]
        struct Point { x: i32, y: i32 }

        let id = self.tabs.get(index).map(|t| t.id).unwrap_or(self.active);
        let labels: [&str; 8] = [
            "Extensions", "New tab", "Reload tab", "Duplicate tab",
            "Pin tab", "Mute tab", "Close tab", "Close other tabs",
        ];
        let cmd;
        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 { return; }
            for (i, label) in labels.iter().enumerate() {
                let wide: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
                AppendMenuW(menu, 0x0000, i + 1, wide.as_ptr());
            }
            let mut pt = Point { x: x.round() as i32, y: y.round() as i32 };
            ClientToScreen(self.window.hwnd(), &mut pt as *mut Point);
            cmd = TrackPopupMenu(menu, 0x0100, pt.x, pt.y, 0, self.window.hwnd(), std::ptr::null());
            DestroyMenu(menu);
        }
        let action = match cmd {
            1 => Some(Action::OpenExtensions),
            2 => Some(Action::NewTab),
            3 => Some(Action::Reload),
            4 => Some(Action::Duplicate(id)),
            5 => Some(Action::Pin(id)),
            6 => Some(Action::Mute(id)),
            7 => Some(Action::CloseTabAt(id)),
            8 => Some(Action::CloseOthers(id)),
            _ => None,
        };
        if let Some(a) = action { self.run(a); }
    }

    #[cfg(not(target_os = "windows"))]
    fn show_tab_context_menu(&mut self, _x: f64, _y: f64, _index: usize) {}

    fn handle_toolbar(&mut self, message: &str) {
        let v = match serde_json::from_str::<serde_json::Value>(message) {
            Ok(value) => value,
            Err(err) => {
                eprintln!("[ARther IPC] invalid message: {err}; body={message:?}");
                return;
            }
        };
        let action = v.get("action").and_then(|x| x.as_str()).unwrap_or("");
        if action.is_empty() {
            return;
        }

        if let Some(mode) = panel_mode_for_action(action) {
            if let (Some(ax), Some(ay)) = (
                v.get("ax").and_then(|x| x.as_f64()),
                v.get("ay").and_then(|x| x.as_f64()),
            ) {
                self.panel_anchors.insert(mode.to_string(), (ax, ay));
            }
        }
        eprintln!("[ARther toolbar] action={action}");
        if action == "tab-context" {
            let x = v.get("x").and_then(|n| n.as_f64()).unwrap_or(0.0);
            let y = v.get("y").and_then(|n| n.as_f64()).unwrap_or(0.0);
            let index = v.get("index").and_then(|n| n.as_u64()).unwrap_or(0) as usize;
            self.show_tab_context_menu(x, y, index);
            return;
        }
        match action {
            "omnibox-expand" => {  }
            "ui-ready" => {

                self.last_toolbar_state.clear();
                self.sync_ui();
                self.push_pinned_extensions();
            }
            "new-tab" => {
                match self.new_tab(Target::Html(new_tab_html(&self.profile))) {
                    Ok(()) => {
                        self.layout();
                        self.sync_ui();
                    }
                    Err(err) => {
                        eprintln!("[ARther] failed to create new tab: {err}");
                        self.toast("Couldn't create a new tab. Check the app log for details.");
                    }
                }
            }
            "back" => self.run(Action::Back),
            "forward" => self.run(Action::Forward),
            "reload" => self.run(Action::Reload),
            "bookmark" => self.run(Action::Bookmark),
            "print" => self.run(Action::Print),
            "about" => self.run(Action::OpenAbout),
            "shields" => self.toggle_panel("shields"),
            "history" => self.toggle_panel("history"),
            "bookmarks" => self.toggle_panel("bookmarks"),
            "site-info" => self.toggle_panel("site-info"),
            "toggle-bm-bar" => self.run(Action::ToggleBookmarksBar),
            "fullscreen" => self.run(Action::Fullscreen),
            "go-home" => {

                if !self.profile.homepage.trim().is_empty() {
                    let url = normalize(&self.profile.homepage, &self.profile.search_engine);
                    self.run(Action::Go(url));
                } else if self.active_tab().map_or(false, |t| t.view.is_some()) {

                    let html = new_tab_html(&self.profile);
                    if let Some(v) = self.active_tab().and_then(|t| t.view.as_ref()) {
                        let _ = v.load_html(&html);
                    }
                    if let Some(tab) = self.tab_mut(self.active) {
                        tab.url.clear();
                        tab.html = Some(html);
                        tab.title = "New tab".into();
                        tab.loading = false;
                        tab.shields_blocked = 0;
                    }
                    self.sync_ui();
                } else {
                    let html = new_tab_html(&self.profile);
                    let target = Target::Html(html.clone());
                    if let Ok(view) = self.build_view(&target, self.active) {
                        if let Some(tab) = self.tab_mut(self.active) {
                            tab.view = Some(view);
                            tab.url.clear();
                            tab.html = Some(html);
                            tab.title = "New tab".into();
                            tab.loading = false;
                            tab.shields_blocked = 0;
                        }
                        self.show_active();
                        self.layout();
                        self.sync_ui();
                    }
                }
            }
            "go" => {
                if let Some(value) = v.get("value").and_then(|x| x.as_str()) {
                    let url = normalize(value, &self.profile.search_engine);
                    self.navigate(url);
                }
            }
            "select-tab" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    if let Some(tab) = self.tabs.get(index as usize) { self.select(tab.id); }
                }
            }
            "close-tab" => self.run(Action::CloseTab),
            "close-tab-at" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    self.run(Action::CloseTabAt(index as usize));
                }
            }
            "pin-tab" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    if let Some(tab) = self.tabs.get(index as usize) { self.run(Action::Pin(tab.id)); }
                } else {
                    self.run(Action::Pin(self.active));
                }
            }
            "mute-tab" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    if let Some(tab) = self.tabs.get(index as usize) { self.run(Action::Mute(tab.id)); }
                } else {
                    self.run(Action::Mute(self.active));
                }
            }
            "detach-tab" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    if let Some(tab) = self.tabs.get(index as usize) { self.run(Action::DetachTab(tab.id)); }
                } else {
                    self.run(Action::DetachTab(self.active));
                }
            }
            "open-account-window" | "open-private-window" => {

                let kind = v.get("action").and_then(|x| x.as_str()).unwrap_or("");
                let id: String = v.get("account").and_then(|x| x.as_str()).unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect();
                if let Ok(exe) = std::env::current_exe() {
                    let mut cmd = std::process::Command::new(exe);
                    if kind == "open-private-window" {
                        cmd.arg("--private");
                    } else if !id.is_empty() {
                        cmd.arg(format!("--profile={id}"));
                    }
                    cmd.arg("--url=");
                    let _ = cmd.spawn();
                }
            }
            "duplicate-tab" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    if let Some(tab) = self.tabs.get(index as usize) { self.run(Action::Duplicate(tab.id)); }
                } else {
                    self.run(Action::Duplicate(self.active));
                }
            }
            "close-others" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    if let Some(tab) = self.tabs.get(index as usize) { self.run(Action::CloseOthers(tab.id)); }
                } else {
                    self.run(Action::CloseOthers(self.active));
                }
            }
            "close-to-right" => {
                if let Some(index) = v.get("index").and_then(|x| x.as_u64()) {
                    if let Some(tab) = self.tabs.get(index as usize) { self.run(Action::CloseTabsToRight(tab.id)); }
                }
            }
            "panel-ready" => {
                self.overlay_ready = true;
                let pending = self.pending_panel.take();
                if self.overlay_open {
                    let mode = pending.unwrap_or_else(|| self.overlay_mode.clone());
                    self.show_panel(&mode);
                }
            }
            "set-theme" => {
                if let Some(id) = v.get("theme").and_then(|x| x.as_str()) {
                    if THEMES.iter().any(|t| t.0 == id) {
                        self.profile.theme = id.to_string();
                        let (accent, _, _, _, _) = theme_def(id);
                        self.profile.accent_color = accent.to_string();
                        self.profile.dark_mode = !is_light_theme(id);
                        self.profile.save();
                        self.apply_theme();
                        self.show_settings_panel();
                    }
                }
            }
            "set-accent" => {
                if let Some(color) = v.get("accent").and_then(|x| x.as_str()) {
                    if color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit()) {
                        self.profile.accent_color = color.to_string();
                        self.profile.save();
                        self.apply_theme();
                    }
                }
            }
            "passwords" => self.toggle_panel("passwords"),
            "extensions" => self.toggle_panel("extensions"),
            "ext-load" => self.load_unpacked_extension(),
            "ext-crx" => self.pick_crx_file(),
            "ext-open" => {
                if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
                    self.open_extension_gui(id);
                }
            }
            "ext-install" => {
                let input = v.get("value").and_then(|x| x.as_str()).unwrap_or("");
                self.install_store_extension(input, "");
            }
            "ext-remove" => {
                if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
                    if let Err(err) = request_remove_extension(&self.toolbar, self.proxy.clone(), id) {
                        self.toast(&err);
                    }
                }
            }
            "ext-toggle" => {
                if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
                    let enable = v.get("enable").and_then(|x| x.as_bool()).unwrap_or(true);
                    if let Err(err) = request_toggle_extension(&self.toolbar, self.proxy.clone(), id, enable) {
                        self.toast(&err);
                    }
                }
            }
            "ext-pin" => {
                if let Some(id) = v.get("id").and_then(|x| x.as_str()) {
                    let pinned = v.get("pinned").and_then(|x| x.as_bool()).unwrap_or(false);
                    let current = self
                        .profile
                        .extensions
                        .iter()
                        .find(|e| e.id == id)
                        .map(|e| (e.pinned, e.path.is_empty()))
                        .unwrap_or((false, true));
                    if current.1 {
                        self.toast("Built-in extensions cannot be pinned");
                    } else if current.0 != pinned {
                        if pinned
                            && self
                                .profile
                                .extensions
                                .iter()
                                .filter(|e| e.pinned)
                                .count()
                                >= 5
                        {
                            self.toast("Up to 5 pinned extensions");
                        } else if let Some(ext) = self.profile.extensions.iter_mut().find(|e| e.id == id) {
                            ext.pinned = pinned;
                            self.profile.save();
                            self.render_extensions_panel();
                            self.push_pinned_extensions();
                        }
                    }
                }
            }
            "vault-create" => self.vault_create(
                v.get("password").and_then(|x| x.as_str()).unwrap_or(""),
                v.get("recovery").and_then(|x| x.as_bool()).unwrap_or(false),
            ),
            "vault-unlock" => self.vault_unlock(
                v.get("password").and_then(|x| x.as_str()).unwrap_or(""),
                v.get("recovery").and_then(|x| x.as_bool()).unwrap_or(false),
            ),
            "vault-add" => self.vault_add(&v),
            "vault-update" => self.vault_update(&v),
            "vault-delete" => {
                if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
                    self.vault_delete(id);
                }
            }
            "vault-copy" => {
                if let Some(id) = v.get("id").and_then(|x| x.as_u64()) {
                    let field = v.get("field").and_then(|x| x.as_str()).unwrap_or("password").to_string();
                    self.vault_copy(id, &field);
                }
            }
            "vault-copy-recovery" => {
                if let Some(key) = self.pending_recovery.take() {
                    copy_to_clipboard(&key);
                    self.render_passwords(Some("Recovery key copied.".into()), None);
                }
            }
            "vault-lock" => {
                self.vault = None;
                self.render_passwords(Some("Vault locked.".into()), None);
            }
            "google-signin" => self.google_signin(),
            "google-detect" => self.google_detect(),
            "save-google" => {
                if let Some(name) = v.get("name").and_then(|x| x.as_str()) {
                    self.profile.google_name = name.trim().to_string();
                }
                if let Some(email) = v.get("email").and_then(|x| x.as_str()) {
                    self.profile.google_email = email.trim().to_string();
                }
                self.profile.save();
                self.sync_ui();
                self.show_settings_panel();
            }
            "google-account" => {
                if self.profile.google_email.trim().is_empty() {
                    self.show_settings_panel();
                } else {
                    let _ = self.new_tab(Target::Url("https://mail.google.com/".into()));
                }
            }
            "set-identity" => {

                let ident = v.get("identity").and_then(|x| x.as_str()).unwrap_or("");
                let proxy = v.get("proxy").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
                let valid = serde_json::from_str::<serde_json::Value>(ident)
                    .map(|j| j.is_object())
                    .unwrap_or(false);
                let on = valid
                    && serde_json::from_str::<serde_json::Value>(ident)
                        .ok()
                        .and_then(|j| j.get("on").and_then(|x| x.as_bool()))
                        .unwrap_or(false);
                self.profile.identity_json = if on { ident.to_string() } else { String::new() };
                let proxy_ok = proxy.is_empty()
                    || ["http://", "https://", "socks4://", "socks5://"].iter().any(|p| proxy.starts_with(p));
                if proxy_ok && !proxy.contains('"') && !proxy.contains(' ') {
                    self.profile.proxy_url = proxy;
                }
                self.profile.save();
                self.toast("Identity saved. Reload open pages. Proxy and header changes apply after restart.");
            }
            "open-settings" | "settings" => self.toggle_panel("settings"),
            "menu" => self.toggle_panel("menu"),
            "bar-expand" => {
                let h = v.get("h").and_then(|x| x.as_f64()).unwrap_or(0.0);
                let room = (logical(&self.window).height - self.toolbar_height()).max(0.0);
                self.chrome_extra = (h - self.toolbar_height()).clamp(0.0, room);
                self.layout();
                raise_webview(self.chrome_hwnd);
            }
            "bar-collapse" => {
                self.chrome_extra = 0.0;
                self.layout();
            }
            "account" => {
                if let Some(d) = v.get("data").and_then(|x| x.as_str()) {
                    self.account_json = d.to_string();
                }
                self.toggle_panel("account");
            }
            "account-save" => {
                if let Some(d) = v.get("data").and_then(|x| x.as_str()) {
                    if serde_json::from_str::<serde_json::Value>(d).is_ok() {
                        self.account_json = d.to_string();
                        let lit = serde_json::to_string(d).unwrap_or_default();
                        let _ = self.toolbar.evaluate_script(&format!(
                            "window.__arAcctSet&&window.__arAcctSet(JSON.parse({lit}));"
                        ));
                    }
                }
            }
            "close-panel" => self.hide_overlay(),
            "dismiss-panels" => {
                if self.overlay_open {
                    self.hide_overlay();
                }
            }
            "downloads" => self.toggle_panel("downloads"),
            "pick-downloads" => self.pick_downloads(),
            "pick-data-folder" => self.pick_data_folder(),
            "find-text" => {
                if let Some(txt) = v.get("text").and_then(|x| x.as_str()) {
                    let forward = v.get("forward").and_then(|x| x.as_bool()).unwrap_or(true);
                    self.find_in_page(txt, forward);
                }
            }
            "find-next" => self.find_in_page(&self.last_find.clone(), true),
            "find-prev" => self.find_in_page(&self.last_find.clone(), false),
            "zoom-reset" => self.run(Action::ZoomReset),
            "toggle-shields-enabled" => {
                self.profile.shields_enabled = !self.profile.shields_enabled;
                self.profile.save();
                self.sync_ui();
                self.show_shields_panel();
            }
            "toggle-https-only" => {
                self.profile.https_only = !self.profile.https_only;
                self.profile.save();
                self.show_shields_panel();
            }
            "toggle-shields-youtube" => {
                self.profile.shields_youtube_adblock = !self.profile.shields_youtube_adblock;
                self.profile.save();
                self.show_shields_panel();
            }
            "toggle-shields-cookie" => {
                self.profile.shields_cookie_block = !self.profile.shields_cookie_block;
                self.profile.save();
                self.show_shields_panel();
            }
            "toggle-shields-fingerprint" => {
                self.profile.shields_fingerprint_block = !self.profile.shields_fingerprint_block;
                self.profile.save();
                self.show_shields_panel();
            }
            "bookmark-delete" => {
                if let Some(url) = v.get("url").and_then(|x| x.as_str()) {
                    self.profile.remove_bookmark(url);
                    self.sync_ui();
                    self.show_bookmarks_panel();
                }
            }
            "bookmark-edit" => {
                let old = v.get("url").and_then(|x| x.as_str()).unwrap_or("");
                let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("");
                let new_url = v.get("newUrl").and_then(|x| x.as_str()).unwrap_or(old);
                if self.profile.update_bookmark(old, title, new_url) {
                    self.sync_ui();
                }
                self.show_bookmarks_panel();
            }
            "delete-history-item" => {
                if let Some(url) = v.get("url").and_then(|x| x.as_str()) {
                    let ts = v.get("ts").and_then(|x| x.as_u64()).unwrap_or(0);
                    self.profile.delete_history_item(url, ts);
                    self.show_history_panel();
                }
            }
            "clear-history-range" => {
                let hours = v.get("hours").and_then(|x| x.as_u64()).unwrap_or(0);
                self.profile.clear_history_range(hours);
                self.sync_ui();
                self.show_history_panel();
            }
            "save-settings" => {
                if let Some(color) = v.get("accent").and_then(|x| x.as_str()) {
                    if color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit()) {
                        self.profile.accent_color = color.to_string();
                    }
                }
                if let Some(theme_id) = v.get("theme").and_then(|x| x.as_str()) {
                    if THEMES.iter().any(|t| t.0 == theme_id) {
                        self.profile.theme = theme_id.to_string();
                    }
                }
                if let Some(dark) = v.get("dark").and_then(|x| x.as_bool()) { self.profile.dark_mode = dark; }
                if let Some(n) = v.get("max_live").and_then(|x| x.as_u64()) { self.profile.max_live_tabs = (n as u32).clamp(1, 10); }
                if let Some(b) = v.get("extreme_ram_saver").and_then(|x| x.as_bool()) { self.profile.extreme_ram_saver = b; }
                if let Some(n) = v.get("suspend").and_then(|x| x.as_u64()) { self.profile.suspend_after_min = (n as u32).min(60); }
                if let Some(b) = v.get("suspend_on_new_tab").and_then(|x| x.as_bool()) { self.profile.suspend_on_new_tab = b; }
                if let Some(e) = v.get("search_engine").and_then(|x| x.as_str()) { self.profile.search_engine = e.to_string(); }
                if let Some(h) = v.get("homepage").and_then(|x| x.as_str()) { self.profile.homepage = h.to_string(); }
                if let Some(s) = v.get("startup_behavior").and_then(|x| x.as_str()) { self.profile.startup_behavior = s.to_string(); }
                if let Some(b) = v.get("block_trackers").and_then(|x| x.as_bool()) { self.profile.block_trackers = b; }
                if let Some(b) = v.get("https_only").and_then(|x| x.as_bool()) { self.profile.https_only = b; }
                if let Some(b) = v.get("do_not_track").and_then(|x| x.as_bool()) { self.profile.do_not_track = b; }
                if let Some(b) = v.get("block_popups").and_then(|x| x.as_bool()) { self.profile.block_popups = b; }
                if let Some(b) = v.get("clear_on_exit").and_then(|x| x.as_bool()) { self.profile.clear_on_exit = b; }
                if let Some(b) = v.get("smooth_scrolling").and_then(|x| x.as_bool()) { self.profile.enable_smooth_scrolling = b; }
                if let Some(b) = v.get("preload_pages").and_then(|x| x.as_bool()) { self.profile.preload_pages = b; }
                if let Some(n) = v.get("text_scale").and_then(|x| x.as_u64()) { self.profile.text_scale = (n as u32).clamp(50, 200); }
                if let Some(b) = v.get("hardware_acceleration").and_then(|x| x.as_bool()) { self.profile.hardware_acceleration = b; }
                if let Some(b) = v.get("spell_check").and_then(|x| x.as_bool()) { self.profile.enable_spell_check = b; }
                if let Some(f) = v.get("font_family").and_then(|x| x.as_str()) { self.profile.font_family = f.to_string(); }
                if let Some(b) = v.get("show_bookmarks_bar").and_then(|x| x.as_bool()) { self.profile.show_bookmarks_bar = b; }
                if let Some(s) = v.get("google_name").and_then(|x| x.as_str()) { self.profile.google_name = s.trim().to_string(); }
                if let Some(s) = v.get("google_email").and_then(|x| x.as_str()) { self.profile.google_email = s.trim().to_string(); }
                if let Some(b) = v.get("shields_enabled").and_then(|x| x.as_bool()) { self.profile.shields_enabled = b; }
                if let Some(m) = v.get("shields_adblock_mode").and_then(|x| x.as_str()) { self.profile.shields_adblock_mode = m.to_string(); }
                if let Some(b) = v.get("shields_youtube_adblock").and_then(|x| x.as_bool()) { self.profile.shields_youtube_adblock = b; }
                if let Some(b) = v.get("shields_cookie_block").and_then(|x| x.as_bool()) { self.profile.shields_cookie_block = b; }
                if let Some(b) = v.get("shields_fingerprint_block").and_then(|x| x.as_bool()) { self.profile.shields_fingerprint_block = b; }
                self.profile.save();
                self.layout();
                self.enforce_cap_auto();
                self.apply_theme();
            }
            "open-download" | "reveal-download" => {
                if let Some(name) = v.get("name").and_then(|x| x.as_str()) {
                    let path = self
                        .active_downloads
                        .iter()
                        .map(|d| d.path.clone())
                        .chain(self.profile.downloads.iter().map(|d| PathBuf::from(&d.path)))
                        .find(|p| p.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false))
                        .unwrap_or_else(|| self.current_download_dir().join(name));
                    if path.exists() {
                        if action == "open-download" { open_file(&path); } else { reveal_file(&path); }
                    } else {

                        self.open_downloads();
                    }
                }
            }
            "open-download-folder" => self.open_downloads(),
            "download-pause" => {
                if let Some(url) = v.get("url").and_then(|x| x.as_str()) {
                    let _ = self.proxy.send_event(UserEvent::DownloadPause(url.to_string()));
                }
            }
            "download-resume" => {
                if let Some(url) = v.get("url").and_then(|x| x.as_str()) {
                    let _ = self.proxy.send_event(UserEvent::DownloadResume(url.to_string()));
                }
            }
            "download-cancel" => {
                if let Some(url) = v.get("url").and_then(|x| x.as_str()) {
                    let _ = self.proxy.send_event(UserEvent::DownloadCancel(url.to_string()));
                }
            }
            "download-copy" => {
                if let Some(url) = v.get("url").and_then(|x| x.as_str()) {
                    let _ = self.proxy.send_event(UserEvent::DownloadCopy(url.to_string()));
                }
            }
            "clear-data" => self.clear_browsing_data(),
            "clear-cookies" => self.clear_cookies(),
            _ => {}
        }
    }

    fn handle_page_ipc(&mut self, tab_id: usize, message: &str) {

        if message.contains("dismiss-panels") {
            if self.overlay_open {
                self.hide_overlay();
            }
            return;
        }
        if message.contains("page-fullscreen") {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(message) {
                if val.get("action").and_then(|x| x.as_str()) == Some("page-fullscreen") {
                    let on = val.get("active").and_then(|x| x.as_bool()).unwrap_or(false);
                    self.set_page_fullscreen(tab_id, on);
                }
            }
            return;
        }
        if message.contains("media-playing") {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(message) {
                if val.get("action").and_then(|x| x.as_str()) == Some("media-playing") {
                    let playing = val.get("playing").and_then(|x| x.as_bool()).unwrap_or(false);
                    if let Some(tab) = self.tab_mut(tab_id) {
                        tab.media_playing = playing;
                    }
                }
            }
            return;
        }
        if message.contains("arsenal-install") {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(message) {
                if let Some(id) = val.get("id").and_then(|x| x.as_str()) {
                    let query = val.get("query").and_then(|x| x.as_str()).unwrap_or("");
                    self.install_store_extension(id, query);
                }
            }
            return;
        }

        if !message.contains("shields-report") {
            return;
        }
        let Ok(val) = serde_json::from_str::<serde_json::Value>(message) else {
            return;
        };
        if val.get("action").and_then(|x| x.as_str()) != Some("shields-report") {
            return;
        }
        let Some(count) = val.get("count").and_then(|x| x.as_u64()) else {
            return;
        };
        let count = count.min(u32::MAX as u64) as u32;
        let mut delta = 0u64;
        let mut changed = false;
        if let Some(t) = self.tab_mut(tab_id) {
            if count >= t.shields_blocked {
                delta = (count - t.shields_blocked) as u64;
            } else {

                delta = count as u64;
            }
            if delta > 0 || count != t.shields_blocked {
                t.shields_blocked = count;
                changed = true;
            }
        }
        if !changed {
            return;
        }
        self.profile.increment_shields_blocked(delta);
        if tab_id == self.active {
            self.sync_ui();
        }
    }

    fn handle(&mut self, ev: UserEvent) {

        match &ev {
            UserEvent::SuspendTick | UserEvent::DownloadTick => {}
            _ => {
                self.last_input = Instant::now();
                memory::touch();
                memory::touch();
            },
        }
        match ev {
            UserEvent::Notice(message) => self.toast(&message),
            UserEvent::Toolbar(message) => self.handle_toolbar(&message),
            UserEvent::Menu(id) => {
                if let Some(a) = self.map_menu(&id) {
                    self.run(a);
                }
            }
            UserEvent::PageIpc(tab_id, message) => self.handle_page_ipc(tab_id, &message),
            UserEvent::Action(a) => self.run(a),
            UserEvent::Title(id, title) => {
                let mut changed = false;
                let url_for_history;
                if let Some(tab) = self.tab_mut(id) {
                    if tab.title != title {
                        tab.title = title.clone();
                        changed = true;
                    }
                    url_for_history = if changed && !tab.url.is_empty() && !tab.is_local() {
                        Some(tab.url.clone())
                    } else {
                        None
                    };
                } else {
                    url_for_history = None;
                }
                if let Some(u) = url_for_history {
                    self.profile.push_history(&u, &title);
                }

                if changed {
                    self.sync_ui();
                }
            }
            UserEvent::Location(id, url) => {

                let start_html = if url.is_empty() || url == "about:blank" {
                    Some(new_tab_html(&self.profile))
                } else {
                    None
                };
                if let Some(tab) = self.tab_mut(id) {
                    match start_html {
                        Some(html) => {
                            tab.url.clear();
                            tab.html = Some(html);
                            tab.title = "New tab".into();
                        }
                        None => {
                            tab.url = url;
                            if tab.url.starts_with("http://") || tab.url.starts_with("https://") {
                                tab.html = None;
                            }
                        }
                    }
                }
                if id == self.active {
                    self.enforce_cap_auto();
                }
                self.sync_ui();
            }
            UserEvent::LoadStart(id) => {
                if let Some(tab) = self.tab_mut(id) {
                    tab.loading = true;
                }

                if self.profile.shields_enabled {
                    if let Some(v) = self.tabs.iter().find(|t| t.id == id).and_then(|t| t.view.as_ref()) {
                        apply_webview2_adblock(v);
                    }
                }
                self.sync_ui();
            }
            UserEvent::LoadEnd(id, url) => {
                let mut track = false;
                if let Some(tab) = self.tab_mut(id) {
                    tab.loading = false;
                    if url.starts_with("http://") || url.starts_with("https://") {
                        tab.url = url;
                        tab.html = None;
                        track = true;
                    }
                    tab.last_active = Instant::now();
                }
                if track {
                    self.save_session();
                }
                if id == self.active {
                    self.enforce_cap_auto();
                }
                if self.google_detect_tab == Some(id) {
                    self.google_detect_tab = None;
                    self.detect_google_account(id);
                }
                self.sync_ui();
            }
            UserEvent::Open(url) => {
                let _ = self.new_tab(Target::Url(url));
            }
            UserEvent::Source(html) => {
                let _ = self.new_tab(Target::Html(source_page(&html)));
            }
            UserEvent::DownloadStarted(url, path) => {
                let download_path = PathBuf::from(path);
                let toast_path = download_path.to_string_lossy().to_string();
                let name = download_path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "download".into());
                self.active_downloads.retain(|d| d.url != url);
                self.profile.push_download(&url, &name, &download_path.to_string_lossy());
                self.active_downloads.push(ActiveDownload {
                    url,
                    name,
                    path: download_path,
                    received: 0,
                    total: 0,
                    paused: false,
                });
                DOWNLOAD_WATCH.store(true, Ordering::Relaxed);
                self.sync_ui();

                if !self.overlay_open {
                    self.show_downloads();
                } else {
                    self.refresh_download_panel();
                }
                let msg = serde_json::to_string(&format!("Saving to {toast_path}")).unwrap_or_else(|_| "\"Download started\"".into());
                let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
            }
            UserEvent::DownloadProgress(url, received, total) => {
                let mut changed = false;
                if let Some(d) = self.active_downloads.iter_mut().find(|d| d.url == url) {
                    if d.received != received || d.total != total {
                        d.received = received;
                        d.total = total;
                        changed = true;
                    }
                }
                if !changed {
                    return;
                }

                if self.overlay_open && self.overlay_mode == "downloads" {
                    if let Some(v) = self.overlay.as_ref() {
                        let pct = if total > 0 { (received.min(total) * 100 / total) as u32 } else { 0 };
                        let _ = v.evaluate_script(&format!(
                            "downloadProgress(\"{}\", {}, {});",
                            js_escape(&url),
                            received,
                            pct
                        ));
                    }
                }
            }
            UserEvent::Download(url, path, ok) => {

                remove_download_op(&url);
                self.active_downloads.retain(|d| d.url != url);
                if !ok && !path.is_empty() {
                    self.profile.downloads.retain(|d| d.path != path);
                }
                self.sync_ui();
                self.refresh_download_panel();
                let message = if ok { "Download complete" } else { "Download failed" };
                let json = serde_json::to_string(message).unwrap_or_else(|_| "\"Download status updated\"".into());
                let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({json})"));
            }
            UserEvent::DownloadTick => {
                if self.overlay_open && !self.active_downloads.is_empty() { self.refresh_download_panel(); }
                if self.active_downloads.is_empty() { DOWNLOAD_WATCH.store(false, Ordering::Relaxed); }
            },
            UserEvent::WarmOverlay => {
                self.ensure_overlay();

                let _ = request_list_extensions(&self.toolbar, self.proxy.clone());
            }
            UserEvent::ExtensionEvent(kind, payload) => self.handle_extension_event(&kind, &payload),
            UserEvent::GoogleAccountDetected(raw) => self.apply_google_account(&raw),
            UserEvent::SuspendTick => self.suspend_tick(),
            UserEvent::DownloadPause(url) => {
                if let Some(op) = get_download_op(&url) {
                    let _ = unsafe { op.Pause() };
                }
                if let Some(d) = self.active_downloads.iter_mut().find(|d| d.url == url) {
                    d.paused = true;
                }
                self.refresh_download_panel();
            }
            UserEvent::DownloadResume(url) => {
                if let Some(op) = get_download_op(&url) {
                    let _ = unsafe { op.Resume() };
                }
                if let Some(d) = self.active_downloads.iter_mut().find(|d| d.url == url) {
                    d.paused = false;
                }
                self.refresh_download_panel();
            }
            UserEvent::DownloadCancel(url) => {
                if let Some(op) = get_download_op(&url) {
                    let _ = unsafe { op.Cancel() };
                }
                remove_download_op(&url);
                self.active_downloads.retain(|d| d.url != url);
                self.profile.downloads.retain(|d| d.url != url);
                self.profile.save();
                self.sync_ui();
                self.refresh_download_panel();
                let msg = serde_json::to_string("Download canceled").unwrap_or_else(|_| "\"Download canceled\"".into());
                let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
            }
            UserEvent::DownloadCopy(url) => {
                let link = if let Some(op) = get_download_op(&url) {

                    unsafe {
                        use windows::core::PWSTR;
                        let mut u = PWSTR::null();
                        if op.Uri(&mut u).is_ok() {
                            webview2_com::take_pwstr(u)
                        } else {
                            String::new()
                        }
                    }
                } else {
                    String::new()
                };
                let link = if link.is_empty() { url.clone() } else { link };
                copy_to_clipboard(&link);
                let msg = serde_json::to_string("Download link copied").unwrap_or_else(|_| "\"Copied\"".into());
                let _ = self.toolbar.evaluate_script(&format!("window.showToast && window.showToast({msg})"));
            }
        }
    }

    fn sync_ui(&mut self) {
        let live_count = self.tabs.iter().filter(|t| t.view.is_some()).count();
        let suspended_count = self.tabs.iter().filter(|t| t.view.is_none()).count();

        let est_saved_mb = suspended_count * 170;

        let tabs: Vec<serde_json::Value> = self.tabs.iter().map(|t| serde_json::json!({
            "title": short(&t.display(), 26),
            "url": t.url,
            "active": t.id == self.active,
            "loading": t.loading,
            "suspended": t.is_suspended(),
            "pinned": t.pinned,
            "muted": t.muted,
            "shieldsBlocked": t.shields_blocked,
        })).collect();

        let bookmarks: Vec<serde_json::Value> = self.profile.bookmarks.iter().take(20).map(|b| serde_json::json!({
            "title": b.title, "url": b.url
        })).collect();

        let hist_preview: Vec<serde_json::Value> = self.profile.history.iter().rev().take(12).map(|h| serde_json::json!({
            "title": if h.title.is_empty() { &h.url } else { &h.title }, "url": h.url
        })).collect();

        let active_tab = self.active_tab();
        let (palette_accent, palette_accent2, palette_bg, palette_bg2, _) = theme_def(&self.profile.theme);
        let accent = if self.profile.accent_color.is_empty() {
            palette_accent.to_string()
        } else {
            self.profile.accent_color.clone()
        };
        let (ram_host_mb, ram_webview_mb) = self.ram_breakdown;
        let ram_breakdown = serde_json::json!({
            "hostMb": ram_host_mb,
            "webviewMb": ram_webview_mb,
            "totalMb": ram_host_mb + ram_webview_mb
        });
        let state = serde_json::json!({
            "tabs": tabs,
            "url": active_tab.map(|t| if t.url.is_empty() { "" } else { &t.url }).unwrap_or(""),
            "title": active_tab.map(|t| t.display()).unwrap_or_else(|| "ARther".into()),
            "googleName": self.profile.google_name,
            "googleEmail": self.profile.google_email,
            "googleAvatarUrl": self.profile.google_avatar_url,
            "loading": active_tab.map(|t| t.loading).unwrap_or(false),
            "secure": active_tab.map(|t| t.url.starts_with("https://")).unwrap_or(false),
            "accent": accent,
            "accent2": palette_accent2,
            "bg": palette_bg,
            "bg2": palette_bg2,
            "theme": self.profile.theme,
            "light": is_light_theme(&self.profile.theme),
            "dark": self.profile.dark_mode,
            "maxLive": self.profile.max_live_tabs,
            "suspendAfter": self.profile.suspend_after_min,
            "restore": self.profile.restore_session,
            "bookmarked": active_tab.map(|t| self.profile.is_bookmarked(&t.url)).unwrap_or(false),
            "zoom": active_tab.map(|t| (t.zoom * 100.0).round() as u32).unwrap_or(100),
            "shieldsBlocked": active_tab.map(|t| t.shields_blocked).unwrap_or(0),
            "shieldsEnabled": self.profile.shields_enabled,
            "totalBlocked": self.profile.shields_total_blocked,
            "showBookmarksBar": self.profile.show_bookmarks_bar,
            "bookmarks": bookmarks,
            "history": hist_preview,
            "liveCount": live_count,
            "suspendedCount": suspended_count,
            "ramSavedMb": est_saved_mb,
            "ramMb": self.ram_mb,
            "ramBreakdown": ram_breakdown,
            "version": APP_VERSION
        });

        let Ok(json) = serde_json::to_string(&state) else {
            return;
        };

        if json == self.last_toolbar_state {
            return;
        }
        self.last_toolbar_state = json.clone();
        if self.toolbar.evaluate_script(&format!("window.setBrowserState({json});")).is_err() {
            self.last_toolbar_state.clear();
        }

        if self.last_title != APP_NAME {
            self.window.set_title(APP_NAME);
            self.last_title = APP_NAME.to_string();
        }

        for (i, item) in self.menus.tabs_items.iter().enumerate() {
            match self.tabs.get(i) {
                Some(t) => {
                    let mark = if t.id == self.active { "● " } else { "" };
                    let name = short(&t.display(), 50);
                    item.set_text(format!(
                        "{}{}. {}",
                        mark,
                        i + 1,
                        if name.is_empty() { "New tab" } else { name.as_str() }
                    ));
                    item.set_enabled(true);
                }
                None => {
                    item.set_text(format!("{}. —", i + 1));
                    item.set_enabled(false);
                }
            }
        }

        if let Some(t) = self.active_tab() {
            self.menus.mute_item.set_text(if t.muted { "Unmute tab" } else { "Mute tab" });
            self.menus.pin_item.set_text(if t.pinned { "Unpin tab" } else { "Pin tab" });
        }

        self.bm_urls.clear();
        self.bm_urls.extend(
            self.profile
                .bookmarks
                .iter()
                .take(MAX_MENU_ITEMS)
                .map(|b| b.url.clone()),
        );
        for (i, item) in self.menus.bm_items.iter().enumerate() {
            match self.profile.bookmarks.get(i) {
                Some(b) => {
                    let name = short(if b.title.is_empty() { &b.url } else { &b.title }, 52);
                    item.set_text(name);
                    item.set_enabled(true);
                }
                None => {
                    item.set_text("—");
                    item.set_enabled(false);
                }
            }
        }

        self.hist_urls.clear();
        self.hist_urls.extend(
            self.profile
                .history
                .iter()
                .rev()
                .take(MAX_MENU_ITEMS)
                .map(|h| h.url.clone()),
        );
        for (i, item) in self.menus.hist_items.iter().enumerate() {
            match self.profile.history.iter().rev().nth(i) {
                Some(h) => {
                    let name = short(if h.title.is_empty() { &h.url } else { &h.title }, 52);
                    item.set_text(name);
                    item.set_enabled(true);
                }
                None => {
                    item.set_text("—");
                    item.set_enabled(false);
                }
            }
        }

        for (n, ci) in &self.menus.susp_checks {
            ci.set_checked(*n == self.profile.suspend_after_min);
        }
        for (n, ci) in &self.menus.max_checks {
            ci.set_checked(*n == self.profile.max_live_tabs);
        }
        self.menus.restore_check.set_checked(self.profile.restore_session);
    }

    fn layout(&self) {

        if !self.fullscreen {
            let _ = self.toolbar.set_bounds(self.toolbar_rect());
        }
        let content = self.content_rect();
        for t in &self.tabs {
            if let Some(v) = t.view.as_ref() {
                let _ = v.set_bounds(content.clone());
            }
        }
        if let Some(overlay) = self.overlay.as_ref() {
            let _ = overlay.set_bounds(self.overlay_rect(self.overlay_open));
        }
    }
}

#[cfg(target_os = "windows")]
const WM_KEYDOWN: u32 = 0x0100;
#[cfg(target_os = "windows")]
const WM_SYSKEYDOWN: u32 = 0x0104;
#[cfg(target_os = "windows")]
mod vk {
    pub const SHIFT: i32 = 0x10;
    pub const CONTROL: i32 = 0x11;
    pub const MENU: i32 = 0x12;
    pub const TAB: u32 = 0x09;
    pub const ESCAPE: u32 = 0x1B;
    pub const LEFT: u32 = 0x25;
    pub const RIGHT: u32 = 0x26;
    pub const KEY_0: u32 = 0x30;
    pub const KEY_1: u32 = 0x31;
    pub const KEY_9: u32 = 0x39;
    pub const KEY_B: u32 = 0x42;
    pub const KEY_D: u32 = 0x44;
    pub const KEY_F: u32 = 0x46;
    pub const KEY_H: u32 = 0x48;
    pub const KEY_J: u32 = 0x4A;
    pub const KEY_K: u32 = 0x4B;
    pub const KEY_L: u32 = 0x4C;
    pub const KEY_M: u32 = 0x4D;
    pub const KEY_O: u32 = 0x4F;
    pub const KEY_P: u32 = 0x50;
    pub const KEY_R: u32 = 0x52;
    pub const KEY_S: u32 = 0x53;
    pub const KEY_T: u32 = 0x54;
    pub const KEY_U: u32 = 0x55;
    pub const KEY_W: u32 = 0x57;
    pub const NUMPAD_ADD: u32 = 0x6B;
    pub const NUMPAD_SUB: u32 = 0x6D;
    pub const OEM_PLUS: u32 = 0xBB;
    pub const OEM_MINUS: u32 = 0xBD;
    pub const F3: u32 = 0x72;
    pub const F5: u32 = 0x74;
    pub const F11: u32 = 0x7A;
    pub const F12: u32 = 0x7B;
}

struct KeyHook {
    proxy: Arc<Mutex<Option<EventLoopProxy<UserEvent>>>>,
    pending: Arc<Mutex<Vec<UserEvent>>>,
}

impl KeyHook {
    fn new() -> Self {
        Self {
            proxy: Arc::new(Mutex::new(None)),
            pending: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn connect(&self, proxy: &EventLoopProxy<UserEvent>) {
        *self.proxy.lock().unwrap() = Some(proxy.clone());
        let buffered = std::mem::take(&mut *self.pending.lock().unwrap());
        for ev in buffered {
            let _ = proxy.send_event(ev);
        }
    }
}

#[cfg(target_os = "windows")]
#[cfg(target_os = "windows")]
#[link(name = "user32")]
extern "system" {
    fn GetKeyState(nVirtKey: i32) -> i16;
    fn GetFocus() -> *mut core::ffi::c_void;
}

#[cfg(target_os = "windows")]
fn shortcut_action(vk: u32) -> Option<Action> {
    let ctrl = (unsafe { GetKeyState(vk::CONTROL) } as u16 & 0x8000) != 0;
    let shift = (unsafe { GetKeyState(vk::SHIFT) } as u16 & 0x8000) != 0;
    let alt = (unsafe { GetKeyState(vk::MENU) } as u16 & 0x8000) != 0;

    match (ctrl, shift, alt, vk) {
            (true, false, false, vk::KEY_T) => Some(Action::NewTab),
            (true, false, false, vk::KEY_W) => Some(Action::CloseTab),
            (true, true, false, vk::KEY_T) => Some(Action::ReopenClosed),
            (true, false, false, vk::TAB) => Some(Action::NextTab),
            (true, true, false, vk::TAB) => Some(Action::PrevTab),
            (true, false, false, vk::KEY_L) => Some(Action::Address),
            (true, false, false, vk::KEY_K) => Some(Action::Search),
            (true, false, false, vk::KEY_F) => Some(Action::Find),
            (true, false, false, vk::KEY_D) => Some(Action::Bookmark),
            (true, true, false, vk::KEY_B) => Some(Action::ToggleBookmarksBar),
            (true, false, false, vk::KEY_H) => Some(Action::OpenHistory),
            (true, true, false, vk::KEY_O) => Some(Action::OpenBookmarks),
            (true, false, false, vk::KEY_J) => Some(Action::OpenDownloads),
            (true, false, false, vk::KEY_M) => Some(Action::Mute(usize::MAX)),
            (true, false, false, vk::KEY_R) => Some(Action::Reload),
            (true, false, false, vk::KEY_U) => Some(Action::Source),
            (true, false, false, vk::KEY_P) => Some(Action::Print),
            (true, true, false, vk::KEY_P) => Some(Action::OpenPasswords),
            (true, true, false, vk::KEY_S) => Some(Action::Screenshot),
            (true, _, false, vk::F12) => Some(Action::Devtools),
            (true, false, false, vk::OEM_PLUS) | (true, false, false, vk::NUMPAD_ADD) => {
                Some(Action::ZoomIn)
            }
            (true, false, false, vk::OEM_MINUS) | (true, false, false, vk::NUMPAD_SUB) => {
                Some(Action::ZoomOut)
            }
            (true, false, false, vk::KEY_0) => Some(Action::ZoomReset),
            (true, false, false, v) if (vk::KEY_1..=vk::KEY_9).contains(&v) => {
                Some(Action::SelectTab((v - vk::KEY_1) as usize))
            }
            (false, false, false, vk::F5) => Some(Action::Reload),
            (false, false, false, vk::F11) => Some(Action::Fullscreen),
            (false, false, false, vk::ESCAPE) => {
                if PANEL_OPEN.load(Ordering::Relaxed) {
                    Some(Action::ClosePanel)
                } else if FULLSCREEN_ACTIVE.load(Ordering::Relaxed) {
                    Some(Action::ExitFullscreen)
                } else {
                    None
                }
            }
            (false, false, false, vk::F3) => Some(Action::FindNext),
            (false, true, false, vk::F3) => Some(Action::FindPrev),
            (false, false, true, vk::LEFT) => Some(Action::Back),
            (false, false, true, vk::RIGHT) => Some(Action::Forward),
            _ => None,
    }
}

fn install_key_hook(builder: &mut EventLoopBuilder<UserEvent>, hook: &KeyHook) {
    use tao::platform::windows::EventLoopBuilderExtWindows;

    let slot = Arc::clone(&hook.proxy);
    let pending = Arc::clone(&hook.pending);
    builder.with_msg_hook(move |msg| unsafe {
        if msg.is_null() {
            return false;
        }
        let base = msg as *const u8;
        let message = (base.add(8) as *const u32).read_unaligned();
        if message != WM_KEYDOWN && message != WM_SYSKEYDOWN {
            return false;
        }

        if GetFocus().is_null() {
            return false;
        }
        let wparam = (base.add(16) as *const usize).read_unaligned();
        let lparam = (base.add(24) as *const isize).read_unaligned();
        if (lparam >> 30) & 1 == 1 {
            return false;
        }
        let Some(a) = shortcut_action(wparam as u32) else {
            return false;
        };
        let ev = UserEvent::Action(a);
        let guard = slot.lock().unwrap();
        if let Some(p) = guard.as_ref() {
            let _ = p.send_event(ev);
        } else {
            drop(guard);
            pending.lock().unwrap().push(ev);
        }

        false
    });
}

#[cfg(target_os = "windows")]
fn install_accelerator_shortcuts(view: &WebView, proxy: EventLoopProxy<UserEvent>) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::AcceleratorKeyPressedEventHandler;
    use windows::Win32::Foundation::BOOL;
    use windows::Win32::System::WinRT::EventRegistrationToken;
    use wry::WebViewExtWindows;

    let controller = view.controller();
    unsafe {
        let mut token = EventRegistrationToken::default();
        let _ = controller.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                let _ = args.KeyEventKind(&mut kind);
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                    && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                {
                    return Ok(());
                }
                let mut vkey = 0u32;
                let _ = args.VirtualKey(&mut vkey);
                if let Some(a) = shortcut_action(vkey) {

                    let consume = !matches!(a, Action::ExitFullscreen);
                    let _ = proxy.send_event(UserEvent::Action(a));
                    if consume {
                        let _ = args.SetHandled(BOOL(1));
                    }
                }
                Ok(())
            })),
            &mut token,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn install_accelerator_shortcuts(_view: &WebView, _proxy: EventLoopProxy<UserEvent>) {}

#[cfg(not(target_os = "windows"))]
fn install_key_hook(_builder: &mut EventLoopBuilder<UserEvent>, _hook: &KeyHook) {}

fn main() {

    companion_dll::load_companion();

    #[cfg(target_os = "windows")]
    if std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").is_none() {
        if let Some(d) = store::custom_data_dir() {
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", d.join("WebView2"));
        }
    }

    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let clean = |t: &str| t.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(40).collect::<String>();
        let base = store::data_dir();
        if args.iter().any(|a| a == "--private") {
            store::PRIVATE_MODE.store(true, std::sync::atomic::Ordering::Relaxed);
            let d = std::env::temp_dir().join(format!("ARther-private-{}", std::process::id()));
            let _ = store::ACCOUNT_DIR.set(d);
        } else if let Some(n) = args.iter().find_map(|a| a.strip_prefix("--profile=")) {
            let n = clean(n);
            if !n.is_empty() && n != "main" {
                let _ = store::ACCOUNT_DIR.set(base.join("accounts").join(n));
            }
        }
        #[cfg(target_os = "windows")]
        if let Some(d) = store::ACCOUNT_DIR.get() {
            let _ = std::fs::create_dir_all(d);
            std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", d.join("WebView2"));
        }
    }

    let profile = Profile::load();

    #[cfg(target_os = "windows")]
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        let mut args = String::from(
            "--process-per-site \
             --renderer-process-limit=1 \
             --disable-site-isolation-trials \
             --disable-features=IsolateOrigins,site-per-process,Translate,MediaRouter,HeavyAdPrivacyMitigations,BackForwardCache,InterestFeedContentSuggestions,AutofillServerCommunication,OptimizationHints,InterestCohort,InterestGroupStorage,SpareRendererForSitePerProcess,SegmentationPlatform,NotificationTriggers \
             --js-flags=--max-old-space-size=192 \
             --enable-gpu-rasterization \
             --enable-zero-copy \
             --ignore-gpu-blocklist \
             --enable-webgl \
             --disk-cache-size=33554432 \
             --media-cache-size=16777216 \
             --autoplay-policy=user-gesture-required \
             --disable-background-networking \
             --disable-component-update \
             --disable-domain-reliability \
             --disable-sync \
             --disable-breakpad \
             --no-first-run \
             --no-default-browser-check \
             --no-service-autorun \
             --password-store=basic \
             --use-mock-keychain \
             --metrics-recording-only \
             --no-pings \
             --enable-aggressive-domstorage-flushing"
        );

        if !profile.hardware_acceleration {
            args.push_str(" --disable-gpu");
        }
        if !profile.enable_spell_check {
            args.push_str(" --disable-spellcheck");
        }
        if !profile.custom_user_agent.is_empty() {
            args.push_str(&format!(" --user-agent={}", profile.custom_user_agent));
        }

        args.push_str(&identity_browser_args(&profile));

        std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", &args);
    }

    let mut builder = EventLoopBuilder::<UserEvent>::with_user_event();
    let hook = KeyHook::new();
    install_key_hook(&mut builder, &hook);
    let event_loop = builder.build();
    let proxy = event_loop.create_proxy();
    hook.connect(&proxy);

    let app_icon = Icon::from_rgba(
        include_bytes!("../assets/arther_256.rgba").to_vec(),
        256,
        256,
    )
    .expect("failed to load embedded ARther icon");

    let window = WindowBuilder::new()
        .with_window_icon(Some(app_icon))
        .with_title("ARther")
        .with_inner_size(LogicalSize::new(1280.0, 820.0))
        .with_min_inner_size(LogicalSize::new(600.0, 400.0))
        .build(&event_loop)
        .expect("failed to create window");

    let (menu, menus) = build_menus();

    let _menu = menu;

    let toolbar_proxy = proxy.clone();
    let toolbar = WebViewBuilder::new_as_child(&window)
        .with_browser_extensions_enabled(true)
        .with_bounds(rect(0.0, 0.0, 1280.0, if profile.show_bookmarks_bar { 124.0 } else { 92.0 }))
        .with_html(toolbar_html())
        .with_ipc_handler(move |request| {
            let message = request.body().to_string();
            if toolbar_proxy.send_event(UserEvent::Toolbar(message)).is_err() {
                eprintln!("[ARther IPC] could not queue toolbar command: event loop is closed");
            }
        })

        .build()
        .expect("failed to create browser toolbar");

    install_accelerator_shortcuts(&toolbar, proxy.clone());

    let popup_window = WindowBuilder::new()
        .with_title("Extension")
        .with_inner_size(LogicalSize::new(420.0, 540.0))
        .with_min_inner_size(LogicalSize::new(280.0, 320.0))
        .with_visible(false)
        .build(&event_loop)
        .expect("failed to create extension popup window");
    let popup_view = WebViewBuilder::new_as_child(&popup_window)
        .with_browser_extensions_enabled(true)
        .with_bounds(rect(0.0, 0.0, 420.0, 540.0))
        .with_url("about:blank")
        .build()
        .expect("failed to create extension popup view");
    let _ = popup_view.set_visible(false);

    let download_dir = Arc::new(Mutex::new(PathBuf::from(&profile.download_dir)));

    let chrome_hwnd = window_webviews(&window).last().copied().unwrap_or(0);
    let mut browser = Browser {
        window,
        toolbar,
        account_json: String::new(),
        chrome_extra: 0.0,
        chrome_hwnd,
        overlay: None,
        overlay_hwnd: 0,
        overlay_open: false,
        overlay_mode: "hidden".into(),
        panel_anchors: HashMap::new(),
        overlay_ready: false,
        pending_panel: None,
        ext_popup_window: Some(popup_window),
        ext_popup_view: Some(popup_view),
        profile,
        download_dir,
        tabs: Vec::new(),
        active: 0,
        next_id: 1,
        proxy: proxy.clone(),
        fullscreen: false,
        page_fullscreen: false,
        page_fullscreen_tab: None,
        fs_before_page: false,
        last_find: String::new(),
        bm_urls: Vec::new(),
        hist_urls: Vec::new(),
        active_downloads: Vec::new(),
        vault: None,
        google_detect_tab: None,
        pending_recovery: None,
        last_toolbar_state: String::new(),
        last_pinned_json: String::new(),
        last_title: String::new(),
        menus,
        last_focus_lost: None,
        last_input: Instant::now(),
        last_window_size: None,
        startup_trimmed: false,
        ram_mb: 0,
        ram_breakdown: (0, 0),
    };

    browser.ram_mb = memtrim::total_ram_mb();
    browser.ram_breakdown = memtrim::ram_breakdown_mb();

    let cli_ext: Vec<PathBuf> = std::env::args()
        .skip(1)
        .filter_map(|arg| arg.strip_prefix("--ext=").map(PathBuf::from))
        .collect();
    let cli_store: Vec<String> = std::env::args()
        .skip(1)
        .filter_map(|arg| arg.strip_prefix("--store=").map(str::to_string))
        .collect();
    let cli_open: Vec<String> = std::env::args()
        .skip(1)
        .filter_map(|arg| arg.strip_prefix("--open-ext=").map(str::to_string))
        .collect();

    let cli_url: Vec<String> = std::env::args()
        .skip(1)
        .filter_map(|arg| arg.strip_prefix("--url=").map(str::to_string))
        .collect();

    let startup_behavior = browser.profile.startup_behavior.clone();
    let homepage = browser.profile.homepage.clone();
    let restore_allowed = matches!(startup_behavior.as_str(), "" | "restore");
    if let Some(u) = cli_url.first() {

        if u.is_empty() {
            let _ = browser.new_tab(Target::Html(new_tab_html(&browser.profile)));
        } else {
            let _ = browser.new_tab(Target::Url(u.clone()));
        }
    } else if restore_allowed
        && browser.profile.restore_session
        && !browser.profile.last_session.is_empty()
    {
        let urls = browser.profile.last_session.clone();
        if let Some(first) = urls.first() {
            let _ = browser.new_tab(Target::Url(first.clone()));
        }
        for url in urls.iter().skip(1) {
            browser.tabs.push(Tab {
                id: browser.next_id,
                title: url.clone(),
                url: url.clone(),
                html: None,
                view: None,
                pinned: false,
                muted: false,
                loading: false,
                zoom: 1.0,
                last_active: Instant::now(),
                shields_blocked: 0,
                media_playing: false,
            });
            browser.next_id += 1;
        }
        browser.sync_ui();
    } else if startup_behavior == "homepage" && !homepage.trim().is_empty() {
        let url = normalize(&homepage, &browser.profile.search_engine);
        let _ = browser.new_tab(Target::Url(url));
    } else {
        let _ = browser.new_tab(Target::Html(new_tab_html(&browser.profile)));
    }

    for folder in cli_ext {
        if let Err(err) = request_add_extension(&browser.toolbar, browser.proxy.clone(), &folder, "folder") {
            browser.toast(&err);
        }
    }
    for id in cli_store {
        browser.install_store_extension(&id, "");
    }
    for id in cli_open {
        browser.open_extension_gui(&id);
    }

    {
        let p = proxy.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(400));
            let _ = p.send_event(UserEvent::WarmOverlay);
        });
    }

    {
        let p = proxy.clone();
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(15));
            if p.send_event(UserEvent::SuspendTick).is_err() {
                break;
            }
        });
    }

    {
        let p = proxy.clone();
        thread::spawn(move || loop {
            if DOWNLOAD_WATCH.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(750));
                if p.send_event(UserEvent::DownloadTick).is_err() {
                    break;
                }
            } else {
                thread::sleep(Duration::from_secs(3));
            }
        });
    }

    memory::start();

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent {
                window_id,
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if browser.ext_popup_window.as_ref().map(|w| w.id()) == Some(window_id) {

                    if let Some(w) = browser.ext_popup_window.as_ref() {
                        let _ = w.set_visible(false);
                    }
                    if let Some(v) = browser.ext_popup_view.as_ref() {
                        let _ = v.set_visible(false);
                    }
                } else {
                    if browser.profile.clear_on_exit {
                        browser.clear_browsing_data();
                    }
                    browser.save_session();
                    browser.profile.save();
                    *flow = ControlFlow::Exit;
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Resized(size),
                ..
            } => {
                if browser.ext_popup_window.as_ref().map(|w| w.id()) == Some(window_id) {
                    let scale = browser
                        .ext_popup_window
                        .as_ref()
                        .map(|w| w.scale_factor())
                        .unwrap_or(1.0);
                    if let Some(v) = browser.ext_popup_view.as_ref() {
                        let _ = v.set_bounds(rect(
                            0.0,
                            0.0,
                            size.width as f64 / scale,
                            size.height as f64 / scale,
                        ));
                    }
                } else {

                    let current = (size.width, size.height);
                    let changed = browser.last_window_size != Some(current);
                    browser.last_window_size = Some(current);
                    if changed && browser.overlay_open {
                        browser.hide_overlay();
                    }
                    browser.last_input = Instant::now();
                    memory::touch();
                    browser.layout();
                }
            }
            Event::WindowEvent {
                window_id,
                event: WindowEvent::Focused(focused),
                ..
            } => {
                if browser.ext_popup_window.as_ref().map(|w| w.id()) == Some(window_id) {
                    return;
                }
                if focused {
                    browser.last_focus_lost = None;
                    browser.last_input = Instant::now();
                    memory::touch();
                    let id = browser.active;
                    if let Some(t) = browser.tab_mut(id) {
                        t.last_active = Instant::now();
                    }
                } else {
                    browser.last_focus_lost = Some(Instant::now());
                }
            }
            Event::MainEventsCleared => {
                while let Ok(event) = muda::MenuEvent::receiver().try_recv() {
                    browser.handle(UserEvent::Menu(event.id.0));
                }
            }
            Event::UserEvent(ev) => browser.handle(ev),
            _ => {}
        }
    });
}

fn toolbar_html() -> String {
    include_str!("assets/toolbar_html.html").to_string()
}

fn identity_init_script(profile: &Profile) -> Option<String> {
    if profile.identity_json.is_empty() {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&profile.identity_json).ok()?;
    if !v.is_object() {
        return None;
    }
    Some(format!("window.__artherIdentity={};", serde_json::to_string(&v).ok()?))
}

fn identity_browser_args(profile: &Profile) -> String {
    let mut out = String::new();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(&profile.identity_json) {
        if let Some(ua) = v.get("ua").and_then(|x| x.as_str()) {
            if !ua.contains('"') && ua.len() < 400 {
                out.push_str(&format!(" --user-agent=\"{ua}\""));
            }
        }
        if let Some(l) = v.get("langs").and_then(|x| x.as_array()) {
            let list: Vec<String> = l.iter().filter_map(|x| x.as_str()).filter(|s| s.chars().all(|c| c.is_ascii_alphabetic() || c == '-')).map(|s| s.to_string()).collect();
            if let Some(first) = list.first() {
                out.push_str(&format!(" --lang={first} --accept-lang={}", list.join(",")));
            }
        }
    }
    let p = profile.proxy_url.trim();
    if !p.is_empty() && !p.contains('"') && !p.contains(' ') {
        out.push_str(&format!(" --proxy-server=\"{p}\""));
    }
    out
}

fn overlay_html() -> String {
    include_str!("assets/overlay_html.html").to_string()
}

fn logical(w: &Window) -> LogicalSize<f64> {
    w.inner_size().to_logical(w.scale_factor())
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(w, h.max(0.0)).into(),
    }
}

fn normalize(raw: &str, search_engine: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return HOME.into();
    }
    let lower = s.to_ascii_lowercase();

    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("about:")
        || lower.starts_with("arther:")
        || lower.starts_with("chrome-extension://")
        || lower.starts_with("view-source:")
        || lower.starts_with("data:")
        || lower.starts_with("mailto:")
        || lower.starts_with("ftp://")
    {
        return s.into();
    }

    if let Some((scheme, rest)) = s.split_once(':') {
        let looks_like_host_port = scheme.eq_ignore_ascii_case("localhost")
            || scheme.parse::<std::net::IpAddr>().is_ok()
            || rest.split('/').next().is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
        if !looks_like_host_port
            && !scheme.is_empty()
            && scheme.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        {
            return s.into();
        }
    }

    let local_path = if let Some(rest) = s.strip_prefix("~/") {
        std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(|h| PathBuf::from(h).join(rest))
    } else if Path::new(s).is_absolute() {
        Some(PathBuf::from(s))
    } else if Path::new(s).is_file() {
        Some(PathBuf::from(s))
    } else {
        None
    };
    if let Some(p) = local_path {
        return file_url(&p);
    }

    let authority = s.split(['/', '?', '#']).next().unwrap_or(s);
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    let host = authority.split(':').next().unwrap_or(authority);
    if host.eq_ignore_ascii_case("localhost")
        || host.parse::<std::net::IpAddr>().is_ok()
        || (authority.contains(':') && !authority.contains(' '))
    {
        return format!("http://{s}");
    }
    if s.contains('.') && !s.contains(' ') {
        return format!("https://{s}");
    }
    let search_url = match search_engine {
        "bing" => "https://www.bing.com/search?q=",
        "duckduckgo" => "https://duckduckgo.com/?q=",
        "yahoo" => "https://search.yahoo.com/search?p=",
        "ecosia" => "https://www.ecosia.org/search?q=",
        _ => "https://www.google.com/search?q=",
    };
    format!("{}{}", search_url, url_encode(s))
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn extract_email(text: &str) -> Option<String> {
    for raw in text.split(|c: char| c.is_whitespace() || "()<>\"',;:".contains(c)) {
        let token = raw.trim_matches(|c: char| matches!(c, '.' | ':' | ';' | ')' | '('));
        if token.len() < 6 || token.len() > 254 {
            continue;
        }
        let mut parts = token.split('@');
        let Some(local) = parts.next() else { continue };
        let Some(domain) = parts.next() else { continue };
        if parts.next().is_some() {
            continue;
        }
        if !local.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-')) {
            continue;
        }
        if !domain.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')) {
            continue;
        }
        if !domain.contains('.') {
            continue;
        }
        let Some(tld) = domain.rsplit('.').next() else { continue };
        if tld.len() < 2 || !tld.chars().all(|c| c.is_ascii_alphabetic()) {
            continue;
        }
        return Some(token.to_string());
    }
    None
}

fn js_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn short(s: &str, max_chars: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars).collect();
        out.push('…');
        out
    }
}

fn now_stamp() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string()
}

fn source_page(html: &str) -> String {
    let escaped = html
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<!doctype html><meta charset="utf-8"><style>
body{{margin:0;background:#070a14;color:#c9ccff;font:12.5px/1.6 'Cascadia Code','JetBrains Mono',Consolas,monospace;padding:18px 22px}}pre{{white-space:pre-wrap;word-break:break-word}}
</style><pre>{escaped}</pre>"#
    )
}

fn parse_extension_id(input: &str) -> Option<String> {
    let input = input.trim();
    let mut candidate = input;
    if input.contains("chrome.google.com") || input.contains("chromewebstore.google.com") {
        if let Some(pos) = input.find("/detail/") {
            let rest = &input[pos + 8..];
            let parts: Vec<&str> = rest
                .split(['/', '?', '#', '&', '='])
                .filter(|s| !s.is_empty())
                .collect();

            candidate = if parts.len() >= 2 { parts[1] } else { parts.first().copied().unwrap_or("") };
        }
    }
    let id = candidate.trim_matches('/').trim();
    if id.len() == 32 && id.chars().all(|c| c.is_ascii_lowercase() && (c.is_ascii_digit() || ('a'..='p').contains(&c))) {
        Some(id.to_string())
    } else {
        None
    }
}

#[cfg(target_os = "windows")]
fn download_crx(id: &str, dest: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let url = format!(
        "https://clients2.google.com/service/update2/crx?response=redirect&os=win&arch=x86_64&os_arch=x86_64&nacl_arch=x86-64&prod=chromecrx&prodchannel=unknown&prodversion=9999.0.9999.0&acceptformat=crx2,crx3&x=id%3D{id}%26uc"
    );
    let status = std::process::Command::new("curl.exe")
        .args([
            "-L", "-sS", "--fail", "--retry", "3", "--retry-all-errors", "--connect-timeout",
            "20", "--max-time", "600", "-o",
        ])
        .arg(dest)
        .arg(&url)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("Could not start curl: {e}"))?;
    if status.success() && fs::metadata(dest).map(|m| m.len() > 100).unwrap_or(false) {
        Ok(())
    } else {
        let code = status.code().unwrap_or(-1);
        let _ = fs::remove_file(dest);
        Err(format!("Store download failed (curl code {code}) - try again or install a .crx file directly"))
    }
}

#[cfg(not(target_os = "windows"))]
fn download_crx(_id: &str, _dest: &Path) -> Result<(), String> {
    Err("Extension store downloads need Windows".into())
}

fn find_manifest_dir(root: &Path) -> Option<PathBuf> {
    if root.join("manifest.json").is_file() {
        return Some(root.to_path_buf());
    }
    let entries = fs::read_dir(root).ok()?;
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() && p.join("manifest.json").is_file() {
            return Some(p);
        }
    }
    None
}

fn manifest_name(dir: &Path, fallback: &str) -> String {
    let Ok(text) = fs::read_to_string(dir.join("manifest.json")) else {
        return fallback.into();
    };
    match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(v) => v
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or(fallback)
            .to_string(),
        Err(_) => fallback.into(),
    }
}

fn extract_crx(crx: &Path, dest: &Path) -> Result<PathBuf, String> {
    use std::io::Cursor;
    let bytes = fs::read(crx).map_err(|e| e.to_string())?;
    if bytes.len() < 16 || &bytes[0..4] != b"Cr24" {
        return Err("Not a valid CRX file".into());
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let offset = match version {
        2 => {
            let key = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            let sig = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            16 + key + sig
        }
        3 => {
            let header = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
            12 + header
        }
        _ => return Err(format!("Unsupported CRX version {version}")),
    };
    if offset >= bytes.len() {
        return Err("CRX header is truncated".into());
    }
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes[offset..].to_vec()))
        .map_err(|e| format!("Invalid CRX zip payload: {e}"))?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(path) = file.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let target = dest.join(path);
        if file.is_dir() {
            let _ = fs::create_dir_all(&target);
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut out = fs::File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
    }
    find_manifest_dir(dest).ok_or_else(|| "No manifest.json in the downloaded CRX".into())
}

fn url_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn file_url(path: &Path) -> String {
    let abs = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map(|d| d.join(path))
            .unwrap_or_else(|_| path.to_path_buf())
    };
    let raw = abs.to_string_lossy().replace('\\', "/");
    let raw = raw.strip_prefix("//?/").unwrap_or(&raw).to_string();
    if let Some(unc) = raw.strip_prefix("//") {
        format!("file://{}", url_encode_path(unc))
    } else {
        format!("file:///{}", url_encode_path(raw.trim_start_matches('/')))
    }
}

fn new_tab_html(profile: &Profile) -> String {
    type App = (&'static str, &'static str, &'static str, &'static str, &'static str);
    let essentials: &[App] = &[
        ("YouTube", "https://youtube.com", "#ff2d55", "#c1121f", "YT"),
        ("Google", "https://google.com", "#4285f4", "#34a853", "G"),
        ("Gmail", "https://mail.google.com", "#ea4335", "#d93025", "M"),
        ("Maps", "https://maps.google.com", "#34a853", "#1a73e8", "MAP"),
        ("GitHub", "https://github.com", "#3b4252", "#6b7280", "GH"),
        ("Reddit", "https://reddit.com", "#ff4500", "#c73a00", "R"),
        ("X", "https://x.com", "#15171c", "#2f80ed", "X"),
        ("Stack Overflow", "https://stackoverflow.com", "#f48024", "#d97706", "SO"),
        ("Wikipedia", "https://wikipedia.org", "#2b2b2b", "#5b5b5b", "W"),
        ("Amazon", "https://amazon.com", "#ff9900", "#146eb4", "A"),
    ];
    let workspace: &[App] = &[
        ("Drive", "https://drive.google.com", "#0f9d58", "#34a853", "D"),
        ("Docs", "https://docs.google.com", "#4285f4", "#1a73e8", "DOC"),
        ("Sheets", "https://sheets.google.com", "#0f9d58", "#0b8043", "SH"),
        ("Slides", "https://slides.google.com", "#f4b400", "#f7c948", "SL"),
        ("Meet", "https://meet.google.com", "#00897b", "#00695c", "ME"),
        ("Calendar", "https://calendar.google.com", "#4285f4", "#174ea6", "31"),
        ("Keep", "https://keep.google.com", "#fbbc04", "#f9ab00", "K"),
        ("Photos", "https://photos.google.com", "#e91e63", "#9c27b0", "PH"),
        ("Classroom", "https://classroom.google.com", "#34a853", "#0f9d58", "C"),
        ("Forms", "https://forms.google.com", "#673ab7", "#8e24aa", "F"),
        ("Chat", "https://chat.google.com", "#1a73e8", "#174ea6", "CH"),
        ("Gemini", "https://gemini.google.com", "#8e24aa", "#4285f4", "GM"),
        ("Translate", "https://translate.google.com", "#1a73e8", "#4285f4", "TR"),
        ("Contacts", "https://contacts.google.com", "#4285f4", "#34a853", "@"),
        ("News", "https://news.google.com", "#ea4335", "#fbbc04", "N"),
        ("Music", "https://music.youtube.com", "#ff0000", "#282828", "MU"),
    ];

    let mut tiles = String::new();
    let mut app_count = 0usize;
    for (group_title, apps) in [
        ("ESSENTIALS", essentials),
        ("GOOGLE WORKSPACE", workspace),
    ] {
        tiles.push_str(&format!(r#"<div class="group-divider">{group_title}</div>"#));
        for (name, url, c1, c2, mono) in apps.iter() {
            let delay = (app_count * 16).min(360);
            tiles.push_str(&format!(
                r#"<a class="tile" data-name="{}" href="{}" style="animation-delay:{}ms"><span class="ico" style="background:linear-gradient(135deg,{c1},{c2})">{mono}</span><span class="label">{}</span></a>"#,
                html_escape(&name.to_lowercase()),
                html_escape(url),
                delay,
                html_escape(name),
            ));
            app_count += 1;
        }
    }

    let mut bm_section = String::new();
    if !profile.bookmarks.is_empty() {
        bm_section.push_str(r#"<div class="group-divider">BOOKMARKS</div>"#);
        for b in profile.bookmarks.iter().take(12) {
            let letter = b
                .title
                .chars()
                .find(|c| c.is_alphanumeric())
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "B".into());
            bm_section.push_str(&format!(
                r#"<a class="tile" data-name="{}" href="{}"><span class="ico" style="background:linear-gradient(135deg,{}, {})">{}</span><span class="label">{}</span></a>"#,
                html_escape(&b.title.to_lowercase()),
                html_escape(&b.url),
                html_escape(&profile.accent_color),
                "#44d7ff",
                html_escape(&letter),
                html_escape(&b.title),
            ));
        }
    }

    let mut recent = String::from(r#"<div class="recent-list">"#);
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut added = 0usize;
    for entry in profile.history.iter().rev() {
        if added >= 5 {
            break;
        }
        if entry.url.is_empty()
            || entry.url.starts_with("file:")
            || entry.url.starts_with("arther:")
            || entry.url.starts_with("data:")
        {
            continue;
        }
        let host = entry
            .url
            .split("://")
            .nth(1)
            .unwrap_or(&entry.url)
            .split(['/', '?', '#'])
            .next()
            .unwrap_or("")
            .trim_start_matches("www.")
            .to_string();
        if host.is_empty() || !seen.insert(host.clone()) {
            continue;
        }
        let title = if entry.title.trim().is_empty() {
            host.clone()
        } else {
            entry.title.clone()
        };
        let letter = title
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".into());
        recent.push_str(&format!(
            r#"<a class="rec" href="{}"><span class="rec-badge">{}</span><span class="t"><b>{}</b><span>{}</span></span></a>"#,
            html_escape(&entry.url),
            html_escape(&letter),
            html_escape(&title),
            html_escape(&host),
        ));
        added += 1;
    }
    if added == 0 {
        recent.push_str(
            r#"<div class="empty">No history yet &middot; here is the fast way around.</div>
<div class="tips">
  <div class="tip"><kbd>Ctrl</kbd><kbd>T</kbd><span>New tab</span></div>
  <div class="tip"><kbd>Ctrl</kbd><kbd>L</kbd><span>Address bar</span></div>
  <div class="tip"><kbd>Ctrl</kbd><kbd>J</kbd><span>Downloads</span></div>
  <div class="tip"><kbd>Ctrl</kbd><kbd>H</kbd><span>History</span></div>
  <div class="tip"><kbd>Ctrl</kbd><kbd>Shift</kbd><kbd>P</kbd><span>Passwords</span></div>
</div>"#,
        );
    }
    recent.push_str("</div>");

    let (palette_accent, palette_accent2, palette_bg, palette_bg2, _) = theme_def(&profile.theme);
    let accent = if profile.accent_color.is_empty() {
        palette_accent.to_string()
    } else {
        profile.accent_color.clone()
    };
    let accent2 = palette_accent2.to_string();
    let glow = format!("color-mix(in srgb,{accent} 42%,transparent)");

    let account = if !profile.google_email.trim().is_empty() {
        let letter = profile
            .google_name
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "G".into());
        let name = if profile.google_name.trim().is_empty() {
            profile.google_email.clone()
        } else {
            profile.google_name.clone()
        };
        let avatar_style = if profile.google_avatar_url.trim().is_empty() {
            String::new()
        } else {
            format!(
                r#" style="background-image:url('{}')""#,
                html_escape(&profile.google_avatar_url)
            )
        };
        format!(
            r#"<a class="account" href="https://myaccount.google.com" title="Open your Google account"><span class="acc-avatar"{avatar_style}>{letter}</span><span class="who"><b>{name}</b><span>{email}</span></span></a>"#,
            letter = html_escape(&letter),
            name = html_escape(&name),
            email = html_escape(&profile.google_email),
        )
    } else {
        r#"<a class="account" href="https://accounts.google.com/AccountChooser" title="Sign in with Google"><span class="acc-avatar">G</span><span class="who"><b>Sign in</b><span>Google account</span></span></a>"#.to_string()
    };

    let theme_class = if profile.dark_mode && !is_light_theme(&profile.theme) {
        ""
    } else {
        "light"
    };

    let search_placeholder = match profile.search_engine.as_str() {
        "bing" => "Search Bing or type a URL",
        "duckduckgo" => "Search DuckDuckGo or type a URL",
        "yahoo" => "Search Yahoo or type a URL",
        "ecosia" => "Search Ecosia or type a URL",
        _ => "Search Google or type a URL",
    };

    let ram_mode = format!("{} live tab cap", if profile.extreme_ram_saver { 1 } else { profile.max_live_tabs });

    NEW_TAB_TEMPLATE
        .replace("@@BG@@", palette_bg)
        .replace("@@BG2@@", palette_bg2)
        .replace("@@ACCENT@@", &accent)
        .replace("@@ACCENT2@@", &accent2)
        .replace("@@GLOW@@", &glow)
        .replace("@@CLASS@@", theme_class)
        .replace("@@ACCOUNT@@", &account)
        .replace("@@RECENT@@", &recent)
        .replace("@@TILES@@", &tiles)
        .replace("@@BOOKMARKS@@", &bm_section)
        .replace("@@COUNT@@", &app_count.to_string())
        .replace(
            "@@BLOCKED@@",
            &format!("{}+", profile.shields_total_blocked),
        )
        .replace("@@ENGINE@@", &ram_mode)
        .replace("@@PLACEHOLDER@@", search_placeholder)
        .replace("@@SEARCHURL@@", &profile.search_url())
        .replace("@@VERSION@@", APP_VERSION)
}

const NEW_TAB_TEMPLATE: &str = include_str!("assets/new_tab_template.html");

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(target_os = "windows")]
fn copy_to_clipboard(text: &str) -> bool {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GHND};

    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalFree(hmem: HGLOBAL) -> HGLOBAL;
    }
    unsafe fn free_global(hmem: HGLOBAL) {
        let _ = GlobalFree(hmem);
    }

    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = wide.len() * std::mem::size_of::<u16>();
        let hmem: HGLOBAL = match GlobalAlloc(GHND, bytes) {
            Ok(h) => h,
            Err(_) => return false,
        };
        let ptr = GlobalLock(hmem);
        if ptr.is_null() {
            free_global(hmem);
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr as *mut u16, wide.len());
        let _ = GlobalUnlock(hmem);

        let mut acquired = false;
        for _ in 0..10 {
            if OpenClipboard(HWND::default()).is_ok() {
                acquired = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        if !acquired {
            free_global(hmem);
            return false;
        }
        if EmptyClipboard().is_err() {
            let _ = CloseClipboard();
            free_global(hmem);
            return false;
        }
        let ok = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)).is_ok();
        if !ok {
            free_global(hmem);
        }
        let _ = CloseClipboard();
        ok
    }
}

#[cfg(not(target_os = "windows"))]
fn copy_to_clipboard(_text: &str) -> bool {
    false
}

const WEBSTORE_ARSENAL_TEMPLATE: &str = include_str!("assets/webstore_arsenal_template.html");

fn extension_icon(record: &ExtensionRecord) -> Option<String> {
    let dir = PathBuf::from(&record.path);
    let text = fs::read_to_string(dir.join("manifest.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    let sizes = ["128", "96", "64", "48", "32", "16"];
    let pick = |obj: Option<&serde_json::Value>| -> Option<String> {
        let obj = obj?;
        for size in sizes {
            if let Some(path) = obj.get(size).and_then(|x| x.as_str()) {
                return Some(path.trim_start_matches('/').to_string());
            }
        }
        None
    };
    let relative = pick(manifest.get("icons"))
        .or_else(|| pick(manifest.pointer("/action/default_icon")))
        .or_else(|| pick(manifest.pointer("/browser_action/default_icon")))?;
    let path = dir.join(relative);
    if !path.is_file() {
        return None;
    }

    use base64::Engine;
    let bytes = fs::read(&path).ok()?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        _ => "image/png",
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

fn webstore_arsenal_js(profile: &Profile) -> String {
    let (palette_accent, palette_accent2, _, _, _) = theme_def(&profile.theme);
    let accent: &str = if profile.accent_color.is_empty() {
        palette_accent
    } else {
        &profile.accent_color
    };
    WEBSTORE_ARSENAL_TEMPLATE
        .replace("@@ACCENT@@", accent)
        .replace("@@ACCENT2@@", palette_accent2)
}

fn open_file(path: &PathBuf) {
    #[cfg(target_os = "windows")] { let _ = std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn(); }
    #[cfg(target_os = "macos")] { let _ = std::process::Command::new("open").arg(path).spawn(); }
    #[cfg(all(unix, not(target_os = "macos")))] { let _ = std::process::Command::new("xdg-open").arg(path).spawn(); }
}

fn reveal_file(path: &PathBuf) {
    #[cfg(target_os = "windows")] { let _ = std::process::Command::new("explorer").arg(format!("/select,{}", path.display())).spawn(); }
    #[cfg(target_os = "macos")] { let _ = std::process::Command::new("open").arg("-R").arg(path).spawn(); }
    #[cfg(all(unix, not(target_os = "macos")))] { if let Some(parent) = path.parent() { open_in_file_manager(&parent.to_path_buf()); } }
}

fn open_in_file_manager(dir: &PathBuf) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(dir).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(dir).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
    }
}

const MEDIA_ACTIVITY_JS: &str = include_str!("assets/media_activity_js.js");

const MUTE_JS: &str =
    "(function(){document.querySelectorAll('video,audio').forEach(function(m){m.muted=true})})()";

const UNMUTE_JS: &str =
    "(function(){document.querySelectorAll('video,audio').forEach(function(m){m.muted=false})})()";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_handles_local_and_explicit_urls() {
        assert_eq!(normalize("example.com", "google"), "https://example.com");
        assert_eq!(normalize("localhost:8080/path", "google"), "http://localhost:8080/path");
        assert_eq!(normalize("127.0.0.1:3000", "google"), "http://127.0.0.1:3000");
        assert_eq!(normalize("file:///C:/a b.html", "google"), "file:///C:/a b.html");
        assert_eq!(normalize("view-source:https://x.com", "google"), "view-source:https://x.com");
        assert_eq!(normalize("chrome-extension://abcd/manifest.json", "google"), "chrome-extension://abcd/manifest.json");
        assert!(normalize("hello world", "duckduckgo").contains("duckduckgo.com"));
    }

    #[test]
    fn js_escape_neutralizes_line_breaks_and_quotes() {
        assert_eq!(js_escape("a\\b\"c"), "a\\\\b\\\"c");
        assert_eq!(js_escape("a\nb\rc"), "a\\nb\\rc");
        assert_eq!(js_escape("\u{2028}\u{2029}"), "\\u2028\\u2029");
    }
}
