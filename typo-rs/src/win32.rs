//! Zero-dependency Win32 FFI layer for TYPO.
//! Provides SendInput (Unicode + surrogate pairs + virtual keys + dwell),
//! RAII clipboard access, foreground window tracking, cursor drift,
//! high-res timer guard, and WH_KEYBOARD_LL hotkey manager (Alt + Z + T / Esc).

#![allow(non_snake_case, non_camel_case_types, dead_code)]

use std::ffi::c_void;
use std::mem;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::rng::Rng;

// =========================================================================
// Win32 Basic Types
// =========================================================================
pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HHOOK = *mut c_void;
pub type HANDLE = *mut c_void;
pub type HGLOBAL = *mut c_void;
pub type HDC = *mut c_void;
pub type HGDIOBJ = *mut c_void;
pub type HBITMAP = *mut c_void;
pub type HBRUSH = *mut c_void;
pub type HPEN = *mut c_void;
pub type HFONT = *mut c_void;
pub type HCURSOR = *mut c_void;
pub type HICON = *mut c_void;
pub type HMENU = *mut c_void;
pub type BOOL = i32;
pub type DWORD = u32;
pub type WORD = u16;
pub type UINT = u32;
pub type INT = i32;
pub type LONG = i32;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type ATOM = u16;
pub type COLORREF = u32;

pub type WNDPROC = Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>;
pub type HOOKPROC = Option<unsafe extern "system" fn(INT, WPARAM, LPARAM) -> LRESULT>;

// =========================================================================
// Constants
// =========================================================================
pub const PRIMARY_HOTKEY_LABEL: &str = "Alt + Z + T";

pub const INPUT_KEYBOARD: DWORD = 1;
pub const KEYEVENTF_EXTENDEDKEY: DWORD = 0x0001;
pub const KEYEVENTF_KEYUP: DWORD = 0x0002;
pub const KEYEVENTF_UNICODE: DWORD = 0x0004;

pub const CF_UNICODETEXT: UINT = 13;
pub const GMEM_MOVEABLE: UINT = 0x0002;

pub const VK_BACK: WORD = 0x08;
pub const VK_TAB: WORD = 0x09;
pub const VK_RETURN: WORD = 0x0D;
pub const VK_SHIFT: WORD = 0x10;
pub const VK_CONTROL: WORD = 0x11;
pub const VK_MENU: WORD = 0x12;
pub const VK_ESCAPE: WORD = 0x1B;
pub const VK_SPACE: WORD = 0x20;
pub const VK_END: WORD = 0x23;
pub const VK_HOME: WORD = 0x24;
pub const VK_LEFT: WORD = 0x25;
pub const VK_UP: WORD = 0x26;
pub const VK_RIGHT: WORD = 0x27;
pub const VK_DOWN: WORD = 0x28;
pub const VK_DELETE: WORD = 0x2E;
pub const VK_A: WORD = 0x41;
pub const VK_C: WORD = 0x43;
pub const VK_T: WORD = 0x54;
pub const VK_Z: WORD = 0x5A;
pub const VK_LMENU: WORD = 0xA4;
pub const VK_RMENU: WORD = 0xA5;

pub const PROCESS_QUERY_INFORMATION: DWORD = 0x0400;
pub const PROCESS_VM_READ: DWORD = 0x0010;
pub const PROCESS_QUERY_LIMITED_INFORMATION: DWORD = 0x1000;

pub const WH_KEYBOARD_LL: INT = 13;
pub const LLKHF_INJECTED: DWORD = 0x10;

pub const WM_DESTROY: UINT = 0x0002;
pub const WM_SIZE: UINT = 0x0005;
pub const WM_ACTIVATE: UINT = 0x0006;
pub const WM_SETFOCUS: UINT = 0x0007;
pub const WM_PAINT: UINT = 0x000F;
pub const WM_CLOSE: UINT = 0x0010;
pub const WM_QUIT: UINT = 0x0012;
pub const WM_ERASEBKGND: UINT = 0x0014;
pub const WM_SETCURSOR: UINT = 0x0020;
pub const WM_GETMINMAXINFO: UINT = 0x0024;
pub const WM_SETFONT: UINT = 0x0030;
pub const WM_KEYDOWN: UINT = 0x0100;
pub const WM_KEYUP: UINT = 0x0101;
pub const WM_SYSKEYDOWN: UINT = 0x0104;
pub const WM_SYSKEYUP: UINT = 0x0105;
pub const WM_COMMAND: UINT = 0x0111;
pub const WM_TIMER: UINT = 0x0113;
pub const WM_CTLCOLOREDIT: UINT = 0x0133;
pub const WM_MOUSEMOVE: UINT = 0x0200;
pub const WM_LBUTTONDOWN: UINT = 0x0201;
pub const WM_LBUTTONUP: UINT = 0x0202;
pub const WM_MOUSELEAVE: UINT = 0x02A3;
pub const WM_CLIPBOARDUPDATE: UINT = 0x031D;
pub const WM_USER: UINT = 0x0400;

