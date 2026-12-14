#![cfg(windows)]
#![windows_subsystem = "windows"]
//! disktray — system-tray indicator of free space on C:
//! icon = usage bar (green/orange/red), tooltip = exact numbers.
//! Right-click: Open diskhound / Refresh / Exit.

use std::ffi::c_void;
use std::ptr::null_mut;

#[path = "../sysmon_config.rs"]
mod sysmon_config;
use sysmon_config::{expand_path, IntegrationConfig, TrayConfig};

type HWND = *mut c_void;
type HICON = *mut c_void;
type HMENU = *mut c_void;
type HBRUSH = *mut c_void;
type HDC = *mut c_void;

#[repr(C)]
struct WndClassEx {
    cb_size: u32,
    style: u32,
    wnd_proc: usize,
    cls_extra: i32,
    wnd_extra: i32,
    inst: *mut c_void,
    icon: HICON,
    cursor: *mut c_void,
    hbr_background: HBRUSH,
    menu_name: *const u16,
    class_name: *const u16,
    icon_sm: HICON,
}
#[repr(C)]
struct Msg {
    hwnd: HWND,
    message: u32,
    w: usize,
    l: isize,
    time: u32,
    x: i32,
    y: i32,
    priv_: i32,
}
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}
#[repr(C)]
struct NotifyIconData {
    cb_size: u32,
    hwnd: HWND,
    uid: u32,
    flags: u32,
    msg: u32,
    icon: HICON,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    timeout_or_version: u32,
    info_title: [u16; 64],
    info_flags: u32,
    guid_item: [u8; 16],
    balloon_icon: HICON,
}
#[repr(C)]
struct BitmapInfo {
    hdr: BitmapInfoHeader,
    colors: [u32; 3],
}
#[repr(C)]
struct BitmapInfoHeader {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bpp: u16,
    compression: u32,
    size_image: u32,
    xppm: i32,
    yppm: i32,
    clr_used: u32,
    clr_important: u32,
}
#[repr(C)]
struct IconInfo {
    icon: i32,
    x: u32,
    y: u32,
    mask: *mut c_void,
    color: *mut c_void,
}

const WM_DESTROY: u32 = 0x0002;
const WM_TIMER: u32 = 0x0113;
const WM_COMMAND: u32 = 0x0111;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_TRAY: u32 = 0x8001;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const NIF_MESSAGE: u32 = 1;
const NIF_SHOWTIP: u32 = 0x80;
const NIF_GUID: u32 = 0x20;
// Stable notification-area identity: Windows can remember the user's pin/overflow choice.
const TRAY_GUID: [u8; 16] = [0x18, 0x5A, 0x2F, 0x7D, 0x64, 0x3D, 0x54, 0x4D, 0x9F, 0x39, 0x8F, 0x2C, 0xB2, 0xA1, 0xE5, 0x01];
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_BOTTOMALIGN: u32 = 0x0020;
const MF_STRING: u32 = 0;
const MF_CHECKED: u32 = 8;
const MF_SEPARATOR: u32 = 0x800;
const ID_SCROLL: usize = 5;
const ID_OPEN: usize = 1;
const ID_OPEN_ADMIN: usize = 4;
const ID_REFRESH: usize = 2;
const ID_EXIT: usize = 3;
const ID_RESTART_ADMIN: usize = 6;
const ID_WIDGET: usize = 7;
const ID_OPEN_CONFIG: usize = 8;
const ID_SETTINGS: usize = 9;
const ID_WORKSNAPS_TOKEN: usize = 10;
const ID_ACTION_BASE: usize = 1000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_EX_TOPMOST: u32 = 0x8;
const WS_EX_TOOLWINDOW: u32 = 0x80;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const SW_HIDE: i32 = 0;
const SW_SHOWNA: i32 = 8;
const WM_PAINT: u32 = 0x000F;
const WM_LBUTTONUP: u32 = 0x0202;

static WIDGET_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
static WIDGET_HWND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static MAIN_HWND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static FAST_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static TICK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static CFG_HWND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static LAST_PCT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
// widget tuning (persisted to sysmon_tray.ini)
static W_WIDTH: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(320);
static W_XOFF: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static W_FONTPC: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(60);
static W_BARH: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(3);

const MIN_WIDGET_WIDTH: i32 = 250;
const MAX_WIDGET_WIDTH: i32 = 1200;
const MIN_WIDGET_BAR_HEIGHT: i32 = 1;
const MAX_WIDGET_BAR_HEIGHT: i32 = 8;

fn max_widget_width() -> i32 {
    let screen_width = unsafe { GetSystemMetrics(0) };
    screen_width.saturating_sub(160).clamp(MIN_WIDGET_WIDTH, MAX_WIDGET_WIDTH)
}

fn clamp_widget_width(width: i32) -> i32 {
    width.clamp(MIN_WIDGET_WIDTH, max_widget_width())
}

fn clamp_widget_bar_height(height: i32) -> i32 {
    height.clamp(MIN_WIDGET_BAR_HEIGHT, MAX_WIDGET_BAR_HEIGHT)
}
// live metrics
static CPU_PCT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static RAM_PCT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static GPU_PCT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static GPU_TEMP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static CPU_TEMP: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static NVML_DEV: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static W_PCT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static CPU_USER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static CPU_SYS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static RAM_USED_DG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static RAM_TOTAL_DG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static POPUP_ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static POPUP_HWND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static POPUP_LINES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
static DVN_PCT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static DVN_RESET: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
static DVN_BAL: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(-1);
static CDX_SEC: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static CDX_RESET: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
static CDX_PCT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static PDH_Q: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static PDH_C: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static PREV_TIMES: std::sync::Mutex<(u64, u64, u64)> = std::sync::Mutex::new((0, 0, 0));

const COLOR_WHITE: u32 = 0x00FF_FFFF;
const COLOR_DIM: u32 = 0x00C0_C0C0;
const COLOR_WARN: u32 = 0x0000_8CFF;
const COLOR_YELLOW: u32 = 0x0000_D8D8;
const COLOR_RED: u32 = 0x0000_30D8;

#[derive(Clone)]
struct IntegrationStatus {
    id: String,
    label: String,
    display: String,
    popup: String,
    color: u32,
    segments: Vec<(String, u32)>,
}

static INTEGRATION_STATUSES: std::sync::Mutex<Vec<IntegrationStatus>> = std::sync::Mutex::new(Vec::new());
static CONFIG_CACHE: std::sync::Mutex<Option<TrayConfig>> = std::sync::Mutex::new(None);
static INTEGRATION_REFRESH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[repr(C)]
struct MemoryStatus {
    len: u32,
    load: u32,
    total_phys: u64,
    avail_phys: u64,
    total_pf: u64,
    avail_pf: u64,
    total_v: u64,
    avail_v: u64,
    ext_v: u64,
}
#[repr(C)]
struct FileTime {
    lo: u32,
    hi: u32,
}
#[repr(C)]
struct SystemTime {
    year: u16, month: u16, dow: u16, day: u16,
    hour: u16, minute: u16, second: u16, ms: u16,
}
#[repr(C)]
struct PdhValue {
    status: u32,
    _pad: u32,
    val: f64,
}
#[repr(C)]
struct PdhItem {
    name: *mut u16,
    fmt: PdhValue,
}

#[repr(C)]
struct PaintStruct {
    hdc: HDC,
    erase: i32,
    rc: Rect,
    restore: i32,
    inc_update: i32,
    reserved: [u8; 32],
}

#[link(name = "user32")]
unsafe extern "system" {
    fn RegisterClassExW(w: *const WndClassEx) -> u16;
    fn CreateWindowExW(e: u32, c: *const u16, n: *const u16, s: u32, x: i32, y: i32, w: i32, h: i32, p: HWND, m: HMENU, i: *mut c_void, l: *mut c_void) -> HWND;
    fn DefWindowProcW(h: HWND, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: HWND, mn: u32, mx: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(c: i32);
    fn SetTimer(h: HWND, id: usize, ms: u32, f: usize) -> usize;
    fn DestroyWindow(h: HWND) -> i32;
    fn GetModuleHandleW(n: *const u16) -> *mut c_void;
    fn LoadCursorW(i: *mut c_void, c: usize) -> *mut c_void;
    fn CreatePopupMenu() -> HMENU;
    fn AppendMenuW(m: HMENU, f: u32, id: usize, t: *const u16) -> i32;
    fn TrackPopupMenu(m: HMENU, f: u32, x: i32, y: i32, r: i32, h: HWND, rr: *const c_void) -> i32;
    fn DestroyMenu(m: HMENU) -> i32;
    fn GetCursorPos(p: *mut Point) -> i32;
    fn SetForegroundWindow(h: HWND) -> i32;
    fn GetDC(h: HWND) -> HDC;
    fn LoadImageW(i: *mut c_void, n: *const u16, t: u32, w: i32, h: i32, f: u32) -> HICON;
    fn GetModuleFileNameW(m: *mut c_void, b: *mut u16, n: u32) -> u32;
    fn ReleaseDC(h: HWND, d: HDC) -> i32;
    fn MessageBoxW(h: HWND, t: *const u16, c: *const u16, f: u32) -> i32;
    fn FindWindowW(c: *const u16, n: *const u16) -> HWND;
    fn FindWindowExW(p: HWND, ch: HWND, c: *const u16, n: *const u16) -> HWND;
    fn GetWindowRect(h: HWND, r: *mut Rect) -> i32;
    fn MoveWindow(h: HWND, x: i32, y: i32, w: i32, hh: i32, r: i32) -> i32;
    fn ShowWindow(h: HWND, c: i32) -> i32;
    fn InvalidateRect(h: HWND, r: *const Rect, e: i32) -> i32;
    fn BeginPaint(h: HWND, p: *mut PaintStruct) -> HDC;
    fn EndPaint(h: HWND, p: *const PaintStruct) -> i32;
    fn FillRect(d: HDC, r: *const Rect, b: HBRUSH) -> i32;
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
    fn SetProcessDPIAware() -> i32;
    fn GetWindowTextW(h: HWND, b: *mut u16, n: i32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn SetWindowTextW(h: HWND, t: *const u16) -> i32;
    fn GetDlgItem(h: HWND, id: i32) -> HWND;
    fn SendMessageW(h: HWND, m: u32, w: usize, l: isize) -> isize;
    fn SetWindowPos(h: HWND, ins: isize, x: i32, y: i32, w: i32, hh: i32, f: u32) -> i32;
    fn SetWindowsHookExW(id: i32, f: usize, m: *mut c_void, t: u32) -> *mut c_void;
    fn CallNextHookEx(h: *mut c_void, c: i32, w: usize, l: isize) -> isize;
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn Shell_NotifyIconW(m: u32, d: *mut NotifyIconData) -> i32;
    fn ShellExecuteW(h: HWND, op: *const u16, f: *const u16, p: *const u16, d: *const u16, s: i32) -> isize;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateMutexW(a: *mut c_void, own: i32, n: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
    fn GetDiskFreeSpaceExW(d: *const u16, free_caller: *mut u64, total: *mut u64, total_free: *mut u64) -> i32;
    fn GlobalMemoryStatusEx(m: *mut MemoryStatus) -> i32;
    fn GetSystemTimes(idle: *mut FileTime, kern: *mut FileTime, user: *mut FileTime) -> i32;
    fn LoadLibraryW(n: *const u16) -> *mut c_void;
    fn GetProcAddress(m: *mut c_void, n: *const u8) -> *mut c_void;
    fn GetCurrentThread() -> isize;
    fn SetThreadAffinityMask(h: isize, mask: usize) -> usize;
    fn GetTickCount64() -> u64;
    fn FileTimeToSystemTime(ft: *const FileTime, st: *mut SystemTime) -> i32;
    fn FileTimeToLocalFileTime(ft: *const FileTime, lft: *mut FileTime) -> i32;
}
// pdh.dll is loaded dynamically: this keeps the tray portable and avoids a
// build-time dependency on the MinGW PDH import library.
type PdhOpenQueryWFn = unsafe extern "system" fn(*const u16, usize, *mut *mut c_void) -> u32;
type PdhAddEnglishCounterWFn = unsafe extern "system" fn(*mut c_void, *const u16, usize, *mut *mut c_void) -> u32;
type PdhCollectQueryDataFn = unsafe extern "system" fn(*mut c_void) -> u32;
type PdhGetFormattedCounterArrayWFn = unsafe extern "system" fn(*mut c_void, u32, *mut u32, *mut u32, *mut u8) -> u32;
static PDH_COLLECT_FN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static PDH_ARRAY_FN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(d: HDC) -> HDC;
    fn CreateDIBSection(d: HDC, i: *const BitmapInfo, u: u32, bits: *mut *mut u32, s: *mut c_void, off: u32) -> *mut c_void;
    fn CreateSolidBrush(c: u32) -> HBRUSH;
    fn CreatePen(s: i32, w: i32, c: u32) -> *mut c_void;
    fn SelectObject(d: HDC, o: *mut c_void) -> *mut c_void;
    fn Rectangle(d: HDC, l: i32, t: i32, r: i32, b: i32) -> i32;
    fn DeleteObject(o: *mut c_void) -> i32;
    fn DeleteDC(d: HDC) -> i32;
    fn CreateBitmap(w: i32, h: i32, p: u32, b: u32, bits: *const c_void) -> *mut c_void;
    fn CreateIconIndirect(i: *mut IconInfo) -> HICON;
    fn DestroyIcon(i: HICON) -> i32;
}
#[link(name = "user32")]
unsafe extern "system" {
    fn DrawTextW(d: HDC, t: *const u16, n: i32, r: *mut Rect, f: u32) -> i32;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateFontW(h: i32, w: i32, e: i32, o: i32, wt: i32, i: u32, u: u32, s: u32, cs: u32, op: u32, cp: u32, q: u32, pf: u32, f: *const u16) -> *mut c_void;
    fn SetTextColor(d: HDC, c: u32) -> u32;
    fn SetBkMode(d: HDC, m: i32) -> i32;
}

#[repr(C)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fmt_gb(b: u64) -> String {
    format!("{:.1}", b as f64 / 1_073_741_824.0)
}

/// (free bytes, total bytes)
fn c_space() -> Option<(u64, u64)> {
    let (mut free, mut total, mut tf) = (0u64, 0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(wide("C:\\").as_ptr(), &mut free, &mut total, &mut tf) };
    if ok != 0 {
        Some((free, total))
    } else {
        None
    }
}

fn exe_dir() -> String {
    let mut buf = [0u16; 600];
    let n = unsafe { GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), 600) };
    let p = String::from_utf16_lossy(&buf[..n as usize]);
    std::path::Path::new(&p)
        .parent()
        .map(|d| d.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".to_string())
}

fn app_data_dir() -> String {
    let base = std::env::var("LOCALAPPDATA")
        .unwrap_or_else(|_| format!("{}\\AppData\\Local", std::env::var("USERPROFILE").unwrap_or_default()));
    format!("{base}\\DeskUtils")
}

fn config_path() -> String {
    format!("{}\\sysmon_tray.json", app_data_dir())
}

fn migrate_legacy_config() {
    let target = config_path();
    let legacy_json = format!("{}\\sysmon_tray.json", exe_dir());
    if legacy_json == target || !std::path::Path::new(&legacy_json).exists() || std::path::Path::new(&target).exists() {
        return;
    }
    if let Some(parent) = std::path::Path::new(&target).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::copy(&legacy_json, &target);
    let legacy_ini = format!("{}\\sysmon_tray.ini", exe_dir());
    let target_ini = ini_path();
    if std::path::Path::new(&legacy_ini).exists() && !std::path::Path::new(&target_ini).exists() {
        let _ = std::fs::copy(&legacy_ini, &target_ini);
    }
}

fn config_snapshot() -> TrayConfig {
    if let Ok(mut cache) = CONFIG_CACHE.lock() {
        if cache.is_none() {
            *cache = Some(sysmon_config::load_or_default(&config_path()));
        }
        if let Some(cfg) = cache.as_ref() {
            return cfg.clone();
        }
    }
    TrayConfig::default()
}

fn reload_config() -> TrayConfig {
    let cfg = sysmon_config::load_or_default(&config_path());
    if let Ok(mut cache) = CONFIG_CACHE.lock() {
        *cache = Some(cfg.clone());
    }
    cfg
}

fn apply_widget_config(cfg: &TrayConfig) {
    use std::sync::atomic::Ordering::Relaxed;
    W_WIDTH.store(clamp_widget_width(cfg.widget.width), Relaxed);
    W_XOFF.store(cfg.widget.x_offset, Relaxed);
    W_FONTPC.store(cfg.widget.font_percent, Relaxed);
    W_BARH.store(clamp_widget_bar_height(cfg.widget.bar_height), Relaxed);
}

/// live bar-chart icon: 4 bars (CPU/RAM/GPU/C:) drawn pixel-wise
fn make_icon(free: u64, total: u64) -> HICON {
    let pct = (free as f64 / total.max(1) as f64 * 100.0).round().clamp(0.0, 100.0) as u32;
    // staircase: 4 ascending bars; lit count = free% level
    // lit = white (orange if <20%), unlit = gray
    let lit = ((100 - pct) / 25).min(4) as usize; // used% -> steps
    let (lc, uc) = if pct < 20 { (0xFF00_8CFFu32, 0xFF60_6060) } else { (0xFFFF_FFFF, 0xFF60_6060) };
    let bars = [
        (4u32, if lit >= 1 { lc } else { uc }),
        (7u32, if lit >= 2 { lc } else { uc }),
        (10u32, if lit >= 3 { lc } else { uc }),
        (13u32, if lit >= 4 { lc } else { uc }),
    ];
    unsafe {
        let bi = BitmapInfo {
            hdr: BitmapInfoHeader {
                size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                w: 16, h: -16, // top-down
                planes: 1, bpp: 32, compression: 0,
                size_image: 0, xppm: 0, yppm: 0, clr_used: 0, clr_important: 0,
            },
            colors: [0; 3],
        };
        let mut bits: *mut u32 = null_mut();
        let bmp = CreateDIBSection(null_mut(), &bi, 0, &mut bits, null_mut(), 0);
        if !bmp.is_null() && !bits.is_null() {
            let px = std::slice::from_raw_parts_mut(bits, 256);
            for p in px.iter_mut() { *p = 0xFF20_2020; } // dark bg
            // monitor frame
            for i in 0..16 {
                px[i] = 0xFFA0_A0A0;
                px[15 * 16 + i] = 0xFFA0_A0A0;
                px[i * 16] = 0xFFA0_A0A0;
                px[i * 16 + 15] = 0xFFA0_A0A0;
            }
            // 4 bars, evenly spread across the frame (x = 2,5,8,11 + 3px wide)
            for (i, (v, col)) in bars.iter().enumerate() {
                let bh = *v as usize;
                let x0 = 2 + i * 3;
                for y in (15 - bh)..15 {
                    for x in x0..(x0 + 2) {
                        px[y * 16 + x] = *col;
                    }
                }
            }
            let zero = [0u8; 64];
            let mask = CreateBitmap(16, 16, 1, 1, zero.as_ptr() as *const c_void);
            let mut ii = IconInfo { icon: 1, x: 0, y: 0, mask, color: bmp };
            let h = CreateIconIndirect(&mut ii);
            DeleteObject(mask); DeleteObject(bmp);
            if !h.is_null() { return h; }
        }
        if !bmp.is_null() { DeleteObject(bmp); }
        // fallback: pre-generated percent icon
        let path = format!("{}\\tray-{}.ico", exe_dir(), pct);
        LoadImageW(null_mut(), wide(&path).as_ptr(), 1, 16, 16, 0x10)
    }
}

// ---- taskbar widget: small window parked left of TrayNotifyWnd ----

fn widget_rect() -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let tray = FindWindowW(wide("Shell_TrayWnd").as_ptr(), std::ptr::null());
        if tray.is_null() {
            return None;
        }
        let notify = FindWindowExW(tray, null_mut(), wide("TrayNotifyWnd").as_ptr(), std::ptr::null());
        if notify.is_null() {
            return None;
        }
        let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
        if GetWindowRect(notify, &mut r) == 0 {
            return None;
        }
        use std::sync::atomic::Ordering::Relaxed;
        let w = W_WIDTH.load(Relaxed);
        let xoff = W_XOFF.load(Relaxed);
        // inset: keep taskbar borders visible, slimmer than full height
        Some((r.left - w + xoff, r.top + 4, w, r.bottom - r.top - 8))
    }
}

fn park_widget() {
    use std::sync::atomic::Ordering::Relaxed;
    let hw = WIDGET_HWND.load(Relaxed) as HWND;
    if hw.is_null() {
        return;
    }
    if !WIDGET_ON.load(Relaxed) {
        unsafe { ShowWindow(hw, SW_HIDE) };
        return;
    }
    if let Some((x, y, w, h)) = widget_rect() {
        unsafe {
            // re-assert TOPMOST every call: the taskbar raises itself above
            // our window on clicks (SWP_NOACTIVATE|SWP_SHOWWINDOW)
            SetWindowPos(hw, -1, x, y, w, h, 0x10 | 0x40);
            InvalidateRect(hw, std::ptr::null(), 1);
        }
    }
}

#[repr(C)]
struct MsllHook {
    pt: Point,
    mouse_data: u32,
    flags: u32,
    time: u32,
    extra: usize,
}

unsafe extern "system" fn mouse_hook(code: i32, w: usize, l: isize) -> isize {
    use std::sync::atomic::Ordering::Relaxed;
    if code >= 0 {
        // WM_LBUTTONDOWN | WM_RBUTTONDOWN
        if w == 0x0201 || w == 0x0204 {
            let m = &*(l as *const MsllHook);
            if let Some((_, ty, _, _)) = widget_rect() {
                if m.pt.y >= ty {
                    // click on taskbar -> fast z-order re-assert for 600ms
                    FAST_UNTIL.store(GetTickCount64() + 5000, Relaxed);
                }
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, w, l)
}

fn raise_widget() {
    use std::sync::atomic::Ordering::Relaxed;
    let hw = WIDGET_HWND.load(Relaxed) as HWND;
    if hw.is_null() || !WIDGET_ON.load(Relaxed) {
        return;
    }
    unsafe {
        // SWP_NOSIZE|SWP_NOMOVE|SWP_NOACTIVATE
        SetWindowPos(hw, -1, 0, 0, 0, 0, 0x1 | 0x2 | 0x10);
    }
}

fn ft_u64(f: &FileTime) -> u64 {
    ((f.hi as u64) << 32) | f.lo as u64
}

fn init_pdh() {
    use std::sync::atomic::Ordering::Relaxed;
    unsafe {
        let m = LoadLibraryW(wide("pdh.dll").as_ptr());
        if m.is_null() {
            return;
        }
        let open_ptr = GetProcAddress(m, b"PdhOpenQueryW\0".as_ptr());
        let add_ptr = GetProcAddress(m, b"PdhAddEnglishCounterW\0".as_ptr());
        let collect_ptr = GetProcAddress(m, b"PdhCollectQueryData\0".as_ptr());
        let array_ptr = GetProcAddress(m, b"PdhGetFormattedCounterArrayW\0".as_ptr());
        if open_ptr.is_null() || add_ptr.is_null() || collect_ptr.is_null() || array_ptr.is_null() {
            return;
        }
        let open: PdhOpenQueryWFn = std::mem::transmute(open_ptr);
        let add: PdhAddEnglishCounterWFn = std::mem::transmute(add_ptr);
        let collect: PdhCollectQueryDataFn = std::mem::transmute(collect_ptr);
        let mut q: *mut c_void = null_mut();
        if open(std::ptr::null(), 0, &mut q) != 0 {
            return;
        }
        let mut c: *mut c_void = null_mut();
        if add(
            q,
            wide("\\GPU Engine(*)\\Utilization Percentage").as_ptr(),
            0,
            &mut c,
        ) != 0
        {
            return;
        }
        collect(q);
        PDH_COLLECT_FN.store(collect_ptr as usize, Relaxed);
        PDH_ARRAY_FN.store(array_ptr as usize, Relaxed);
        PDH_Q.store(q as usize, Relaxed);
        PDH_C.store(c as usize, Relaxed);
    }
}

type NvmlTemp = unsafe extern "system" fn(*mut c_void, u32, *mut u32) -> u32;
static NVML_TEMP_FN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn init_nvml() {
    use std::sync::atomic::Ordering::Relaxed;
    unsafe {
        for p in ["nvml.dll", "C:\\Windows\\System32\\nvml.dll"] {
            let m = LoadLibraryW(wide(p).as_ptr());
            if m.is_null() {
                continue;
            }
            type Init = unsafe extern "system" fn() -> u32;
            type ByIdx = unsafe extern "system" fn(u32, *mut *mut c_void) -> u32;
            let i = GetProcAddress(m, b"nvmlInit_v2\0".as_ptr());
            let b = GetProcAddress(m, b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr());
            let t = GetProcAddress(m, b"nvmlDeviceGetTemperature\0".as_ptr());
            if !i.is_null() && !b.is_null() && !t.is_null() {
                let init: Init = std::mem::transmute(i);
                let byidx: ByIdx = std::mem::transmute(b);
                let temp: NvmlTemp = std::mem::transmute(t);
                if init() == 0 {
                    let mut dev: *mut c_void = null_mut();
                    if byidx(0, &mut dev) == 0 {
                        NVML_DEV.store(dev as usize, Relaxed);
                        NVML_TEMP_FN.store(t as usize, Relaxed);
                    }
                }
            }
            return;
        }
    }
}

// ---- CPU temp via PawnIO (no LHM needed) ----
// PawnIOLib.dll API: open/load(blob)/execute(fn, in, out)
type PawnOpen = unsafe extern "system" fn(*mut isize) -> i32;
type PawnLoad = unsafe extern "system" fn(isize, *const u8, usize) -> i32;
type PawnExec = unsafe extern "system" fn(isize, *const u8, *const u64, usize, *mut u64, usize, *mut usize) -> i32;

static PAWN_HANDLE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static PAWN_EXEC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn pawnio_diag(message: &str) {
    use std::io::Write;
    let path = std::env::temp_dir().join("sysmon-pawnio.log");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "pid={} {message}", std::process::id());
    }
}