pub const EM_SETSEL: UINT = 0x00B1;
pub const EM_SETMARGINS: UINT = 0x00D3;
pub const EC_LEFTMARGIN: WPARAM = 0x0001;
pub const EC_RIGHTMARGIN: WPARAM = 0x0002;
pub const EN_CHANGE: WORD = 0x0300;

pub const GA_ROOT: UINT = 2;
pub const DWMWA_USE_IMMERSIVE_DARK_MODE: DWORD = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: DWORD = 33;
pub const DWMWCP_ROUND: INT = 2;

pub const DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2: isize = -4;

// =========================================================================
// Structs
// =========================================================================
#[repr(C)]
#[derive(Clone, Copy)]
pub struct KEYBDINPUT {
    pub wVk: WORD,
    pub wScan: WORD,
    pub dwFlags: DWORD,
    pub time: DWORD,
    pub dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MOUSEINPUT {
    pub dx: LONG,
    pub dy: LONG,
    pub mouseData: DWORD,
    pub dwFlags: DWORD,
    pub time: DWORD,
    pub dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct HARDWAREINPUT {
    pub uMsg: DWORD,
    pub wParamL: WORD,
    pub wParamH: WORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union INPUT_UNION {
    pub mi: MOUSEINPUT,
    pub ki: KEYBDINPUT,
    pub hi: HARDWAREINPUT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct INPUT {
    pub type_: DWORD,
    pub u: INPUT_UNION,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct POINT {
    pub x: LONG,
    pub y: LONG,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct RECT {
    pub left: LONG,
    pub top: LONG,
    pub right: LONG,
    pub bottom: LONG,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MSG {
    pub hwnd: HWND,
    pub message: UINT,
    pub wParam: WPARAM,
    pub lParam: LPARAM,
    pub time: DWORD,
    pub pt: POINT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KBDLLHOOKSTRUCT {
    pub vkCode: DWORD,
    pub scanCode: DWORD,
    pub flags: DWORD,
    pub time: DWORD,
    pub dwExtraInfo: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MINMAXINFO {
    pub ptReserved: POINT,
    pub ptMaxSize: POINT,
    pub ptMaxPosition: POINT,
    pub ptMinTrackSize: POINT,
    pub ptMaxTrackSize: POINT,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WNDCLASSEXW {
    pub cbSize: UINT,
    pub style: UINT,
    pub lpfnWndProc: WNDPROC,
    pub cbClsExtra: INT,
    pub cbWndExtra: INT,
    pub hInstance: HINSTANCE,
    pub hIcon: HICON,
    pub hCursor: HCURSOR,
    pub hbrBackground: HBRUSH,
    pub lpszMenuName: *const u16,
    pub lpszClassName: *const u16,
    pub hIconSm: HICON,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PAINTSTRUCT {
    pub hdc: HDC,
    pub fErase: BOOL,
    pub rcPaint: RECT,
    pub fRestore: BOOL,
    pub fIncUpdate: BOOL,
    pub rgbReserved: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BITMAPINFOHEADER {
    pub biSize: DWORD,
    pub biWidth: LONG,
    pub biHeight: LONG,
    pub biPlanes: WORD,
    pub biBitCount: WORD,
    pub biCompression: DWORD,
    pub biSizeImage: DWORD,
    pub biXPelsPerMeter: LONG,
    pub biYPelsPerMeter: LONG,
    pub biClrUsed: DWORD,
    pub biClrImportant: DWORD,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RGBQUAD {
    pub rgbBlue: u8,
    pub rgbGreen: u8,
    pub rgbRed: u8,
    pub rgbReserved: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BITMAPINFO {
    pub bmiHeader: BITMAPINFOHEADER,
    pub bmiColors: [RGBQUAD; 1],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TRACKMOUSEEVENT {
    pub cbSize: DWORD,
    pub dwFlags: DWORD,
    pub hwndTrack: HWND,
    pub dwHoverTime: DWORD,
}

// =========================================================================
// External Win32 Libraries (Standard Windows import libs, built into MinGW)
// =========================================================================
#[link(name = "user32")]
extern "system" {
    pub fn SendInput(cInputs: UINT, pInputs: *const INPUT, cbSize: INT) -> UINT;
    pub fn GetForegroundWindow() -> HWND;
    pub fn GetWindowTextW(hWnd: HWND, lpString: *mut u16, nMaxCount: INT) -> INT;
    pub fn GetWindowThreadProcessId(hWnd: HWND, lpdwProcessId: *mut DWORD) -> DWORD;
    pub fn GetAsyncKeyState(vKey: INT) -> i16;
    pub fn GetAncestor(hwnd: HWND, gaFlags: UINT) -> HWND;

    pub fn OpenClipboard(hWndNewOwner: HWND) -> BOOL;
    pub fn CloseClipboard() -> BOOL;
    pub fn EmptyClipboard() -> BOOL;
    pub fn GetClipboardData(uFormat: UINT) -> HANDLE;
    pub fn SetClipboardData(uFormat: UINT, hMem: HANDLE) -> HANDLE;
    pub fn GetClipboardSequenceNumber() -> DWORD;
    pub fn AddClipboardFormatListener(hwnd: HWND) -> BOOL;
    pub fn RemoveClipboardFormatListener(hwnd: HWND) -> BOOL;

    pub fn GetCursorPos(lpPoint: *mut POINT) -> BOOL;
    pub fn SetCursorPos(X: INT, Y: INT) -> BOOL;

    pub fn SetWindowsHookExW(idHook: INT, lpfn: HOOKPROC, hmod: HINSTANCE, dwThreadId: DWORD) -> HHOOK;
    pub fn UnhookWindowsHookEx(hhk: HHOOK) -> BOOL;
    pub fn CallNextHookEx(hhk: HHOOK, nCode: INT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;

    pub fn RegisterClassExW(lpwcx: *const WNDCLASSEXW) -> ATOM;
    pub fn CreateWindowExW(
        dwExStyle: DWORD,
        lpClassName: *const u16,
        lpWindowName: *const u16,
        dwStyle: DWORD,
        X: INT,
        Y: INT,
        nWidth: INT,
        nHeight: INT,
        hWndParent: HWND,
        hMenu: HMENU,
        hInstance: HINSTANCE,
        lpParam: *mut c_void,
    ) -> HWND;
    pub fn DestroyWindow(hWnd: HWND) -> BOOL;
    pub fn ShowWindow(hWnd: HWND, nCmdShow: INT) -> BOOL;
    pub fn UpdateWindow(hWnd: HWND) -> BOOL;
    pub fn DefWindowProcW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn PostQuitMessage(nExitCode: INT);
    pub fn GetMessageW(lpMsg: *mut MSG, hWnd: HWND, wMsgFilterMin: UINT, wMsgFilterMax: UINT) -> BOOL;
    pub fn TranslateMessage(lpMsg: *const MSG) -> BOOL;
    pub fn DispatchMessageW(lpMsg: *const MSG) -> LRESULT;
    pub fn PostMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn SendMessageW(hWnd: HWND, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> LRESULT;
    pub fn PostThreadMessageW(idThread: DWORD, Msg: UINT, wParam: WPARAM, lParam: LPARAM) -> BOOL;
    pub fn SetTimer(hWnd: HWND, nIDEvent: usize, uElapse: UINT, lpTimerFunc: *const c_void) -> usize;
    pub fn KillTimer(hWnd: HWND, uIDEvent: usize) -> BOOL;
    pub fn BeginPaint(hWnd: HWND, lpPaint: *mut PAINTSTRUCT) -> HDC;
    pub fn EndPaint(hWnd: HWND, lpPaint: *const PAINTSTRUCT) -> BOOL;
    pub fn InvalidateRect(hWnd: HWND, lpRect: *const RECT, bErase: BOOL) -> BOOL;
    pub fn GetClientRect(hWnd: HWND, lpRect: *mut RECT) -> BOOL;
    pub fn MoveWindow(hWnd: HWND, X: INT, Y: INT, nWidth: INT, nHeight: INT, bRepaint: BOOL) -> BOOL;
    pub fn GetWindowTextLengthW(hWnd: HWND) -> INT;
    pub fn SetWindowTextW(hWnd: HWND, lpString: *const u16) -> BOOL;
    pub fn LoadCursorW(hInstance: HINSTANCE, lpCursorName: *const u16) -> HCURSOR;
    pub fn SetCursor(hCursor: HCURSOR) -> HCURSOR;
    pub fn SetCapture(hWnd: HWND) -> HWND;
    pub fn ReleaseCapture() -> BOOL;
    pub fn TrackMouseEvent(lpEventTrack: *mut TRACKMOUSEEVENT) -> BOOL;
    pub fn SetWindowLongPtrW(hWnd: HWND, nIndex: INT, dwNewLong: isize) -> isize;
    pub fn GetWindowLongPtrW(hWnd: HWND, nIndex: INT) -> isize;
    pub fn DrawTextW(hdc: HDC, lpchText: *const u16, cchText: INT, lprc: *mut RECT, format: UINT) -> INT;
    pub fn GetSystemMetrics(nIndex: INT) -> INT;
    pub fn GetDpiForWindow(hwnd: HWND) -> UINT;
    pub fn SetProcessDPIAware() -> BOOL;
    pub fn SetProcessDpiAwarenessContext(value: isize) -> BOOL;
    pub fn MessageBeep(uType: UINT) -> BOOL;
    pub fn GetFocus() -> HWND;
    pub fn SetFocus(hWnd: HWND) -> HWND;
    pub fn GetKeyState(nVirtKey: INT) -> i16;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GlobalAlloc(uFlags: UINT, dwBytes: usize) -> HGLOBAL;
    pub fn GlobalLock(hMem: HGLOBAL) -> *mut c_void;
    pub fn GlobalUnlock(hMem: HGLOBAL) -> BOOL;
    pub fn GlobalFree(hMem: HGLOBAL) -> HGLOBAL;
    pub fn OpenProcess(dwDesiredAccess: DWORD, bInheritHandle: BOOL, dwProcessId: DWORD) -> HANDLE;
    pub fn CloseHandle(hObject: HANDLE) -> BOOL;
    pub fn QueryFullProcessImageNameW(
        hProcess: HANDLE,
        dwFlags: DWORD,
        lpExeName: *mut u16,
        lpdwSize: *mut DWORD,
    ) -> BOOL;
    pub fn GetModuleHandleW(lpModuleName: *const u16) -> HMODULE;
    pub fn GetCurrentThreadId() -> DWORD;
    pub fn GetCurrentProcessId() -> DWORD;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(hdc: HDC) -> HDC;
    pub fn DeleteDC(hdc: HDC) -> BOOL;
    pub fn CreateDIBSection(
        hdc: HDC,
        pbmi: *const BITMAPINFO,
        usage: UINT,
        ppvBits: *mut *mut c_void,
        hSection: HANDLE,
        offset: DWORD,
    ) -> HBITMAP;
    pub fn SelectObject(hdc: HDC, h: HGDIOBJ) -> HGDIOBJ;
    pub fn DeleteObject(ho: HGDIOBJ) -> BOOL;
    pub fn BitBlt(
        hdc: HDC,
        x: INT,
        y: INT,
        cx: INT,
        cy: INT,
        hdcSrc: HDC,
        x1: INT,
        y1: INT,
        rop: DWORD,
    ) -> BOOL;
    pub fn SetBkMode(hdc: HDC, mode: INT) -> INT;
    pub fn SetBkColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn SetTextColor(hdc: HDC, color: COLORREF) -> COLORREF;
    pub fn CreateSolidBrush(color: COLORREF) -> HBRUSH;
    pub fn CreateFontW(
        cHeight: INT,
        cWidth: INT,
        cEscapement: INT,
        cOrientation: INT,
        cWeight: INT,
        bItalic: DWORD,
        bUnderline: DWORD,
        bStrikeOut: DWORD,
        iCharSet: DWORD,
        iOutPrecision: DWORD,
        iClipPrecision: DWORD,
        iQuality: DWORD,
        iPitchAndFamily: DWORD,
        pszFaceName: *const u16,
    ) -> HFONT;
    pub fn GetDeviceCaps(hdc: HDC, index: INT) -> INT;
}

#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmSetWindowAttribute(
        hwnd: HWND,
        dwAttribute: DWORD,
        pvAttribute: *const c_void,
        cbAttribute: DWORD,
    ) -> i32;
}

#[link(name = "winmm")]
extern "system" {
    pub fn timeBeginPeriod(uPeriod: UINT) -> UINT;
    pub fn timeEndPeriod(uPeriod: UINT) -> UINT;
}

// =========================================================================
// Helper Utilities
// =========================================================================
pub fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide_slice(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Converts #RRGGBB hex to Win32 COLORREF (0x00BBGGRR).
#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

pub fn enable_dpi_awareness() {
    unsafe {
        if SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) == 0 {
            SetProcessDPIAware();
        }
    }
}

pub fn setup_dwm_window(hwnd: HWND) {
    unsafe {
        let top = GetAncestor(hwnd, GA_ROOT);
        let target = if top.is_null() { hwnd } else { top };
        let light: INT = 0;
        let _ = DwmSetWindowAttribute(
            target,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &light as *const INT as *const c_void,
            mem::size_of::<INT>() as DWORD,
        );
        let round: INT = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            target,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &round as *const INT as *const c_void,
            mem::size_of::<INT>() as DWORD,
        );
    }
}

/// RAII guard for 1ms Windows multimedia timer resolution during typing.
/// Makes 12ms AI Mode cadence & 3ms dwell accurate on Windows (default tick is 15.6ms!).
pub struct HighResTimerGuard(bool);

impl HighResTimerGuard {
    pub fn acquire() -> Self {
        let ok = unsafe { timeBeginPeriod(1) == 0 };
        Self(ok)
    }
}

impl Drop for HighResTimerGuard {
    fn drop(&mut self) {
        if self.0 {
            unsafe {
                timeEndPeriod(1);
            }
        }
    }
}

/// RAII guard that guarantees CloseClipboard() is called on exit.
struct ClipboardGuard;

impl ClipboardGuard {
    fn open(retries: u32, delay_ms: u64) -> Option<Self> {
        for _ in 0..retries {
            if unsafe { OpenClipboard(ptr::null_mut()) } != 0 {
                return Some(Self);
            }
            thread::sleep(Duration::from_millis(delay_ms));
        }
        None
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}

// =========================================================================
// Clipboard Access
// =========================================================================
pub fn read_clipboard_unicode(retries: u32, delay_ms: u64) -> (String, bool, String) {
    let _guard = match ClipboardGuard::open(retries, delay_ms) {
        Some(g) => g,
        None => {
            return (
                String::new(),
                true,
                "Could not open Windows clipboard (locked by another application).".to_string(),
            );
        }
    };

    unsafe {
        let h_glb = GetClipboardData(CF_UNICODETEXT);
        if h_glb.is_null() {
            return (String::new(), true, "Clipboard contains no text data.".to_string());
        }
        let ptr = GlobalLock(h_glb) as *const u16;
        if ptr.is_null() {
            return (String::new(), true, "Failed to lock clipboard memory.".to_string());
        }

        // Compute null-terminated UTF-16 length safely
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let slice = std::slice::from_raw_parts(ptr, len);
        let text = String::from_utf16_lossy(slice);
        GlobalUnlock(h_glb);

        if text.is_empty() {
            (String::new(), true, "Clipboard is empty.".to_string())
        } else {
            (text, false, String::new())
        }
    }
}

pub fn write_clipboard_unicode(text: &str) -> bool {
    let _guard = match ClipboardGuard::open(3, 25) {
        Some(g) => g,
        None => return false,
    };

    let wide = to_wide_null(text);
    let byte_len = wide.len() * mem::size_of::<u16>();

    unsafe {
        if EmptyClipboard() == 0 {
            return false;
        }
        let h_glb = GlobalAlloc(GMEM_MOVEABLE, byte_len);
        if h_glb.is_null() {
            return false;
        }
        let ptr = GlobalLock(h_glb) as *mut u16;
        if ptr.is_null() {
            GlobalFree(h_glb);
            return false;
        }
        ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        GlobalUnlock(h_glb);

        if SetClipboardData(CF_UNICODETEXT, h_glb).is_null() {
            GlobalFree(h_glb);
            return false;
        }
        true
    }
}

#[inline]
pub fn get_clipboard_sequence_number() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}

// =========================================================================
// Window & Process Inspection
// =========================================================================
#[derive(Clone, Debug, Default)]
pub struct WindowInfo {
    pub hwnd: usize,
    pub title: String,
    pub pid: u32,
    pub process_name: String,
}

pub fn get_foreground_window_info() -> WindowInfo {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.is_null() {
            return WindowInfo {
                hwnd: 0,
                title: "No Active Window".to_string(),
                pid: 0,
                process_name: "Unknown".to_string(),
            };
        }

        let mut title_buf = [0u16; 512];
        GetWindowTextW(hwnd, title_buf.as_mut_ptr(), title_buf.len() as INT);
        let title_raw = from_wide_slice(&title_buf);
        let title = if title_raw.trim().is_empty() {
            "Untitled Window".to_string()
        } else {
            title_raw.trim().to_string()
        };

        let mut pid: DWORD = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);

        let mut process_name = "Unknown".to_string();
        if pid != 0 {
            // Try PROCESS_QUERY_LIMITED_INFORMATION first (works on protected/elevated procs on Vista+)
            let mut h_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h_proc.is_null() {
                h_proc = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
            }
            if !h_proc.is_null() {
                let mut path_buf = [0u16; 260];
                let mut size = path_buf.len() as DWORD;
                if QueryFullProcessImageNameW(h_proc, 0, path_buf.as_mut_ptr(), &mut size) != 0 {
                    let full = String::from_utf16_lossy(&path_buf[..size as usize]);
                    if let Some(name) = full.rsplit(['\\', '/']).next() {
                        if !name.is_empty() {
                            process_name = name.to_string();
                        }
                    }
                }
                CloseHandle(h_proc);
            }
        }

        WindowInfo {
            hwnd: hwnd as usize,
            title,
            pid,
            process_name,
        }
    }
}

#[inline]
pub fn is_escape_pressed() -> bool {
    unsafe { (GetAsyncKeyState(VK_ESCAPE as INT) as u16 & 0x8000) != 0 }
}

// =========================================================================
// Keystroke Simulation (SendInput + Biometrics)
// =========================================================================
#[inline]
fn make_key_input(vk: WORD, scan: WORD, flags: DWORD) -> INPUT {
    INPUT {
        type_: INPUT_KEYBOARD,
        u: INPUT_UNION {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

pub fn send_unicode_down(code_unit: u16) -> bool {
    let inp = [make_key_input(0, code_unit, KEYEVENTF_UNICODE)];
    unsafe { SendInput(1, inp.as_ptr(), mem::size_of::<INPUT>() as INT) == 1 }
}

pub fn send_unicode_up(code_unit: u16) -> bool {
    let inp = [make_key_input(0, code_unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP)];
    unsafe { SendInput(1, inp.as_ptr(), mem::size_of::<INPUT>() as INT) == 1 }
}

pub fn send_virtual_key_down(vk: WORD) -> bool {
    let inp = [make_key_input(vk, 0, 0)];
    unsafe { SendInput(1, inp.as_ptr(), mem::size_of::<INPUT>() as INT) == 1 }
}

pub fn send_virtual_key_up(vk: WORD) -> bool {
    let inp = [make_key_input(vk, 0, KEYEVENTF_KEYUP)];
    unsafe { SendInput(1, inp.as_ptr(), mem::size_of::<INPUT>() as INT) == 1 }
}

pub fn send_unicode_codepoint(code_unit: u16) -> bool {
    let inputs = [
        make_key_input(0, code_unit, KEYEVENTF_UNICODE),
        make_key_input(0, code_unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
    ];
    unsafe { SendInput(2, inputs.as_ptr(), mem::size_of::<INPUT>() as INT) == 2 }
}

pub fn send_virtual_key(vk: WORD) -> bool {
    let inputs = [
        make_key_input(vk, 0, 0),
        make_key_input(vk, 0, KEYEVENTF_KEYUP),
    ];
    unsafe { SendInput(2, inputs.as_ptr(), mem::size_of::<INPUT>() as INT) == 2 }
}

pub fn send_unicode_with_dwell(code_unit: u16, dwell_s: f64) -> bool {
    let ok_down = send_unicode_down(code_unit);
    if dwell_s > 0.001 {
        thread::sleep(Duration::from_secs_f64(dwell_s));
    }
    let ok_up = send_unicode_up(code_unit);
    ok_down && ok_up
}

pub fn send_virtual_key_with_dwell(vk: WORD, dwell_s: f64) -> bool {
    let ok_down = send_virtual_key_down(vk);
    if dwell_s > 0.001 {
        thread::sleep(Duration::from_secs_f64(dwell_s));
    }
    let ok_up = send_virtual_key_up(vk);
    ok_down && ok_up
}

/// Sends a Ctrl+<key> shortcut chord (e.g., Ctrl+A, Ctrl+C, Ctrl+End).
pub fn send_ctrl_key(vk: WORD) -> bool {
    let ok1 = send_virtual_key_down(VK_CONTROL);
    thread::sleep(Duration::from_millis(8));
    let ok2 = send_virtual_key_with_dwell(vk, 0.012);
    thread::sleep(Duration::from_millis(8));
    let ok3 = send_virtual_key_up(VK_CONTROL);
    ok1 && ok2 && ok3
}

/// Selects backwards `count` characters/newlines using Shift+Left and deletes them.
pub fn delete_trailing_chars(count: usize) -> bool {
    if count == 0 {
        return true;
    }
    send_virtual_key_down(VK_SHIFT);
    thread::sleep(Duration::from_millis(12));
    for _ in 0..count {
        send_virtual_key_with_dwell(VK_LEFT, 0.006);
        thread::sleep(Duration::from_millis(4));
    }
    send_virtual_key_up(VK_SHIFT);
    thread::sleep(Duration::from_millis(12));
    send_virtual_key_with_dwell(VK_BACK, 0.018)
}

pub fn type_character_native(ch: char) -> bool {
    match ch {
        '\n' => send_virtual_key(VK_RETURN),
        '\t' => send_virtual_key(VK_TAB),
        '\r' => true,
        _ => {
            let mut buf = [0u16; 2];
            let units = ch.encode_utf16(&mut buf);
            let mut ok = true;
            for &unit in units.iter() {
                ok &= send_unicode_codepoint(unit);
            }
            ok
        }
    }
}

pub fn type_character_biometric(ch: char, dwell_s: f64) -> bool {
    match ch {
        '\n' => send_virtual_key_with_dwell(VK_RETURN, dwell_s),
        '\t' => send_virtual_key_with_dwell(VK_TAB, dwell_s),
        '\r' => true,
        _ => {
            let mut buf = [0u16; 2];
            let units = ch.encode_utf16(&mut buf);
            let per_unit = dwell_s / (units.len() as f64);
            let mut ok = true;
            for &unit in units.iter() {
                ok &= send_unicode_with_dwell(unit, per_unit);
            }
            ok
        }
    }
}

// =========================================================================
// Cursor Wandering & Refactoring Simulation
// =========================================================================
pub fn get_cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    if unsafe { GetCursorPos(&mut pt) } != 0 {
        (pt.x, pt.y)
    } else {
        (0, 0)
    }
}

pub fn set_cursor_pos(x: i32, y: i32) -> bool {
    unsafe { SetCursorPos(x, y) != 0 }
}

pub fn smooth_cursor_drift(dx: i32, dy: i32, duration_s: f64, steps: usize) -> bool {
    let (start_x, start_y) = get_cursor_pos();
    let total_steps = steps.max(1);
    let interval = Duration::from_secs_f64((duration_s / total_steps as f64).max(0.005));

    for i in 1..=total_steps {
        let t = i as f64 / total_steps as f64;
        let ease = t * t * (3.0 - 2.0 * t);
        let curr_x = start_x + (dx as f64 * ease) as i32;
        let curr_y = start_y + (dy as f64 * ease) as i32;
        set_cursor_pos(curr_x, curr_y);
        thread::sleep(interval);
    }
    true
}

pub fn simulate_select_and_replace(back_count: usize, replace_text: &str, dwell_s: f64) -> bool {
    let mut rng = Rng::from_entropy();
    send_virtual_key_down(VK_SHIFT);
    thread::sleep(Duration::from_millis(20));
    for _ in 0..back_count {
        send_virtual_key_with_dwell(VK_LEFT, dwell_s);
        thread::sleep(Duration::from_millis(15));
    }
    send_virtual_key_up(VK_SHIFT);
    thread::sleep(Duration::from_millis(20));

    thread::sleep(Duration::from_secs_f64(rng.range_f64(0.12, 0.22)));
    send_virtual_key_with_dwell(VK_BACK, dwell_s);
    thread::sleep(Duration::from_secs_f64(rng.range_f64(0.06, 0.11)));

    for ch in replace_text.chars() {
        type_character_biometric(ch, dwell_s);
        thread::sleep(Duration::from_millis(35));
    }
    true
}

// =========================================================================
// Low-Level Global Hotkey Manager (Alt + Z + T & Esc Abort)
// =========================================================================
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyToken {
    Alt,
    Z,
    T,
}

pub fn normalize_vk(vk: u32) -> Option<HotkeyToken> {
    match vk as WORD {
        VK_MENU | VK_LMENU | VK_RMENU => Some(HotkeyToken::Alt),
        VK_Z => Some(HotkeyToken::Z),
        VK_T => Some(HotkeyToken::T),
        _ => None,
    }
}

#[derive(Default)]
struct ChordState {
    alt_down: bool,
    z_down: bool,
    t_down: bool,
    triggered: bool,
    last_z_time: Option<Instant>,
}

impl ChordState {
    fn on_press(&mut self, tok: HotkeyToken, now: Instant) -> bool {
        match tok {
            HotkeyToken::Alt => self.alt_down = true,
            HotkeyToken::Z => {
                self.z_down = true;
                if self.alt_down {
                    self.last_z_time = Some(now);
                }
            }
            HotkeyToken::T => self.t_down = true,
        }

        let simultaneous = self.alt_down && self.z_down && self.t_down;
        let sequential = self.alt_down
            && tok == HotkeyToken::T
            && self
                .last_z_time
                .map(|t| now.duration_since(t) <= Duration::from_millis(1500))
                .unwrap_or(false);

        if (simultaneous || sequential) && !self.triggered {
            self.triggered = true;
            return true;
        }
        false
    }

    fn on_release(&mut self, tok: HotkeyToken) {
        match tok {
            HotkeyToken::Alt => self.alt_down = false,
            HotkeyToken::Z => self.z_down = false,
            HotkeyToken::T => self.t_down = false,
        }
        if !(self.alt_down && self.z_down && self.t_down) {
            self.triggered = false;
        }
    }

    fn clear(&mut self) {
        *self = Self::default();
    }
}

struct HookGlobals {
    chord: Mutex<ChordState>,
    on_hotkey: Mutex<Option<Box<dyn Fn() + Send + Sync + 'static>>>,
    on_abort: Mutex<Option<Box<dyn Fn() + Send + Sync + 'static>>>,
}

static HOOK_GLOBALS: OnceLock<HookGlobals> = OnceLock::new();
static HOOK_HANDLE: AtomicUsize = AtomicUsize::new(0);
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static HOOK_ACTIVE: AtomicBool = AtomicBool::new(false);

fn hook_globals() -> &'static HookGlobals {
    HOOK_GLOBALS.get_or_init(|| HookGlobals {
        chord: Mutex::new(ChordState::default()),
        on_hotkey: Mutex::new(None),
        on_abort: Mutex::new(None),
    })
}

unsafe extern "system" fn ll_keyboard_proc(n_code: INT, w_param: WPARAM, l_param: LPARAM) -> LRESULT {
    if n_code >= 0 && l_param != 0 {
        let kb = &*(l_param as *const KBDLLHOOKSTRUCT);
        // Ignore synthetic keystrokes so TYPO never self-triggers its own hotkey
        if (kb.flags & LLKHF_INJECTED) == 0 {
            let msg = w_param as UINT;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

            if is_down && kb.vkCode == VK_ESCAPE as DWORD {
                if let Ok(guard) = hook_globals().on_abort.try_lock() {
                    if let Some(cb) = guard.as_ref() {
                        cb();
                    }
                }
            } else if let Some(tok) = normalize_vk(kb.vkCode) {
                let mut fire = false;
                if let Ok(mut state) = hook_globals().chord.try_lock() {
                    if is_down {
                        fire = state.on_press(tok, Instant::now());
                    } else if is_up {
                        state.on_release(tok);
                    }
                }
                if fire {
                    if let Ok(guard) = hook_globals().on_hotkey.try_lock() {
                        if let Some(cb) = guard.as_ref() {
                            cb();
                        }
                    }
                }
            }
        }
    }
    CallNextHookEx(HOOK_HANDLE.load(Ordering::Relaxed) as HHOOK, n_code, w_param, l_param)
}

pub struct GlobalHotKeyManager {
    thread: Option<JoinHandle<()>>,
}

impl GlobalHotKeyManager {
    pub fn new<F, G>(on_hotkey: F, on_abort: G) -> Self
    where
        F: Fn() + Send + Sync + 'static,
        G: Fn() + Send + Sync + 'static,
    {
        let g = hook_globals();
        if let Ok(mut cb) = g.on_hotkey.lock() {
            *cb = Some(Box::new(on_hotkey));
        }
        if let Ok(mut cb) = g.on_abort.lock() {
            *cb = Some(Box::new(on_abort));
        }
        Self { thread: None }
    }

    pub fn start(&mut self) -> bool {
        if HOOK_ACTIVE.load(Ordering::SeqCst) {
            return true;
        }
        if let Ok(mut state) = hook_globals().chord.lock() {
            state.clear();
        }
        let handle = thread::Builder::new()
            .name("TypoHotkeyHook".to_string())
            .spawn(|| unsafe {
                let tid = GetCurrentThreadId();
                HOOK_THREAD_ID.store(tid, Ordering::SeqCst);
                let hmod = GetModuleHandleW(ptr::null());
                let hhook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_keyboard_proc), hmod, 0);
                if hhook.is_null() {
                    HOOK_ACTIVE.store(false, Ordering::SeqCst);
                    return;
                }
                HOOK_HANDLE.store(hhook as usize, Ordering::SeqCst);
                HOOK_ACTIVE.store(true, Ordering::SeqCst);

                let mut msg = mem::zeroed::<MSG>();
                while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                UnhookWindowsHookEx(hhook);
                HOOK_HANDLE.store(0, Ordering::SeqCst);
                HOOK_THREAD_ID.store(0, Ordering::SeqCst);
                HOOK_ACTIVE.store(false, Ordering::SeqCst);
            });

        match handle {
            Ok(h) => {
                self.thread = Some(h);
                true
            }
            Err(_) => false,
        }
    }

    pub fn stop(&mut self) {
        let tid = HOOK_THREAD_ID.load(Ordering::SeqCst);
        if tid != 0 {
            unsafe {
                PostThreadMessageW(tid, WM_QUIT, 0, 0);
            }
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        if let Ok(mut state) = hook_globals().chord.lock() {
            state.clear();
        }
    }
}

impl Drop for GlobalHotKeyManager {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_struct_size_matches_win32_abi() {
        #[cfg(target_arch = "x86_64")]
        assert_eq!(mem::size_of::<INPUT>(), 40);
    }

    #[test]
    fn hotkey_normalization_and_chord() {
        assert_eq!(normalize_vk(VK_MENU as u32), Some(HotkeyToken::Alt));
        assert_eq!(normalize_vk(VK_LMENU as u32), Some(HotkeyToken::Alt));
        assert_eq!(normalize_vk(VK_RMENU as u32), Some(HotkeyToken::Alt));
        assert_eq!(normalize_vk(VK_Z as u32), Some(HotkeyToken::Z));
        assert_eq!(normalize_vk(VK_T as u32), Some(HotkeyToken::T));
        assert_eq!(normalize_vk(VK_SPACE as u32), None);

        // Simultaneous chord
        let mut s = ChordState::default();
        let t0 = Instant::now();
        assert!(!s.on_press(HotkeyToken::Alt, t0));
        assert!(!s.on_press(HotkeyToken::Z, t0));
        assert!(s.on_press(HotkeyToken::T, t0));
        assert!(!s.on_press(HotkeyToken::T, t0)); // debounced until released
        s.on_release(HotkeyToken::T);
        assert!(s.on_press(HotkeyToken::T, t0 + Duration::from_millis(50)));

        // Sequential chord: Alt held, Z tapped, then T within 1.5s
        s.clear();
        assert!(!s.on_press(HotkeyToken::Alt, t0));
        assert!(!s.on_press(HotkeyToken::Z, t0));
        s.on_release(HotkeyToken::Z);
        assert!(s.on_press(HotkeyToken::T, t0 + Duration::from_millis(500)));

        // Expired sequential chord (>1.5s)
        s.clear();
        assert!(!s.on_press(HotkeyToken::Alt, t0));
        assert!(!s.on_press(HotkeyToken::Z, t0));
        s.on_release(HotkeyToken::Z);
        assert!(!s.on_press(HotkeyToken::T, t0 + Duration::from_millis(2000)));
    }

    #[test]
    fn foreground_window_and_cursor_primitives() {
        let info = get_foreground_window_info();
        let _ = (info.hwnd, info.pid, info.title, info.process_name);
        let (x, y) = get_cursor_pos();
        let _ = (x, y);
    }
}