fn init_pawnio() {
    use std::sync::atomic::Ordering::Relaxed;
    type PawnClose = unsafe extern "system" fn(isize) -> i32;
    // SAFETY: ABI matches the installed PawnIOLib.h. Validate raw export
    // addresses before creating non-null function pointers. Keep the DLL
    // loaded for the lifetime of the published executor pointer.
    unsafe {
        let m = LoadLibraryW(wide("C:\\Program Files\\PawnIO\\PawnIOLib.dll").as_ptr());
        if m.is_null() {
            pawnio_diag(&format!("LoadLibrary failed: {}", GetLastError()));
            return;
        }
        let o = GetProcAddress(m, c"pawnio_open".as_ptr().cast());
        let l = GetProcAddress(m, c"pawnio_load".as_ptr().cast());
        let e = GetProcAddress(m, c"pawnio_execute".as_ptr().cast());
        let c = GetProcAddress(m, c"pawnio_close".as_ptr().cast());
        if o.is_null() || l.is_null() || e.is_null() || c.is_null() {
            pawnio_diag(&format!("missing export: open={o:p} load={l:p} exec={e:p} close={c:p}"));
            return;
        }
        let open: PawnOpen = std::mem::transmute(o);
        let load: PawnLoad = std::mem::transmute(l);
        let close: PawnClose = std::mem::transmute(c);
        let mut h = 0isize;
        let hr = open(&mut h);
        pawnio_diag(&format!("open hr=0x{:08X} handle=0x{h:X}", hr as u32));
        if hr < 0 || h == 0 { return; }
        let blob = include_bytes!("IntelMSR.bin");
        let hr = load(h, blob.as_ptr(), blob.len());
        pawnio_diag(&format!("load hr=0x{:08X} blob_bytes={}", hr as u32, blob.len()));
        if hr < 0 {
            close(h);
            return;
        }
        PAWN_HANDLE.store(h, Relaxed);
        PAWN_EXEC.store(e as usize, Relaxed);
        pawnio_diag("ready");
    }
}

/// read MSR on the current core; returns None on failure
fn read_msr(msr: u64) -> Option<u64> {
    use std::sync::atomic::Ordering::Relaxed;
    let (h, ef) = (PAWN_HANDLE.load(Relaxed), PAWN_EXEC.load(Relaxed));
    if h == 0 || ef == 0 {
        return None;
    }
    unsafe {
        let f: PawnExec = std::mem::transmute(ef);
        let inp = [msr];
        let mut out = [0u64; 1];
        let mut ret = 0usize;
        let hr = f(
            h,
            b"ioctl_read_msr\0".as_ptr(),
            inp.as_ptr(),
            1,
            out.as_mut_ptr(),
            1,
            &mut ret,
        );
static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
if N.fetch_add(1, Relaxed) < 32 {
    pawnio_diag(&format!("msr=0x{msr:X} hr=0x{:08X} ret={ret} raw=0x{:016X}",
                         hr as u32, out[0]));
}
if hr >= 0 && ret == 1 { Some(out[0]) } else { None }
    }
}

fn cpu_temp() -> Option<i32> {
    unsafe {
        // TjMax from MSR 0x1A2 (MSR_TEMPERATURE_TARGET), bits 23:16
        let tj = read_msr(0x1A2)?;
        let tjmax = ((tj >> 16) & 0xFF) as i32;
        if !(60..=120).contains(&tjmax) {
            return None;
        }
        let mut hottest: Option<i32> = None;
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(8).min(64);
        let th = GetCurrentThread();
        for c in 0..cores {
            let previous = SetThreadAffinityMask(th, 1usize << c);
            if previous == 0 { continue; }
            let sample = read_msr(0x19C);
            SetThreadAffinityMask(th, previous);
            if let Some(v) = sample {
                if v & (1u64 << 31) == 0 { continue; }
                let delta = ((v >> 16) & 0x7F) as i32;
                let t = tjmax - delta;
                hottest = Some(hottest.map_or(t, |h| h.max(t)));
            }
        }
        hottest
    }
}

fn newest_jsonl(dir: &std::path::Path) -> Option<std::path::PathBuf> {
    // sessions/YYYY/MM/DD/*.jsonl -> pick max year, then month, then day, newest file
    let years = std::fs::read_dir(dir).ok()?;
    let mut yv: Vec<_> = years.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    yv.sort();
    let y = yv.last()?;
    let mut mv: Vec<_> = std::fs::read_dir(y).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    mv.sort();
    let m = mv.last()?;
    let mut dv: Vec<_> = std::fs::read_dir(m).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    dv.sort();
    let d = dv.last()?;
    let mut fv: Vec<_> = std::fs::read_dir(d).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.extension().map_or(false, |x| x == "jsonl")).collect();
    fv.sort_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok());
    fv.pop()
}

fn parse_cdx(path: &std::path::Path) -> Option<i32> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let start = len.saturating_sub(256 * 1024);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let s = String::from_utf8_lossy(&buf);
    let rl = s.rfind("\"rate_limits\"")?;
    let tail = &s[rl..];
    let key = "\"primary\":{\"used_percent\":";
    let p = tail.find(key)? + key.len();
    let num: String = tail[p..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    // resets_at for the same primary window
    if let Some(r) = tail[p..].find("\"resets_at\":") {
        let rs: String = tail[p + r + 12..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(v) = rs.parse::<i64>() {
            CDX_RESET.store(v, std::sync::atomic::Ordering::Relaxed);
        }
    }
    num.parse::<f64>().ok().map(|v| v.round() as i32)
}

fn read_dvn() -> Option<i32> {
    let home = std::env::var("USERPROFILE").ok()?;
    let txt = std::fs::read_to_string(format!("{home}\\.devin_usage.json")).ok()?;
    let i = txt.find("\"weekly_left\":")? + 14;
    let v: String = txt[i..].trim_start().chars().take_while(|c| c.is_ascii_digit()).collect();
    v.parse::<i32>().ok()
}

fn parse_dvn_credentials(txt: &str) -> Option<(String, String)> {
    let get = |k: &str| -> Option<String> {
        for l in txt.lines() {
            let l = l.trim();
            if l.starts_with('#') || !l.contains('=') { continue; }
            let (a, b) = l.split_once('=')?;
            if a.trim() == k { return Some(b.trim().trim_matches('"').trim_matches('\'').to_string()); }
        }
        None
    };
    Some((get("api_server_url")?, get("windsurf_api_key")?))
}

fn dvn_credentials(custom_path: &str) -> Option<(String, String)> {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    if !custom_path.is_empty() {
        return std::fs::read_to_string(expand_path(custom_path, &exe_dir()))
            .ok()
            .and_then(|txt| parse_dvn_credentials(&txt));
    }
    let txt = [
        format!("{home}\\.devin\\credentials.toml"),
        format!("{home}\\.local\\share\\devin\\credentials.toml"),
        r"\\wsl.localhost\Ubuntu\home\therceman\.local\share\devin\credentials.toml".to_string(),
    ].iter().find_map(|p| std::fs::read_to_string(p).ok())?;
    parse_dvn_credentials(&txt)
}

#[derive(Clone, Copy)]
struct DvnData {
    pct: i32,
    reset: i64,
    balance_micros: i64,
}

fn fetch_dvn(cfg: &IntegrationConfig) -> Option<DvnData> {
    use std::os::windows::process::CommandExt;
    let (url, key) = dvn_credentials(&cfg.credentials_path)?;
    let body = format!("{{\"metadata\":{{\"apiKey\":\"{key}\",\"ideName\":\"devin-cli\",\"ideVersion\":\"3000.11.234\",\"extensionName\":\"devin-cli\",\"extensionVersion\":\"3000.11.234\"}}}}");
    let ep = format!("{}/exa.seat_management_pb.SeatManagementService/GetUserStatus", url.trim_end_matches('/'));
    let out = std::process::Command::new("curl.exe")
        .args(["-s", "--max-time", "20", "-X", "POST", &ep,
               "-H", "Content-Type: application/json", "-H", "Connect-Protocol-Version: 1",
               "-d", &body])
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    let txt = String::from_utf8_lossy(&out.stdout);
    if !txt.contains("userStatus") { return None; }
    let num = |key: &str| -> Option<i64> {
        let i = txt.find(key)? + key.len();
        let v: String = txt[i..].trim_start().trim_start_matches('"')
            .chars().take_while(|c| c.is_ascii_digit() || *c == '-').collect();
        v.parse::<i64>().ok()
    };
    Some(DvnData {
        // proto3 omits zero scalars -> missing = 0% left
        pct: num("\"weeklyQuotaRemainingPercent\":").unwrap_or(0) as i32,
        reset: num("\"weeklyQuotaResetAtUnix\":").unwrap_or(0),
        balance_micros: num("\"overageBalanceMicros\":").unwrap_or(0),
    })
}

fn read_cdx() -> Option<i32> {
    let home = std::env::var("USERPROFILE").unwrap_or_default();
    // fresh cache written by codex_ping.ps1 (cheap direct API ping)
    let cache = format!("{home}\\.codex\\limits_cache.json");
    if let Ok(md) = std::fs::metadata(&cache) {
        let fresh = md.modified().ok().and_then(|m| m.elapsed().ok()).map_or(false, |e| e.as_secs() < 2400);
        if fresh {
            if let Ok(txt) = std::fs::read_to_string(&cache) {
                let num = |key: &str| -> Option<String> {
                    let i = txt.find(key)? + key.len();
                    Some(txt[i..].trim_start().chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect())
                };
                if let Some(sec) = num("\"secondary_used\":").and_then(|v| v.parse::<f64>().ok()) {
                    CDX_SEC.store(sec.round() as i32, std::sync::atomic::Ordering::Relaxed);
                }
                if let Some(p) = num("\"primary_used\":") {
                    if let Some(f) = p.parse::<f64>().ok() {
                        if let Some(r) = num("\"primary_reset\":").and_then(|v| v.parse::<i64>().ok()) {
                            CDX_RESET.store(r, std::sync::atomic::Ordering::Relaxed);
                        }
                        return Some(f.round() as i32);
                    }
                }
            }
        }
    }
    let cands = [
        format!("{home}\\.codex\\sessions"),
        r"\\wsl.localhost\Ubuntu\home\therceman\.codex\sessions".to_string(),
    ];
    let mut best: Option<(std::time::SystemTime, i32)> = None;
    for c in cands {
        let dir = std::path::Path::new(&c);
        if let Some(f) = newest_jsonl(dir) {
            let mt = std::fs::metadata(&f).and_then(|m| m.modified()).ok();
            if let (Some(mt), Some(pct)) = (mt, parse_cdx(&f)) {
                if best.map_or(true, |(bt, _)| mt > bt) {
                    best = Some((mt, pct));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

fn json_number(v: &serde_json::Value, key: &str) -> Option<f64> {
    let x = v.get(key)?;
    x.as_f64().or_else(|| x.as_str()?.parse::<f64>().ok())
}

fn json_i64(v: &serde_json::Value, key: &str) -> Option<i64> {
    json_number(v, key).map(|x| x as i64)
}

fn json_string(v: &serde_json::Value, key: &str) -> Option<String> {
    v.get(key)?.as_str().map(str::to_string)
}

fn read_json_path(path: &str) -> Option<serde_json::Value> {
    let txt = std::fs::read_to_string(expand_path(path, &exe_dir())).ok()?;
    serde_json::from_str(&txt).ok()
}

fn codex_status(cfg: &IntegrationConfig) -> IntegrationStatus {
    let mut primary_used: Option<i32> = None;
    let mut secondary_used: Option<i32> = None;
    let mut primary_reset = 0i64;
    let mut secondary_reset = 0i64;
    let mut acct = cfg.label.clone();

    let cache_path = expand_path(&cfg.cache_path, &exe_dir());
    let fresh = std::fs::metadata(&cache_path).ok()
        .and_then(|m| m.modified().ok())
        .and_then(|m| m.elapsed().ok())
        .map_or(false, |e| e.as_secs() < 2400);
    if fresh {
        if let Some(v) = read_json_path(&cfg.cache_path) {
            primary_used = json_number(&v, "primary_used").map(|x| x.round() as i32);
            secondary_used = json_number(&v, "secondary_used").map(|x| x.round() as i32);
            primary_reset = json_i64(&v, "primary_reset").unwrap_or(0);
            secondary_reset = json_i64(&v, "secondary_reset").unwrap_or(0);
            acct = json_string(&v, "acct").unwrap_or_else(|| cfg.label.clone());
        }
    }
    if primary_used.is_none() {
        let sessions = if cfg.sessions_path.is_empty() {
            r"%USERPROFILE%\.codex\sessions".to_string()
        } else {
            cfg.sessions_path.clone()
        };
        let dir = std::path::PathBuf::from(expand_path(&sessions, &exe_dir()));
        if let Some(f) = newest_jsonl(&dir) {
            primary_used = parse_cdx(&f);
        }
    }

    use std::sync::atomic::Ordering::Relaxed;
    if let Some(p) = primary_used { CDX_PCT.store(p, Relaxed); }
    if let Some(s) = secondary_used { CDX_SEC.store(s, Relaxed); }
    if primary_reset > 0 { CDX_RESET.store(primary_reset, Relaxed); }

    let display = primary_used.map(|p| format!("{}%", (100 - p).max(0))).unwrap_or_else(|| "—".into());
    let color = if primary_used.unwrap_or(0) >= 80 { COLOR_WARN } else { COLOR_WHITE };
    let popup = format!(
        "Codex [{}]: {}{}",
        acct,
        primary_used.map(|p| {
            if primary_reset > 0 {
                format!("{}% 5h ({})", 100 - p, local_hhmm(primary_reset))
            } else {
                format!("{}% 5h", 100 - p)
            }
        }).unwrap_or_else(|| "— 5h".into()),
        secondary_used.map(|s| format!(
            " {}% weekly{}",
            100 - s,
            if secondary_reset > 0 { format!(" ({})", local_dmhm(secondary_reset)) } else { String::new() }
        )).unwrap_or_default()
    );
    IntegrationStatus { id: cfg.id.clone(), label: cfg.label.clone(), display, popup, color, segments: Vec::new() }
}

fn read_devin_cache(path: &str) -> Option<(i32, i64, i64)> {
    let v = read_json_path(path)?;
    let pct = json_i64(&v, "weekly_left")?;
    let reset = json_i64(&v, "resets_at").unwrap_or(0);
    let balance_micros = json_number(&v, "balance").map(|x| (x * 1_000_000.0) as i64).unwrap_or(0);
    Some((pct as i32, reset, balance_micros))
}

fn devin_status(cfg: &IntegrationConfig, live: Option<DvnData>) -> IntegrationStatus {
    let cache = if cfg.cache_path.is_empty() {
        read_devin_cache(r"%USERPROFILE%\.devin_usage.json")
    } else {
        read_devin_cache(&cfg.cache_path)
    };
    let (pct, reset, balance_micros) = live
        .map(|d| (d.pct, d.reset, d.balance_micros))
        .or(cache)
        .unwrap_or((-1, 0, 0));

    use std::sync::atomic::Ordering::Relaxed;
    if pct >= 0 { DVN_PCT.store(pct, Relaxed); }
    if reset > 0 { DVN_RESET.store(reset, Relaxed); }
    DVN_BAL.store(balance_micros, Relaxed);

    let display = if pct >= 0 { format!("{}%", pct) } else { "—".into() };
    let color = if pct >= 0 && pct < 20 { COLOR_WARN } else { COLOR_WHITE };
    let popup = if pct >= 0 {
        format!(
            "Devin [{}]: {}% weekly{}{}",
            cfg.label,
            pct,
            if reset > 0 { format!(" ({})", local_dmhm(reset)) } else { String::new() },
            if balance_micros != 0 { format!(" ${:.2}", balance_micros as f64 / 1e6) } else { String::new() }
        )
    } else {
        format!("Devin [{}]: — weekly", cfg.label)
    };
    IntegrationStatus { id: cfg.id.clone(), label: cfg.label.clone(), display, popup, color, segments: Vec::new() }
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

type InternetOpenWFn = unsafe extern "system" fn(*const u16, u32, *const u16, *const u16, u32) -> *mut c_void;
type InternetOpenUrlWFn = unsafe extern "system" fn(*mut c_void, *const u16, *const u16, u32, u32, usize) -> *mut c_void;
type InternetReadFileFn = unsafe extern "system" fn(*mut c_void, *mut u8, u32, *mut u32) -> i32;
type InternetCloseHandleFn = unsafe extern "system" fn(*mut c_void) -> i32;
type InternetSetOptionWFn = unsafe extern "system" fn(*mut c_void, u32, *const u32, u32) -> i32;

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

fn wininet_get(url: &str, token: &str) -> Result<String, String> {
    unsafe {
        let module = LoadLibraryW(wide("wininet.dll").as_ptr());
        if module.is_null() {
            return Err("wininet.dll unavailable".into());
        }
        let open_ptr = GetProcAddress(module, b"InternetOpenW\0".as_ptr());
        let open_url_ptr = GetProcAddress(module, b"InternetOpenUrlW\0".as_ptr());
        let read_ptr = GetProcAddress(module, b"InternetReadFile\0".as_ptr());
        let close_ptr = GetProcAddress(module, b"InternetCloseHandle\0".as_ptr());
        let set_option_ptr = GetProcAddress(module, b"InternetSetOptionW\0".as_ptr());
        if open_ptr.is_null() || open_url_ptr.is_null() || read_ptr.is_null() || close_ptr.is_null() {
            return Err("wininet exports unavailable".into());
        }
        let open: InternetOpenWFn = std::mem::transmute(open_ptr);
        let open_url: InternetOpenUrlWFn = std::mem::transmute(open_url_ptr);
        let read: InternetReadFileFn = std::mem::transmute(read_ptr);
        let close: InternetCloseHandleFn = std::mem::transmute(close_ptr);
        let set_option: Option<InternetSetOptionWFn> = if set_option_ptr.is_null() {
            None
        } else {
            Some(std::mem::transmute(set_option_ptr))
        };

        let agent = wide("DeskUtils/0.1");
        let session = open(agent.as_ptr(), 1, std::ptr::null(), std::ptr::null(), 0);
        if session.is_null() {
            return Err(format!("InternetOpen failed: {}", GetLastError()));
        }
        if let Some(set_option) = set_option {
            let timeout = 10_000u32;
            for option in [3u32, 5, 6] { // connect, send, receive timeout
                set_option(session, option, &timeout, std::mem::size_of::<u32>() as u32);
            }
        }
        let auth = base64_encode(format!("{token}:ignored").as_bytes());
        let headers_text = format!("Authorization: Basic {auth}\r\nAccept: application/xml\r\n");
        let headers = wide(&headers_text);
        let url_w = wide(url);
        let handle = open_url(
            session,
            url_w.as_ptr(),
            headers.as_ptr(),
            (headers.len() - 1) as u32,
            0x8000_0000 | 0x0400_0000, // RELOAD | NO_CACHE_WRITE
            0,
        );
        if handle.is_null() {
            let err = GetLastError();
            close(session);
            return Err(format!("worksnaps http open failed: {err}"));
        }
        let mut bytes = Vec::new();
        let mut failed = None;
        loop {
            let mut buf = [0u8; 16_384];
            let mut read_bytes = 0u32;
            if read(handle, buf.as_mut_ptr(), buf.len() as u32, &mut read_bytes) == 0 {
                failed = Some(format!("worksnaps http read failed: {}", GetLastError()));
                break;
            }
            if read_bytes == 0 {
                break;
            }
            bytes.extend_from_slice(&buf[..read_bytes as usize]);
            if bytes.len() > 4 * 1024 * 1024 {
                failed = Some("worksnaps response too large".into());
                break;
            }
        }
        close(handle);
        close(session);
        if let Some(err) = failed {
            return Err(err);
        }
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }
}

fn xml_tag<'a>(txt: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = txt.find(&open)? + open.len();
    let end = txt[start..].find(&close)? + start;
    Some(&txt[start..end])
}

fn curl_get(url: &str, token: &str) -> Result<String, String> {
    // WinINet keeps the API token out of child-process command lines.
    let txt = wininet_get(url, token)?;
    if let Some(err) = xml_tag(&txt, "error_string") {
        return Err(err.to_string());
    }
    Ok(txt)
}

fn civil_days(year: i32, month: u16, day: u16) -> i64 {
    let y = if month <= 2 { year - 1 } else { year } as i64;
    let m = month as i64;
    let d = day as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn local_day_parts(epoch: i64) -> Option<(i64, i64)> {
    let st = local_st(epoch)?;
    let days = civil_days(st.year as i32, st.month, st.day);
    Some((days, st.dow as i64))
}

fn parse_worksnaps_minutes(xml: &str, now: i64) -> (i64, i64, i64) {
    let Some((today_days, today_dow)) = local_day_parts(now) else { return (0, 0, 0) };
    let Some(today_parts) = local_st(now) else { return (0, 0, 0) };
    let week_start = today_days - ((today_dow + 6) % 7); // Monday = first day
    let mut today_minutes = 0i64;
    let mut week_minutes = 0i64;
    let mut month_minutes = 0i64;
    let mut rest = xml;
    while let Some(start) = rest.find("<time_entry>") {
        let after = &rest[start + 12..];
        let Some(end) = after.find("</time_entry>") else { break };
        let item = &after[..end];
        rest = &after[end + 13..];
        let ts = xml_tag(item, "from_timestamp").and_then(|x| x.trim().parse::<i64>().ok()).unwrap_or(0);
        let minutes = xml_tag(item, "duration_in_minutes").and_then(|x| x.trim().parse::<i64>().ok()).unwrap_or(0);
        if minutes <= 0 || ts <= 0 { continue; }
        if let Some((days, _)) = local_day_parts(ts) {
            if days == today_days { today_minutes += minutes; }
            if days >= week_start && days <= today_days { week_minutes += minutes; }
        }
        if let Some(parts) = local_st(ts) {
            if parts.year == today_parts.year && parts.month == today_parts.month {
                month_minutes += minutes;
            }
        }
    }
    (today_minutes, week_minutes, month_minutes)
}

fn first_xml_id(xml: &str) -> Option<u32> {
    xml_tag(xml, "id")?.trim().parse::<u32>().ok()
}

fn fetch_worksnaps(cfg: &IntegrationConfig) -> Result<(i64, i64, i64), String> {
    let token = if !cfg.api_key.is_empty() {
        cfg.api_key.clone()
    } else {
        std::env::var("WORKSNAPS_API_KEY").map_err(|_| "missing WORKSNAPS_API_KEY".to_string())?
    };
    let base = "https://api.worksnaps.com/api";
    let project_id = if cfg.project_id != 0 {
        cfg.project_id
    } else {
        let xml = curl_get(&format!("{base}/projects.xml"), &token)?;
        first_xml_id(&xml).ok_or_else(|| "no Worksnaps project found".to_string())?
    };
    let user_id = if cfg.user_id != 0 {
        cfg.user_id
    } else {
        let xml = curl_get(&format!("{base}/users.xml"), &token)?;
        first_xml_id(&xml).ok_or_else(|| "no Worksnaps user found".to_string())?
    };
    let now = unix_now();
    let from = ((now - 45 * 86_400) / 600) * 600;
    let to = ((now / 600) + 1) * 600;
    let url = format!(
        "{base}/projects/{project_id}/time_entries.xml?user_ids={user_id}&from_timestamp={from}&to_timestamp={to}"
    );
    let xml = curl_get(&url, &token)?;
    Ok(parse_worksnaps_minutes(&xml, now))
}

fn decimal_hours_label(minutes: i64, decimal_places: u32) -> String {
    let hours = minutes as f64 / 60.0;
    let precision = decimal_places.min(2) as usize;
    if precision == 0 {
        return format!("{}h", hours.round() as i64);
    }
    let mut text = format!("{:.*}", precision, hours);
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    format!("{text}h")
}

fn hours_label(minutes: i64, decimal_places: u32) -> String {
    decimal_hours_label(minutes, decimal_places)
}

fn compact_hours(minutes: i64, decimal_places: u32) -> String {
    decimal_hours_label(minutes, decimal_places)
}

fn detail_hours(minutes: i64) -> String {
    if minutes % 60 == 0 {
        format!("{}h", minutes / 60)
    } else {
        format!("{:.1}h", minutes as f64 / 60.0)
    }
}

fn leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u16) -> u16 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap_year(year) => 29,
        2 => 28,
        _ => 30,
    }
}

fn weekday_for_date(year: i32, month: u16, day: u16) -> i64 {
    // Unix day zero was Thursday; SystemTime/dow uses Sunday = 0.
    (civil_days(year, month, day) + 4).rem_euclid(7)
}

fn working_days_in_month(year: i32, month: u16) -> i64 {
    (1..=days_in_month(year, month))
        .filter(|&day| {
            let dow = weekday_for_date(year, month, day);
            (1..=5).contains(&dow)
        })
        .count() as i64
}

fn working_day(dow: i64) -> bool {
    (1..=5).contains(&dow)
}

fn worksnaps_segment_colors(
    today_minutes: i64,
    week_minutes: i64,
    month_minutes: i64,
    weekly_target_minutes: i64,
    today_dow: i64,
) -> (u32, u32, u32) {
    let daily = if working_day(today_dow) && today_minutes < 4 * 60 {
        COLOR_WARN
    } else if today_minutes > 8 * 60 {
        COLOR_YELLOW
    } else {
        COLOR_WHITE
    };
    let weekly_remaining = weekly_target_minutes - week_minutes;
    let weekly = if today_dow == 4 && week_minutes < weekly_target_minutes && weekly_remaining > 18 * 60 {
        COLOR_WARN
    } else if week_minutes > weekly_target_minutes {
        COLOR_YELLOW
    } else {
        COLOR_WHITE
    };
    let monthly = if month_minutes > 160 * 60 { COLOR_YELLOW } else { COLOR_WHITE };
    (daily, weekly, monthly)
}

fn target_popup_line(label: &str, worked: i64, target: i64, suffix: &str) -> String {
    let left = (target - worked).max(0);
    let overtime = (worked - target).max(0);
    format!(
        "Worksnaps {label}: {} / {} target{}, {} left, {} overtime",
        detail_hours(worked),
        detail_hours(target),
        suffix,
        detail_hours(left),
        detail_hours(overtime)
    )
}

fn worksnaps_status(
    cfg: &IntegrationConfig,
    data: Option<(i64, i64, i64)>,
    error: Option<&str>,
) -> IntegrationStatus {
    if let Some((today, week, month)) = data {
        let weekly_target = (cfg.weekly_target_hours * 60.0).round() as i64;
        let today_text = compact_hours(today, cfg.decimal_places);
        let week_text = compact_hours(week, cfg.decimal_places);
        let month_text = compact_hours(month, cfg.decimal_places);
        let display = format!("{today_text}/{week_text}/{month_text}");
        let today_dow = local_st(unix_now()).map(|st| st.dow as i64).unwrap_or(0);
        let (daily_color, weekly_color, monthly_color) =
            worksnaps_segment_colors(today, week, month, weekly_target, today_dow);
        let now_parts = local_st(unix_now());
        let (workdays, month_target) = now_parts
            .map(|st| {
                let days = working_days_in_month(st.year as i32, st.month);
                (days, days * 8 * 60)
            })
            .unwrap_or((20, 160 * 60));
        let daily_target = if working_day(today_dow) { 8 * 60 } else { 0 };
        let popup = [
            target_popup_line("today", today, daily_target, ""),
            target_popup_line("week", week, weekly_target, ""),
            target_popup_line("month", month, month_target, &format!(" ({workdays} workdays)")),
        ]
        .join("\n");
        IntegrationStatus {
            id: cfg.id.clone(),
            label: cfg.label.clone(),
            display,
            popup,
            color: COLOR_WHITE,
            segments: vec![
                (today_text, daily_color),
                ("/".into(), COLOR_DIM),
                (week_text, weekly_color),
                ("/".into(), COLOR_DIM),
                (month_text, monthly_color),
            ],
        }
    } else {
        IntegrationStatus {
            id: cfg.id.clone(),
            label: cfg.label.clone(),
            display: "—".into(),
            popup: format!("Worksnaps: {}", error.unwrap_or("no data yet")),
            color: COLOR_DIM,
            segments: Vec::new(),
        }
    }
}

fn integration_worker() {
    use std::sync::{Arc, Mutex};
    let mut tick = 0u32;
    let mut refresh_seen = 0u64;
    let devin_live = Arc::new(Mutex::new(std::collections::HashMap::<String, DvnData>::new()));
    let worksnaps_live = Arc::new(Mutex::new(std::collections::HashMap::<String, (i64, i64, i64)>::new()));
    let worksnaps_errors = Arc::new(Mutex::new(std::collections::HashMap::<String, String>::new()));
    loop {
        let cfg = config_snapshot();
        let refresh_generation = INTEGRATION_REFRESH.load(std::sync::atomic::Ordering::Relaxed);
        let force_refresh = refresh_generation != refresh_seen;
        if force_refresh {
            refresh_seen = refresh_generation;
        }
        for integration in cfg.integrations.iter().filter(|i| i.enabled) {
            match integration.kind.as_str() {
                "devin" if force_refresh || tick == 0 || tick % 90 == 0 => {
                    let integration = integration.clone();
                    let devin_live = Arc::clone(&devin_live);
                    std::thread::spawn(move || {
                        if let Some(data) = fetch_dvn(&integration) {
                            if let Ok(mut map) = devin_live.lock() {
                                map.insert(integration.id.clone(), data);
                            }
                        }
                    });
                }
                "worksnaps" if force_refresh || tick == 0 || tick % 30 == 0 => {
                    let integration = integration.clone();
                    let worksnaps_live = Arc::clone(&worksnaps_live);
                    let worksnaps_errors = Arc::clone(&worksnaps_errors);
                    std::thread::spawn(move || {
                        match fetch_worksnaps(&integration) {
                            Ok(data) => {
                                if let Ok(mut map) = worksnaps_live.lock() {
                                    map.insert(integration.id.clone(), data);
                                }
                                if let Ok(mut map) = worksnaps_errors.lock() {
                                    map.remove(&integration.id);
                                }
                            }
                            Err(err) => {
                                if let Ok(mut map) = worksnaps_errors.lock() {
                                    map.insert(integration.id.clone(), err);
                                }
                            }
                        }
                    });
                }
                _ => {}
            }
        }
        let mut statuses = Vec::new();
        for integration in cfg.integrations.iter().filter(|i| i.enabled) {
            let status = match integration.kind.as_str() {
                "codex" => codex_status(integration),
                "devin" => {
                    let data = devin_live.lock().ok()
                        .and_then(|map| map.get(&integration.id).copied());
                    devin_status(integration, data)
                }
                "worksnaps" => {
                    let data = worksnaps_live.lock().ok()
                        .and_then(|map| map.get(&integration.id).copied());
                    let error = worksnaps_errors.lock().ok()
                        .and_then(|map| map.get(&integration.id).cloned());
                    worksnaps_status(integration, data, error.as_deref())
                }
                _ => IntegrationStatus {
                    id: integration.id.clone(),
                    label: integration.label.clone(),
                    display: "—".into(),
                    popup: format!("{}: unknown integration type '{}'", integration.label, integration.kind),
                    color: COLOR_DIM,
                    segments: Vec::new(),
                },
            };
            statuses.push(status);
        }
        if let Ok(mut current) = INTEGRATION_STATUSES.lock() {
            *current = statuses;
        }
        tick = tick.wrapping_add(1);
        std::thread::sleep(std::time::Duration::from_secs(10));
    }
}

fn collect_metrics() {
    use std::sync::atomic::Ordering::Relaxed;
    unsafe {
        // RAM
        let mut m = MemoryStatus {
            len: std::mem::size_of::<MemoryStatus>() as u32,
            load: 0, total_phys: 0, avail_phys: 0,
            total_pf: 0, avail_pf: 0, total_v: 0, avail_v: 0, ext_v: 0,
        };
        if GlobalMemoryStatusEx(&mut m) != 0 {
            RAM_PCT.store(m.load, Relaxed);
            RAM_TOTAL_DG.store((m.total_phys / 100_000_000) as u32, Relaxed);
            RAM_USED_DG.store(((m.total_phys - m.avail_phys) / 100_000_000) as u32, Relaxed);
        }
        // CPU: delta of GetSystemTimes
        let (mut i, mut k, mut u) = (
            FileTime { lo: 0, hi: 0 },
            FileTime { lo: 0, hi: 0 },
            FileTime { lo: 0, hi: 0 },
        );
        if GetSystemTimes(&mut i, &mut k, &mut u) != 0 {
            let (ci, ck, cu) = (ft_u64(&i), ft_u64(&k), ft_u64(&u));
            let mut p = PREV_TIMES.lock().unwrap();
            if p.0 != 0 {
                let (di, dk, du) = (ci - p.0, ck - p.1, cu - p.2);
                let busy = dk + du - di;
                let total = dk + du;
                if total > 0 {
                    CPU_PCT.store(((busy * 100) / total) as u32, Relaxed);
                    CPU_USER.store(((du * 100) / total) as u32, Relaxed);
                    CPU_SYS.store((((dk - di) * 100) / total) as u32, Relaxed);
                }
            }
            *p = (ci, ck, cu);
        }
        // W: free %
        let (mut free, mut total, mut tf) = (0u64, 0u64, 0u64);
        if GetDiskFreeSpaceExW(wide("W:\\").as_ptr(), &mut free, &mut total, &mut tf) != 0 {
            W_PCT.store(
                (free as f64 / total.max(1) as f64 * 100.0).round() as i32,
                Relaxed,
            );
        } else {
            W_PCT.store(-1, Relaxed);
        }
        // Account/integration metrics are refreshed by integration_worker so
        // network latency never blocks the UI timer.
        // CPU temp via PawnIO
        if let Some(t) = cpu_temp() {
            pawnio_diag(&format!("cpu_temp_ready value={t}"));
            CPU_TEMP.store(t, Relaxed);
        }
        // GPU temp via NVML
        let (dev, tf) = (NVML_DEV.load(Relaxed), NVML_TEMP_FN.load(Relaxed));
        if dev != 0 && tf != 0 {
            let f: NvmlTemp = std::mem::transmute(tf);
            let mut t = 0u32;
            if f(dev as *mut c_void, 0, &mut t) == 0 {
                GPU_TEMP.store(t as i32, Relaxed);
            }
        }
        // GPU via PDH
        let (q, c) = (PDH_Q.load(Relaxed) as *mut c_void, PDH_C.load(Relaxed) as *mut c_void);
        let (collect_fn, array_fn) = (PDH_COLLECT_FN.load(Relaxed), PDH_ARRAY_FN.load(Relaxed));
        if !q.is_null() && !c.is_null() && collect_fn != 0 && array_fn != 0 {
            let collect: PdhCollectQueryDataFn = std::mem::transmute(collect_fn);
            let array: PdhGetFormattedCounterArrayWFn = std::mem::transmute(array_fn);
            if collect(q) == 0 {
                let (mut sz, mut cnt) = (0u32, 0u32);
                if array(c, 0x200, &mut sz, &mut cnt, null_mut()) == 0x8000_07D2 {
                    let mut buf = vec![0u8; sz as usize];
                    if array(c, 0x200, &mut sz, &mut cnt, buf.as_mut_ptr()) == 0 {
                        let items = std::slice::from_raw_parts(buf.as_ptr() as *const PdhItem, cnt as usize);
                        let mut mx = 0f64;
                        for it in items {
                            if it.fmt.status == 0 && it.fmt.val > mx {
                                mx = it.fmt.val;
                            }
                        }
                        GPU_PCT.store(mx.round().clamp(0.0, 100.0) as i32, Relaxed);
                    }
                }
            }
        }
    }
}

fn pct_color(pct: u32) -> u32 {
    // BGR
    if pct < 10 { 0x0030_30D8 }        // red
    else if pct < 20 { 0x003A_A6CA }   // muted yellow
    else if pct < 30 { 0x0030_B830 }   // green
    else { 0x00D8_7800 }               // blue
}

unsafe extern "system" fn widget_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_PAINT => {
            let mut ps = PaintStruct {
                hdc: null_mut(), erase: 0,
                rc: Rect { left: 0, top: 0, right: 0, bottom: 0 },
                restore: 0, inc_update: 0, reserved: [0; 32],
            };
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rc = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(hwnd, &mut rc);
            let (w, h) = (rc.right - rc.left, rc.bottom - rc.top);
            // bg ~ taskbar dark
            let bg = CreateSolidBrush(0x0023_2323);
            let all = Rect { left: 0, top: 0, right: w, bottom: h };
            FillRect(dc, &all, bg);
            DeleteObject(bg);
            use std::sync::atomic::Ordering::Relaxed;
            let pct = LAST_PCT.load(Relaxed);
            // grid: CPU/RAM/GPU labels on top row, values bottom row;
            // last column = C: (top) and W: (bottom)
            let (cpu, ram) = (CPU_PCT.load(Relaxed), RAM_PCT.load(Relaxed));
            let gpu = GPU_PCT.load(Relaxed);
            let wp = W_PCT.load(Relaxed);
            let gt = GPU_TEMP.load(Relaxed);
            let gtxt = if gpu >= 0 { format!("{}%", gpu) } else { "—".into() };
            let ttxt = if gt >= 0 { format!("{}°", gt) } else { "—".into() };
            SetBkMode(dc, 1); // TRANSPARENT
            let fh = -(((h - 4) / 2 * W_FONTPC.load(Relaxed) / 100).max(8));
            let font = CreateFontW(
                fh, 0, 0, 0, 600, 0, 0, 0, 0, 0, 0, 0, 0,
                wide("Consolas").as_ptr(),
            );
            let old = SelectObject(dc, font);
            let rows_h = h;
            let dim = 0x00C0_C0C0u32;
            let warn = 0x0000_8CFFu32; // orange (BGR)
            let white = 0x00FF_FFFFu32;
            // usage first, separator, then temps, then configured integrations
            let sep = 8i32;
            let mut cells: Vec<(String, String, u32, Vec<(String, u32)>)> = vec![
                ("CPU".into(), format!("{}%", cpu), if cpu >= 80 { warn } else { white }, Vec::new()),
                ("RAM".into(), format!("{}%", ram), if ram >= 80 { warn } else { white }, Vec::new()),
                ("GPU".into(), gtxt, if gpu >= 80 { warn } else { white }, Vec::new()),
                ("C:/".into(), format!("{}%", pct), if pct < 20 { warn } else { white }, Vec::new()),
                ("W:/".into(), if wp >= 0 { format!("{}%", wp) } else { "—".into() },
                 if wp < 0 { dim } else if wp < 20 { warn } else { white }, Vec::new()),
                ("CPU".into(), { let ct = CPU_TEMP.load(Relaxed); if ct >= 0 { format!("{}°", ct) } else { "—".into() } }, white, Vec::new()),
                ("GPU".into(), ttxt, white, Vec::new()),
            ];
            if let Ok(statuses) = INTEGRATION_STATUSES.lock() {
                for st in statuses.iter() {
                    cells.push((st.label.clone(), st.display.clone(), st.color, st.segments.clone()));
                }
            }
            let weights: Vec<i32> = cells.iter()
                .map(|(lbl, val, _, _)| {
                    let label_width = {
                        let mut measure = Rect { left: 0, top: 0, right: 0, bottom: 0 };
                        DrawTextW(dc, wide(lbl).as_ptr(), -1, &mut measure, 0x400 | 0x20);
                        measure.right
                    };
                    let value_width = {
                        let mut measure = Rect { left: 0, top: 0, right: 0, bottom: 0 };
                        DrawTextW(dc, wide(val).as_ptr(), -1, &mut measure, 0x400 | 0x20);
                        measure.right
                    };
                    (label_width.max(value_width) + 8).max(24)
                })
                .collect();
            let total_weight: i32 = weights.iter().sum::<i32>().max(1);
            let cell_space = (w - 2 * sep - 4).max(cells.len() as i32 * 12);
            let mut edges = Vec::with_capacity(cells.len() + 1);
            edges.push(0i32);
            let mut weight_acc = 0i32;
            for (i, weight) in weights.iter().enumerate() {
                weight_acc += weight;
                edges.push(if i + 1 == cells.len() {
                    cell_space
                } else {
                    cell_space * weight_acc / total_weight
                });
            }
            let cell_widths: Vec<i32> = edges
                .windows(2)
                .map(|edge| (edge[1] - edge[0]).max(12))
                .collect();
            let mut x = 2;
            let mut separators = Vec::new();
            let sb = CreateSolidBrush(0x0060_6060);
            for (i, (lbl, val, col, segments)) in cells.iter().enumerate() {
                let cw = cell_widths[i];
                let x0 = x;
                let x1 = (x0 + cw - 3).min(w);
                let mut rt = Rect { left: x0, top: 0, right: x1, bottom: rows_h / 2 };
                let mut rb = Rect { left: x0, top: rows_h / 2, right: x1, bottom: rows_h };
                SetTextColor(dc, dim);
                DrawTextW(dc, wide(lbl).as_ptr(), -1, &mut rt, 0x25);
                if segments.is_empty() {
                    SetTextColor(dc, *col);
                    DrawTextW(dc, wide(val).as_ptr(), -1, &mut rb, 0x25);
                } else {
                    let widths: Vec<i32> = segments.iter().map(|(text, _)| {
                        let mut measure = Rect { left: 0, top: 0, right: 0, bottom: 0 };
                        DrawTextW(dc, wide(text).as_ptr(), -1, &mut measure, 0x400 | 0x20);
                        measure.right.max(1)
                    }).collect();
                    let total_width: i32 = widths.iter().sum();
                    let mut tx = x0 + ((x1 - x0 - total_width) / 2).max(0);
                    for ((text, segment_color), width) in segments.iter().zip(widths.iter()) {
                        let mut part = Rect { left: tx, top: rb.top, right: (tx + width + 2).min(x1), bottom: rb.bottom };
                        SetTextColor(dc, *segment_color);
                        DrawTextW(dc, wide(text).as_ptr(), -1, &mut part, 0x24);
                        tx += width;
                    }
                }
                let meter = match i {
                    0 => cpu as i32,
                    1 => ram as i32,
                    2 => gpu,
                    3 => pct as i32,
                    4 => wp,
                    _ => -1,
                };
                if meter >= 0 {
                    let bh = clamp_widget_bar_height(W_BARH.load(Relaxed)).min((h / 3).max(1));
                    let track = Rect { left: x0, top: h - bh, right: x1, bottom: h };
                    let tb = CreateSolidBrush(0x0040_4040);
                    FillRect(dc, &track, tb);
                    DeleteObject(tb);
                    let fill_w = ((x1 - x0).max(0) * meter.clamp(0, 100) / 100).max(1);
                    let danger = if i <= 2 { meter >= 80 } else { meter < 20 };
                    let fill_col = if danger { warn } else { white };
                    let fill = Rect { left: x0, top: h - bh, right: x0 + fill_w, bottom: h };
                    let fb = CreateSolidBrush(fill_col);
                    FillRect(dc, &fill, fb);
                    DeleteObject(fb);
                }
                x += cw;
                if i == 4 || i == 6 {
                    separators.push(x + sep / 2);
                    x += sep;
                }
            }
            for sx in separators {
                let sr = Rect { left: sx, top: 3, right: sx + 1, bottom: h - 3 };
                FillRect(dc, &sr, sb);
            }
            DeleteObject(sb);
            SelectObject(dc, old);
            DeleteObject(font);
            EndPaint(hwnd, &ps);
            0
        }
        WM_LBUTTONUP => { toggle_popup(); 0 }
        WM_RBUTTONUP => {
            let owner = MAIN_HWND.load(std::sync::atomic::Ordering::Relaxed) as HWND;
            if !owner.is_null() {
                unsafe { show_tray_menu(owner) };
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

// ---- settings window ----

fn ini_path() -> String {
    format!("{}\\sysmon_tray.ini", app_data_dir())
}

fn load_settings() {
    use std::sync::atomic::Ordering::Relaxed;
    migrate_legacy_config();
    if let Ok(s) = std::fs::read_to_string(ini_path()) {
        for line in s.lines() {
            let mut kv = line.splitn(2, '=');
            let (k, v) = (kv.next().unwrap_or(""), kv.next().unwrap_or(""));
            let Ok(n) = v.trim().parse::<i32>() else { continue };
            match k.trim() {
                "w" => W_WIDTH.store(clamp_widget_width(n), Relaxed),
                "x" => W_XOFF.store(n, Relaxed),
                "f" => W_FONTPC.store(n, Relaxed),
                "b" => W_BARH.store(clamp_widget_bar_height(n), Relaxed),
                _ => {}
            }
        }
    }
    // JSON is the extensible source of truth. On first migration, preserve
    // legacy INI layout values; fresh installs use the wider JSON defaults.
    let json_existed = std::path::Path::new(&config_path()).exists();
    let ini_existed = std::path::Path::new(&ini_path()).exists();
    let mut cfg = reload_config();
    if json_existed || !ini_existed {
        apply_widget_config(&cfg);
    } else {
        cfg.widget.width = W_WIDTH.load(Relaxed);
        cfg.widget.x_offset = W_XOFF.load(Relaxed);
        cfg.widget.font_percent = W_FONTPC.load(Relaxed);
        cfg.widget.bar_height = W_BARH.load(Relaxed);
        let _ = sysmon_config::save(&config_path(), &cfg);
        if let Ok(mut cache) = CONFIG_CACHE.lock() {
            *cache = Some(cfg);
        }
    }
}

fn save_settings() {
    use std::sync::atomic::Ordering::Relaxed;
    let (width, xoff, fontpc, barh) = (
        W_WIDTH.load(Relaxed),
        W_XOFF.load(Relaxed),
        W_FONTPC.load(Relaxed),
        W_BARH.load(Relaxed),
    );
    let s = format!("w={width}\nx={xoff}\nf={fontpc}\nb={barh}\n");
    if let Some(parent) = std::path::Path::new(&ini_path()).parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(ini_path(), s);
    let mut cfg = config_snapshot();
    cfg.widget.width = width;
    cfg.widget.x_offset = xoff;
    cfg.widget.font_percent = fontpc;
    cfg.widget.bar_height = barh;
    let _ = sysmon_config::save(&config_path(), &cfg);
    if let Ok(mut cache) = CONFIG_CACHE.lock() {
        *cache = Some(cfg);
    }
}

fn save_worksnaps_token(token: &str) {
    let mut cfg = config_snapshot();
    let Some(integration) = cfg
        .integrations
        .iter_mut()
        .find(|integration| integration.kind == "worksnaps" || integration.id == "worksnaps")
    else {
        return;
    };
    integration.api_key = token.trim().to_string();
    let _ = sysmon_config::save(&config_path(), &cfg);
    if let Ok(mut cache) = CONFIG_CACHE.lock() {
        *cache = Some(cfg);
    }
    INTEGRATION_REFRESH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

fn save_worksnaps_decimal_places(decimal_places: u32) {
    let mut cfg = config_snapshot();
    let Some(integration) = cfg
        .integrations
        .iter_mut()
        .find(|integration| integration.kind == "worksnaps" || integration.id == "worksnaps")
    else {
        return;
    };
    integration.decimal_places = decimal_places.min(2);
    let _ = sysmon_config::save(&config_path(), &cfg);
    if let Ok(mut cache) = CONFIG_CACHE.lock() {
        *cache = Some(cfg);
    }
    INTEGRATION_REFRESH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

unsafe extern "system" fn cfg_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    use std::sync::atomic::Ordering::Relaxed;
    match msg {
        WM_COMMAND => match w & 0xFFFF {
            210 => {
                // Apply
                for (id, cell) in [
                    (200i32, &W_WIDTH),
                    (201, &W_XOFF),
                    (202, &W_FONTPC),
                    (203, &W_BARH),
                ] {
                    let e = GetDlgItem(hwnd, id);
                    let mut buf = [0u16; 32];
                    GetWindowTextW(e, buf.as_mut_ptr(), 32);
                    let end = buf.iter().position(|&c| c == 0).unwrap_or(32);
                    let s = String::from_utf16_lossy(&buf[..end]);
                    if let Ok(n) = s.trim().parse::<i32>() {
                        let n = match id {
                            200 => clamp_widget_width(n),
                            203 => clamp_widget_bar_height(n),
                            _ => n,
                        };
                        cell.store(n, Relaxed);
                    }
                }
                save_settings();
                let decimals_edit = GetDlgItem(hwnd, 205);
                let mut decimals_buf = [0u16; 16];
                GetWindowTextW(decimals_edit, decimals_buf.as_mut_ptr(), 16);
                let decimals_end = decimals_buf.iter().position(|&c| c == 0).unwrap_or(16);
                let decimals_text = String::from_utf16_lossy(&decimals_buf[..decimals_end]);
                let decimal_places = decimals_text.trim().parse::<u32>().unwrap_or(2).min(2);
                save_worksnaps_decimal_places(decimal_places);
                let token_edit = GetDlgItem(hwnd, 204);
                let mut token_buf = [0u16; 2048];
                GetWindowTextW(token_edit, token_buf.as_mut_ptr(), 2048);
                let token_end = token_buf.iter().position(|&c| c == 0).unwrap_or(2048);
                let token = String::from_utf16_lossy(&token_buf[..token_end]);
                save_worksnaps_token(&token);
                for (id, cell) in [
                    (200i32, &W_WIDTH),
                    (201, &W_XOFF),
                    (202, &W_FONTPC),
                    (203, &W_BARH),
                ] {
                    let value = cell.load(Relaxed).to_string();
                    SetWindowTextW(GetDlgItem(hwnd, id), wide(&value).as_ptr());
                }
                park_widget();
                0
            }
            211 => {
                DestroyWindow(hwnd);
                CFG_HWND.store(0, Relaxed);
                0
            }
            _ => 0,
        },
        WM_DESTROY => {
            CFG_HWND.store(0, Relaxed);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

fn open_settings(owner: HWND) {
    use std::sync::atomic::Ordering::Relaxed;
    unsafe {
        let cur = CFG_HWND.load(Relaxed) as HWND;
        if !cur.is_null() {
            SetForegroundWindow(cur);
            return;
        }
        let inst = GetModuleHandleW(std::ptr::null_mut());
        let c = wide("disktray_cfg");
        let wc = WndClassEx {
            cb_size: std::mem::size_of::<WndClassEx>() as u32,
            style: 0,
            wnd_proc: cfg_proc as usize,
            cls_extra: 0,
            wnd_extra: 0,
            inst,
            icon: null_mut(),
            cursor: LoadCursorW(null_mut(), 32512),
            hbr_background: 16 as HBRUSH,
            menu_name: std::ptr::null(),
            class_name: c.as_ptr(),
            icon_sm: null_mut(),
        };
        RegisterClassExW(&wc);
        let h = CreateWindowExW(
            0,
            c.as_ptr(),
            wide("sysmon widget").as_ptr(),
            0x00CF_0000, // WS_OVERLAPPEDWINDOW
            -2147483648, -2147483648, 340, 260,
            owner, null_mut(), inst, null_mut(),
        );
        let font = CreateFontW(-14, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, wide("Segoe UI").as_ptr());
        let mk = |x: i32, y: i32, w: i32, hh: i32, txt: &str, cls: &str, id: usize, st: u32| -> HWND {
            let e = CreateWindowExW(
                st, wide(cls).as_ptr(), wide(txt).as_ptr(),
                0x5000_0000, // WS_CHILD|WS_VISIBLE
                x, y, w, hh, h, id as HMENU, inst, null_mut(),
            );
            SendMessageW(e, 0x30, font as usize, 1);
            e
        };
        let cfg = config_snapshot();
        let worksnaps_cfg = cfg
            .integrations
            .iter()
            .find(|integration| integration.kind == "worksnaps" || integration.id == "worksnaps");
        let vals = [
            W_WIDTH.load(Relaxed).to_string(),
            W_XOFF.load(Relaxed).to_string(),
            W_FONTPC.load(Relaxed).to_string(),
            W_BARH.load(Relaxed).to_string(),
            worksnaps_cfg.map(|integration| integration.decimal_places).unwrap_or(2).to_string(),
        ];
        let rows = [
            ("Width", &vals[0], 200),
            ("X offset", &vals[1], 201),
            ("Font %", &vals[2], 202),
            ("Bar h", &vals[3], 203),
            ("WRK dec", &vals[4], 205),
        ];
        for (i, (lbl, val, id)) in rows.iter().enumerate() {
            let y = 12 + i as i32 * 28;
            mk(12, y, 90, 20, lbl, "STATIC", 0, 0);
            mk(110, y - 2, 60, 22, val, "EDIT", *id, 0x800);
        }
        let token = worksnaps_cfg
            .map(|integration| integration.api_key.clone())
            .unwrap_or_default();
        mk(12, 154, 90, 20, "WRK token", "STATIC", 0, 0);
        let token_edit = mk(110, 152, 205, 22, &token, "EDIT", 204, 0x800);
        SendMessageW(token_edit, 0xC5, 1024, 0); // EM_LIMITTEXT
        SendMessageW(token_edit, 0xCC, '*' as usize, 0); // EM_SETPASSWORDCHAR
        mk(35, 194, 90, 26, "Apply", "BUTTON", 210, 0);
        mk(140, 194, 90, 26, "Close", "BUTTON", 211, 0);
        ShowWindow(h, 5);
        CFG_HWND.store(h as usize, Relaxed);
    }
}

fn local_st(epoch: i64) -> Option<SystemTime> {
    unsafe {
        let ft = FileTime {
            lo: (((epoch + 11644473600) * 10_000_000) & 0xFFFF_FFFF) as u32,
            hi: ((((epoch + 11644473600) as u128 * 10_000_000) >> 32) & 0xFFFF_FFFF) as u32,
        };
        let mut lft = FileTime { lo: 0, hi: 0 };
        if FileTimeToLocalFileTime(&ft, &mut lft) == 0 {
            return None;
        }
        let mut st = SystemTime { year: 0, month: 0, dow: 0, day: 0, hour: 0, minute: 0, second: 0, ms: 0 };
        if FileTimeToSystemTime(&lft, &mut st) != 0 {
            Some(st)
        } else {
            None
        }
    }
}

fn local_hhmm(epoch: i64) -> String {
    if let Some(st) = local_st(epoch) {
        return format!("{:02}:{:02}", st.hour, st.minute);
    }
    "--:--".into()
}

fn local_dmhm(epoch: i64) -> String {
    if let Some(st) = local_st(epoch) {
        return format!("{:02}.{:02} {:02}:{:02}", st.day, st.month, st.hour, st.minute);
    }
    "--".into()
}

fn popup_lines() -> Vec<String> {
    use std::sync::atomic::Ordering::Relaxed;
    let (cu, cs) = (CPU_USER.load(Relaxed), CPU_SYS.load(Relaxed));
    let (ru, rt) = (RAM_USED_DG.load(Relaxed), RAM_TOTAL_DG.load(Relaxed));
    let gb = |dg: u32| dg as f64 / 10.0;
    let mut v = vec![
        format!("CPU: {}% (user {}%, sys {}%)", CPU_PCT.load(Relaxed), cu, cs),
        format!("RAM: {:.1} / {:.1} GB used, {:.1} GB free", gb(ru), gb(rt), gb(rt.saturating_sub(ru))),
    ];
    for (lbl, path) in [("C:/", "C:\\"), ("W:/", "W:\\")] {
        let (mut free, mut total, mut tf) = (0u64, 0u64, 0u64);
        unsafe {
            if GetDiskFreeSpaceExW(wide(path).as_ptr(), &mut free, &mut total, &mut tf) != 0 {
                let g = |b: u64| b as f64 / 1e9;
                v.push(format!("{}: {:.1} GB used, {:.1} GB free ({:.0}%)", lbl,
                    g(total - free), g(free), free as f64 / total.max(1) as f64 * 100.0));
            }
        }
    }
    let (ct, gt, gp) = (CPU_TEMP.load(Relaxed), GPU_TEMP.load(Relaxed), GPU_PCT.load(Relaxed));
    v.push(format!("CPU Temp: {}{}", if ct >= 0 { format!("{} °C", ct) } else { "—".into() },
        if gp >= 0 { format!(" GPU: {}% {}", gp, if gt >= 0 { format!("{} °C", gt) } else { String::new() }) } else { String::new() }));
    if let Ok(statuses) = INTEGRATION_STATUSES.lock() {
        for st in statuses.iter() {
            for line in st.popup.lines() {
                v.push(line.to_string());
            }
        }
    }
    v
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_PAINT => {
            let mut ps = PaintStruct { hdc: null_mut(), erase: 0, rc: Rect { left: 0, top: 0, right: 0, bottom: 0 }, restore: 0, inc_update: 0, reserved: [0; 32] };
            let dc = BeginPaint(hwnd, &mut ps);
            let mut wr = Rect { left: 0, top: 0, right: 0, bottom: 0 };
            GetWindowRect(hwnd, &mut wr);
            let (ww, wh) = (wr.right - wr.left, wr.bottom - wr.top);
            let bg = CreateSolidBrush(0x0026_2626);
            FillRect(dc, &Rect { left: 0, top: 0, right: ww, bottom: wh }, bg);
            DeleteObject(bg);
            let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, wide("Consolas").as_ptr());
            let old = SelectObject(dc, font);
            SetBkMode(dc, 1);
            SetTextColor(dc, 0x00E0_E0E0);
            let lines = POPUP_LINES.lock().map(|v| v.clone()).unwrap_or_default();
            for (i, ln) in lines.iter().enumerate() {
                let mut r = Rect { left: 10, top: 8 + i as i32 * 22, right: ww - 8, bottom: 8 + (i as i32 + 1) * 22 };
                DrawTextW(dc, wide(ln).as_ptr(), -1, &mut r, 0x20);
            }
            SelectObject(dc, old);
            DeleteObject(font);
            EndPaint(hwnd, &ps);
            0
        }
        WM_LBUTTONUP => {
            ShowWindow(hwnd, 0);
            POPUP_ON.store(false, std::sync::atomic::Ordering::Relaxed);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

fn toggle_popup() {
    use std::sync::atomic::Ordering::Relaxed;
    unsafe {
        let mut ph = POPUP_HWND.load(Relaxed) as HWND;
        if POPUP_ON.swap(false, Relaxed) {
            // second click -> hide
            if !ph.is_null() {
                ShowWindow(ph, 0);
            }
            return;
        }
        POPUP_ON.store(true, Relaxed);
        if ph.is_null() {
            let inst = GetModuleHandleW(std::ptr::null_mut());
            let c = wide("sysmon_popup");
            let wc = WndClassEx {
                cb_size: std::mem::size_of::<WndClassEx>() as u32,
                style: 0, wnd_proc: popup_proc as usize,
                cls_extra: 0, wnd_extra: 0, inst,
                icon: null_mut(), cursor: LoadCursorW(null_mut(), 32512),
                hbr_background: 6 as HBRUSH, menu_name: std::ptr::null(),
                class_name: c.as_ptr(), icon_sm: null_mut(),
            };
            RegisterClassExW(&wc);
            ph = CreateWindowExW(0x8 /*TOPMOST*/, c.as_ptr(), wide("sysmon info").as_ptr(), 0x8000_0000 /*POPUP*/,
                0, 0, 10, 10, null_mut(), null_mut(), inst, null_mut());
            POPUP_HWND.store(ph as usize, Relaxed);
        }
        let lines = popup_lines();
        if let Ok(mut g) = POPUP_LINES.lock() { *g = lines.clone(); }
        let hgt = 8 * 2 + lines.len() as i32 * 22 + 4;
        // width = longest line measured with the same font
        let wd = {
            let dc = GetDC(ph);
            let font = CreateFontW(-16, 0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 0, wide("Consolas").as_ptr());
            let old = SelectObject(dc, font);
            let mut mx = 380i32;
            for ln in &lines {
                let mut r = Rect { left: 0, top: 0, right: 0, bottom: 0 };
                DrawTextW(dc, wide(ln).as_ptr(), -1, &mut r, 0x400 /*DT_CALCRECT*/ | 0x20 /*DT_SINGLELINE*/);
                mx = mx.max(r.right + 48);
            }
            SelectObject(dc, old);
            DeleteObject(font);
            ReleaseDC(ph, dc);
            mx.min(900)
        };
        // position above the widget
        if let (Some((wx, wy, _, _)), wh) = (widget_rect(), WIDGET_HWND.load(Relaxed) as HWND) {
            let _ = wh;
            SetWindowPos(ph, -1, wx, wy - hgt - 6, wd, hgt, 0x10 | 0x40);
        } else {
            SetWindowPos(ph, -1, 100, 100, wd, hgt, 0x10 | 0x40);
        }
        InvalidateRect(ph, std::ptr::null(), 1);
    }
}

fn execute_custom_action(hwnd: HWND, index: usize) {
    let cfg = config_snapshot();
    let Some(action) = cfg.actions.iter().filter(|a| a.enabled).nth(index) else { return };
    let dir = exe_dir();
    let path = expand_path(&action.path, &dir);
    let args = expand_path(&action.args, &dir);
    let verb = action.verb.clone();
    let workdir = expand_path(&action.working_dir, &dir);
    let path_w = wide(&path);
    let args_w = wide(&args);
    let verb_w = wide(&verb);
    let workdir_w = wide(&workdir);
    unsafe {
        let result = ShellExecuteW(
            hwnd,
            if verb.is_empty() { std::ptr::null() } else { verb_w.as_ptr() },
            path_w.as_ptr(),
            if args.is_empty() { std::ptr::null() } else { args_w.as_ptr() },
            if workdir.is_empty() { std::ptr::null() } else { workdir_w.as_ptr() },
            5,
        );
        if result <= 32 {
            let text = format!("Could not start '{}':\n{path}", action.label);
            MessageBoxW(hwnd, wide(&text).as_ptr(), wide("DeskUtils action").as_ptr(), 0x10);
        }
    }
}

fn open_config_file(hwnd: HWND) {
    let path = config_path();
    let args = format!("\"{path}\"");
    let args_w = wide(&args);
    let notepad_w = wide("notepad.exe");
    unsafe {
        ShellExecuteW(hwnd, std::ptr::null(), notepad_w.as_ptr(), args_w.as_ptr(), std::ptr::null(), 5);
    }
}

fn update_tray(hwnd: HWND) {
    let cs = c_space();

    if let Some((free, total)) = cs {
        LAST_PCT.store(
            (free as f64 / total.max(1) as f64 * 100.0).round().clamp(0.0, 100.0) as u32,
            std::sync::atomic::Ordering::Relaxed,
        );
        park_widget();
        let used = 1.0 - free as f64 / total.max(1) as f64;
        let tip = format!("C: {} GB free of {} GB ({:.0}% used)", fmt_gb(free), fmt_gb(total), used * 100.0);
        let mut d = NotifyIconData {
            cb_size: std::mem::size_of::<NotifyIconData>() as u32,
            hwnd,
            uid: 1,
            flags: NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_GUID,
            msg: WM_TRAY,
            icon: make_icon(free, total),
            tip: [0u16; 128],
            state: 0,
            state_mask: 0,
            info: [0u16; 256],
            timeout_or_version: 0,
            info_title: [0u16; 64],
            info_flags: 0,
            guid_item: TRAY_GUID,
            balloon_icon: null_mut(),
        };
        for (i, c) in tip.encode_utf16().take(127).enumerate() {
            d.tip[i] = c;
        }
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &mut d);
            if d.icon as usize != 0 {
                DestroyIcon(d.icon);
            }
        }
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let mut p = Point { x: 0, y: 0 };
    GetCursorPos(&mut p);
    let m = CreatePopupMenu();
    let cfg = config_snapshot();
    for (i, action) in cfg.actions.iter().filter(|a| a.enabled).enumerate() {
        AppendMenuW(m, MF_STRING, ID_ACTION_BASE + i, wide(&action.label).as_ptr());
    }
    AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
    AppendMenuW(m, MF_STRING, ID_REFRESH, wide("Refresh").as_ptr());
    AppendMenuW(m, MF_STRING, ID_SETTINGS, wide("Widget settings").as_ptr());
    AppendMenuW(m, MF_STRING, ID_WORKSNAPS_TOKEN, wide("Worksnaps API token").as_ptr());
    AppendMenuW(m, MF_STRING, ID_OPEN_CONFIG, wide("Open config").as_ptr());
    AppendMenuW(m, MF_STRING, ID_RESTART_ADMIN, wide("Restart (admin)").as_ptr());
    let wf = if WIDGET_ON.load(std::sync::atomic::Ordering::Relaxed) { MF_CHECKED } else { 0 };
    AppendMenuW(m, wf, ID_WIDGET, wide("Taskbar widget").as_ptr());
    AppendMenuW(m, MF_STRING, ID_EXIT, wide("Exit").as_ptr());
    SetForegroundWindow(hwnd);
    let menu_y = widget_rect()
        .map(|(_, top, _, _)| p.y.min(top - 2))
        .unwrap_or(p.y);
    TrackPopupMenu(m, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, menu_y, 0, hwnd, std::ptr::null());
    DestroyMenu(m);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_TIMER => {
            if w == 3 {
                use std::sync::atomic::Ordering::Relaxed;
                let t = TICK.fetch_add(1, Relaxed);
                if GetTickCount64() < FAST_UNTIL.load(Relaxed) || t % 100 == 0 {
                    raise_widget();
                }
            } else if w == 2 {
                collect_metrics();
                update_tray(hwnd);
                park_widget();
                let wh = WIDGET_HWND.load(std::sync::atomic::Ordering::Relaxed) as HWND;
                if !wh.is_null() {
                    unsafe { InvalidateRect(wh, std::ptr::null(), 0) };
                }
            } else {
                update_tray(hwnd);
            }
            0
        }
        WM_TRAY => {
            // v4: lParam = (uID << 16) | mouse event
            let ev = (l & 0xFFFF) as u32;
            if ev == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_COMMAND => match w {
            ID_REFRESH => {
                INTEGRATION_REFRESH.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let cfg = reload_config();
                apply_widget_config(&cfg);
                update_tray(hwnd);
                park_widget();
                0
            }
            ID_OPEN_CONFIG => {
                open_config_file(hwnd);
                0
            }
            ID_SETTINGS | ID_WORKSNAPS_TOKEN => {
                open_settings(hwnd);
                0
            }
            ID_WIDGET => {
                let cur = WIDGET_ON.load(std::sync::atomic::Ordering::Relaxed);
                WIDGET_ON.store(!cur, std::sync::atomic::Ordering::Relaxed);
                park_widget();
                0
            }
            ID_RESTART_ADMIN => unsafe {
                let mut buf = [0u16; 600];
                GetModuleFileNameW(std::ptr::null_mut(), buf.as_mut_ptr(), 600);
                let r = ShellExecuteW(hwnd, wide("runas").as_ptr(), buf.as_ptr(),
                                    std::ptr::null(), std::ptr::null(), 5);
                if r > 32 {
                    let mut d = NotifyIconData {
                        cb_size: std::mem::size_of::<NotifyIconData>() as u32,
                        hwnd,
                        uid: 1,
                        flags: NIF_GUID,
                        msg: 0,
                        icon: null_mut(),
                        tip: [0u16; 128],
                        state: 0,
                        state_mask: 0,
                        info: [0u16; 256],
                        timeout_or_version: 0,
                        info_title: [0u16; 64],
                        info_flags: 0,
                        guid_item: TRAY_GUID,
                        balloon_icon: null_mut(),
                    };
                    Shell_NotifyIconW(NIM_DELETE, &mut d);
                    DestroyWindow(hwnd);
                }
                0
            },
            ID_EXIT => {
                let mut d = NotifyIconData {
                    cb_size: std::mem::size_of::<NotifyIconData>() as u32,
                    hwnd,
                    uid: 1,
                    flags: NIF_GUID,
                    msg: 0,
                    icon: null_mut(),
                    tip: [0u16; 128],
                    state: 0,
                    state_mask: 0,
                    info: [0u16; 256],
                    timeout_or_version: 0,
                    info_title: [0u16; 64],
                    info_flags: 0,
                    guid_item: TRAY_GUID,
                    balloon_icon: null_mut(),
                };
                Shell_NotifyIconW(NIM_DELETE, &mut d);
                DestroyWindow(hwnd);
                0
            }
            _ if w >= ID_ACTION_BASE && w < ID_ACTION_BASE + 500 => {
                execute_custom_action(hwnd, w - ID_ACTION_BASE);
                0
            }
            _ => 0,
        },
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CloseHandle(h: *mut c_void) -> i32;
}

struct InstanceGuard(*mut c_void);
impl Drop for InstanceGuard {
    fn drop(&mut self) {
        // SAFETY: this guard uniquely owns a valid CreateMutexW handle.
        unsafe { CloseHandle(self.0); }
    }
}

fn instance_guard() -> Option<InstanceGuard> {
    for _ in 0..20 {
        // SAFETY: null security attributes; name is NUL-terminated and alive
        // throughout the call. Existence is the guard, so ownership is FALSE.
        let (h, error) = unsafe {
            let h = CreateMutexW(null_mut(), 0, wide("sysmon-tray-mutex").as_ptr());
            (h, GetLastError())
        };
        if h.is_null() {
            pawnio_diag(&format!("CreateMutex failed: {error}"));
            return None;
        }
        if error != 183 {
            return Some(InstanceGuard(h));
        }
        // SAFETY: CreateMutexW opened an existing object. Do not retain its
        // handle while waiting for that object's last owner to exit.
        unsafe { CloseHandle(h); }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    pawnio_diag("another instance still holds the mutex after 10 seconds");
    None
}

pub fn main() {
    unsafe {
        // per-monitor v2: sharp rendering at any DPI (else the window is
        // bitmap-scaled by the system and text looks blurry)
        if SetProcessDpiAwarenessContext(-4) == 0 {
            SetProcessDPIAware();
        }
    }
    let Some(_instance) = instance_guard() else { return; };
    let inst = unsafe { GetModuleHandleW(std::ptr::null_mut()) };
    let class = wide("disktray");
    let wc = WndClassEx {
        cb_size: std::mem::size_of::<WndClassEx>() as u32,
        style: 0,
        wnd_proc: wnd_proc as usize,
        cls_extra: 0,
        wnd_extra: 0,
        inst,
        icon: null_mut(),
        cursor: unsafe { LoadCursorW(null_mut(), 32512) },
        hbr_background: null_mut(),
        menu_name: std::ptr::null(),
        class_name: class.as_ptr(),
        icon_sm: null_mut(),
    };
    unsafe {
        if RegisterClassExW(&wc) == 0 {
            MessageBoxW(null_mut(), wide("register failed").as_ptr(), wide("disktray").as_ptr(), 0);
            return;
        }
        // hidden message window
        let hwnd = CreateWindowExW(0, class.as_ptr(), wide("disktray").as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), inst, null_mut());
        MAIN_HWND.store(hwnd as usize, std::sync::atomic::Ordering::Relaxed);
        // taskbar widget window class + instance
        let wclass = wide("sysmon_widget");
        let wwc = WndClassEx {
            cb_size: std::mem::size_of::<WndClassEx>() as u32,
            style: 0,
            wnd_proc: widget_proc as usize,
            cls_extra: 0,
            wnd_extra: 0,
            inst,
            icon: null_mut(),
            cursor: LoadCursorW(null_mut(), 32512),
            hbr_background: null_mut(),
            menu_name: std::ptr::null(),
            class_name: wclass.as_ptr(),
            icon_sm: null_mut(),
        };
        RegisterClassExW(&wwc);
        let wh = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            wclass.as_ptr(),
            wide("").as_ptr(),
            WS_POPUP,
            0, 0, 0, 0,
            null_mut(), null_mut(), inst, null_mut(),
        );
        WIDGET_HWND.store(wh as usize, std::sync::atomic::Ordering::Relaxed);
        let mut d = NotifyIconData {
            cb_size: std::mem::size_of::<NotifyIconData>() as u32,
            hwnd,
            uid: 1,
            flags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_GUID,
            msg: WM_TRAY,
            icon: make_icon(1, 1),
            tip: {
                let mut t = [0u16; 128];
                for (i, c) in "diskhound C:\\".encode_utf16().enumerate() {
                    t[i] = c;
                }
                t
            },
            state: 0,
            state_mask: 0,
            info: [0u16; 256],
            timeout_or_version: 0,
            info_title: [0u16; 64],
            info_flags: 0,
            guid_item: TRAY_GUID,
            balloon_icon: null_mut(),
        };
        Shell_NotifyIconW(NIM_ADD, &mut d);
        // v4 -> WM_TRAY lParam carries the mouse message directly
        d.flags = 0;
        d.timeout_or_version = 4;
        Shell_NotifyIconW(4 /* NIM_SETVERSION */, &mut d);
        SetTimer(hwnd, 1, 60_000, 0);
        SetTimer(hwnd, 2, 500, 0);
        SetTimer(hwnd, 3, 10, 0);
        SetWindowsHookExW(14 /* WH_MOUSE_LL */, mouse_hook as usize, std::ptr::null_mut(), 0);
        load_settings();
        std::thread::spawn(integration_worker);
        init_pdh();
        init_nvml();
        init_pawnio();
        update_tray(hwnd);
        collect_metrics();

        let mut msg = Msg {
            hwnd: null_mut(),
            message: 0,
            w: 0,
            l: 0,
            time: 0,
            x: 0,
            y: 0,
            priv_: 0,
        };
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(ts: i64, minutes: i64) -> String {
        format!(
            "<time_entry><from_timestamp>{ts}</from_timestamp><duration_in_minutes>{minutes}</duration_in_minutes></time_entry>"
        )
    }

    #[test]
    fn parses_today_and_week_minutes() {
        // 2026-12-11 11:00 UTC; midday avoids date-boundary timezone flakiness.
        let now = 1_796_992_800;
        let xml = format!(
            "<time_entries>{}{}{}</time_entries>",
            entry(1_796_983_201, 10), // 2026-12-11 10:00 UTC
            entry(1_796_983_801, 10),
            entry(1_796_920_801, 10)  // earlier the same Monday-starting week
        );
        assert_eq!(parse_worksnaps_minutes(&xml, now), (20, 30, 30));
    }

    #[test]
    fn formats_compact_hour_labels() {
        assert_eq!(hours_label(300, 0), "5h");
        assert_eq!(hours_label(150, 0), "3h");
        assert_eq!(hours_label(150, 1), "2.5h");
        assert_eq!(hours_label(151, 2), "2.52h");
        assert_eq!(compact_hours(150, 0), "3h");
        assert_eq!(compact_hours(150, 1), "2.5h");
        assert_eq!(compact_hours(30, 2), "0.5h");
        assert_eq!(compact_hours(15, 2), "0.25h");
        assert_eq!(compact_hours(120, 2), "2h");
    }

    #[test]
    fn counts_month_workdays() {
        assert_eq!(working_days_in_month(2026, 12), 23);
        assert_eq!(working_days_in_month(2026, 2), 20);
        assert_eq!(working_days_in_month(2024, 2), 21);
        assert_eq!(weekday_for_date(2026, 12, 12), 6); // Saturday
    }

    #[test]
    fn applies_worksnaps_segment_color_rules() {
        let target = 40 * 60;
        assert_eq!(worksnaps_segment_colors(3 * 60 + 59, 30 * 60, 0, target, 1).0, COLOR_WARN);
        assert_eq!(worksnaps_segment_colors(3 * 60 + 59, 30 * 60, 0, target, 6).0, COLOR_WHITE);
        assert_eq!(worksnaps_segment_colors(4 * 60, 30 * 60, 0, target, 1).0, COLOR_WHITE);
        assert_eq!(worksnaps_segment_colors(8 * 60 + 1, 30 * 60, 0, target, 1).0, COLOR_YELLOW);
        assert_eq!(worksnaps_segment_colors(4 * 60, 40 * 60 + 1, 0, target, 1).1, COLOR_YELLOW);
        assert_eq!(worksnaps_segment_colors(4 * 60, 21 * 60, 0, target, 4).1, COLOR_WARN);
        assert_eq!(worksnaps_segment_colors(4 * 60, 30 * 60, 0, target, 4).1, COLOR_WHITE);
        assert_eq!(worksnaps_segment_colors(4 * 60, 30 * 60, 160 * 60 + 1, target, 1).2, COLOR_YELLOW);
        assert_eq!(worksnaps_segment_colors(4 * 60, 30 * 60, 160 * 60, target, 1).2, COLOR_WHITE);
    }

    #[test]
    fn encodes_basic_auth_base64() {
        assert_eq!(base64_encode(b"token:ignored"), "dG9rZW46aWdub3JlZA==");
        assert_eq!(base64_encode(b"a"), "YQ==");
    }

    #[test]
    #[ignore = "requires WORKSNAPS_API_KEY and network access"]
    fn wininet_live_worksnaps_projects() {
        let token = std::env::var("WORKSNAPS_API_KEY").expect("WORKSNAPS_API_KEY required");
        let xml = wininet_get("https://api.worksnaps.com/api/projects.xml", &token).unwrap();
        assert!(xml.contains("<projects>"), "unexpected response prefix");
    }
}
