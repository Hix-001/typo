//! Nothing OS Minimal Native Win32 UI for TYPO.
//! Pure Win32 + custom SDF-antialiased GDI double-buffered canvas.
//! Targets ~2–6 MB RAM and <30ms cold startup on even the oldest potato PCs.

use std::cell::RefCell;
use std::ffi::c_void;
use std::mem;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::clipboard;
use crate::engine::{EngineEvent, EngineState, TypingEngine};
use crate::gfx::{
    Canvas, Color, RectF, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    DT_WORDBREAK,
};
use crate::win32::{
    self, to_wide_null, AddClipboardFormatListener, BeginPaint, CreateFontW, CreateSolidBrush,
    CreateWindowExW, DefWindowProcW, DeleteObject, DispatchMessageW, EndPaint, GetClientRect,
    GetKeyState, GetMessageW, GetModuleHandleW, GetSystemMetrics, GetWindowTextLengthW,
    GetWindowTextW, InvalidateRect, KillTimer, LoadCursorW, MessageBeep, MoveWindow, PostMessageW,
    PostQuitMessage, RegisterClassExW, ReleaseCapture, RemoveClipboardFormatListener, SendMessageW,
    SetCapture, SetCursor, SetFocus, SetTimer, SetWindowTextW, ShowWindow, TranslateMessage,
    UpdateWindow, GlobalHotKeyManager, HBRUSH, HFONT, HWND, INT, LPARAM, LRESULT,
    MINMAXINFO, MSG, PAINTSTRUCT, PRIMARY_HOTKEY_LABEL, RECT, UINT, WNDCLASSEXW, WPARAM,
    EC_LEFTMARGIN, EC_RIGHTMARGIN, EM_SETMARGINS, EM_SETSEL, EN_CHANGE, VK_A, VK_CONTROL,
    VK_ESCAPE, WM_ACTIVATE, WM_CLIPBOARDUPDATE, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_DESTROY,
    WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WM_SETCURSOR, WM_SETFONT, WM_SIZE, WM_TIMER, WM_USER,
};

// =========================================================================
// Nothing Design Tokens (Exact match with typo/ui.py)
// =========================================================================
const COLOR_BG: Color = Color::hex(0xF4F4F4);
const COLOR_INK: Color = Color::hex(0x040404);
const COLOR_BORDER: Color = Color::hex(0xD8D9D9);
const COLOR_SURFACE: Color = Color::hex(0xFFFFFF);
const COLOR_MUTED: Color = Color::hex(0x595A5A);
const COLOR_DETAIL: Color = Color::hex(0x3C3C3C);
const COLOR_WARNING: Color = Color::hex(0xFFC700);
const COLOR_SWITCH_OFF: Color = Color::hex(0xE2E2E2);

const WM_APP_HOTKEY: UINT = WM_USER + 1;
const WM_APP_ABORT: UINT = WM_USER + 2;
const WM_APP_STATE: UINT = WM_USER + 3;
const WM_APP_COUNTDOWN: UINT = WM_USER + 4;
const WM_APP_ERROR: UINT = WM_USER + 5;

const TIMER_CLIPBOARD: usize = 1;
const TIMER_TARGET: usize = 2;
const TIMER_RESET_IDLE: usize = 3;

const ID_EDITOR: usize = 1001;

const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_VISIBLE: u32 = 0x1000_0000;
const WS_CHILD: u32 = 0x4000_0000;
const WS_VSCROLL: u32 = 0x0020_0000;
const WS_CLIPCHILDREN: u32 = 0x0200_0000;
const ES_MULTILINE: u32 = 0x0004;
const ES_AUTOVSCROLL: u32 = 0x0040;
const ES_WANTRETURN: u32 = 0x1000;

const CS_HREDRAW: u32 = 0x0002;
const CS_VREDRAW: u32 = 0x0001;
const WS_MAXIMIZE: u32 = 0x0100_0000;
const SW_SHOWMAXIMIZED: i32 = 3;
const SW_SHOW: i32 = 5;
const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const MB_OK: u32 = 0x00;
const MB_ICONHAND: u32 = 0x10;
const MB_ICONASTERISK: u32 = 0x40;
const CLEARTYPE_QUALITY: u32 = 5;
const DEFAULT_CHARSET: u32 = 1;
const FW_NORMAL: i32 = 400;
const FW_SEMIBOLD: i32 = 600;
const FW_BOLD: i32 = 700;

const EMPTY_PLACEHOLDER: &str =
    "Windows clipboard buffer is empty.\r\nCopy source code from your IDE, or click 'Load Sample Code' above.";

const SAMPLE_CODE: &str = "#include <vector>\r\n\
#include <string>\r\n\
using namespace std;\r\n\
\r\n\
class Solution {\r\n\
public:\r\n\
    int closedIsland(vector<vector<int>>& grid) {\r\n\
        int rows = static_cast<int>(grid.size());\r\n\
        if (rows == 0) return 0;\r\n\
        int cols = static_cast<int>(grid[0].size());\r\n\
        int islands = 0;\r\n\
\r\n\
        // Explore connected components and count closed islands.\r\n\
        for (int r = 0; r < rows; ++r) {\r\n\
            for (int c = 0; c < cols; ++c) {\r\n\
                if (grid[r][c] == 0) {\r\n\
                    // Add your traversal here.\r\n\
                }\r\n\
            }\r\n\
        }\r\n\
        return islands;\r\n\
    }\r\n\
};";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Studio,
    Speed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HitId {
    NavStudio,
    NavSpeed,
    HotkeyCapsule,
    AbortBtn,
    TargetPill,
    PlusBtn,
    TabStudio,
    TabSpeed,
    SliderMistake,
    SliderSafety,
    BtnRefresh,
    BtnLoadSample,
    SwCursorWander,
    SwComplexity,
    SwIncremental,
    SwRefactor,
    BtnEngage1000,
    SwAi,
    BtnEngage360,
    SwInhuman,
    SliderWpm,
}

struct HitBox {
    id: HitId,
    rect: RectF,
    clickable: bool,
}

#[derive(Clone)]
struct Fonts {
    title: HFONT,
    heading: HFONT,
    body: HFONT,
    body_semi: HFONT,
    small: HFONT,
    tiny: HFONT,
    mono: HFONT,
    mono_sm: HFONT,
    mono_bold: HFONT,
    logo: HFONT,
}

impl Fonts {
    fn create(dpi: u32) -> Self {
        let px = |pt: f32| -> i32 { -((pt * dpi as f32 / 72.0).round() as i32).max(1) };
        let mk = |pt: f32, weight: i32, face: &str| -> HFONT {
            let wf = to_wide_null(face);
            unsafe {
                CreateFontW(
                    px(pt),
                    0,
                    0,
                    0,
                    weight,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET,
                    0,
                    0,
                    CLEARTYPE_QUALITY,
                    0,
                    wf.as_ptr(),
                )
            }
        };
        Self {
            title: mk(15.0, FW_SEMIBOLD, "Segoe UI"),
            heading: mk(10.5, FW_SEMIBOLD, "Segoe UI"),
            body: mk(9.0, FW_NORMAL, "Segoe UI"),
            body_semi: mk(9.0, FW_SEMIBOLD, "Segoe UI"),
            small: mk(7.8, FW_NORMAL, "Segoe UI"),
            tiny: mk(6.8, FW_SEMIBOLD, "Segoe UI"),
            mono: mk(9.2, FW_NORMAL, "Consolas"),
            mono_sm: mk(8.0, FW_NORMAL, "Consolas"),
            mono_bold: mk(8.2, FW_BOLD, "Consolas"),
            logo: mk(13.0, FW_BOLD, "Segoe UI"),
        }
    }

    fn destroy(&self) {
        let all = [
            self.title,
            self.heading,
            self.body,
            self.body_semi,
            self.small,
            self.tiny,
            self.mono,
            self.mono_sm,
            self.mono_bold,
            self.logo,
        ];
        unsafe {
            for f in all {
                if !f.is_null() {
                    DeleteObject(f);
                }
            }
        }
    }
}

/// Pure UI state model (unit-testable without a window).
#[derive(Clone, Debug)]
pub struct UiState {
    pub active_tab: Tab,
    pub mistake_val: i32, // 0..=50 (15 -> 1.5%)
    pub safety_val: i32,  // 10..=80 (30 -> 3.0s)
    pub wpm_val: i32,     // 30..=1000 (default 80)
    pub ai_mode: bool,
    pub inhuman_mode: bool,
    pub cursor_wander: bool,
    pub complexity_throttler: bool,
    pub incremental_mode: bool,
    pub refactor_sim: bool,
    pub target_text: String,
    pub code_meta: String,
    pub code_has_content: bool,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            active_tab: Tab::Studio,
            mistake_val: 15,
            safety_val: 30,
            wpm_val: 80,
            ai_mode: false,
            inhuman_mode: false,
            cursor_wander: true,
            complexity_throttler: true,
            incremental_mode: false,
            refactor_sim: true,
            target_text: "● Target: Standby".to_string(),
            code_meta: "Clipboard empty".to_string(),
            code_has_content: false,
        }
    }
}

impl UiState {
    pub fn engage_1000_wpm(&mut self) {
        self.inhuman_mode = false;
        self.ai_mode = true;
        self.wpm_val = 1000;
    }

    pub fn set_ai_toggled(&mut self, checked: bool) {
        self.ai_mode = checked;
        if checked {
            self.inhuman_mode = false;
            self.wpm_val = 1000;
        } else if !self.inhuman_mode {
            self.wpm_val = 80;
        }
    }

    pub fn engage_360_wpm(&mut self) {
        self.ai_mode = false;
        self.inhuman_mode = true;
        self.wpm_val = 360;
    }

    pub fn set_inhuman_toggled(&mut self, checked: bool) {
        self.inhuman_mode = checked;
        if checked {
            self.ai_mode = false;
            self.wpm_val = 360;
        } else if !self.ai_mode {
            self.wpm_val = 80;
        }
    }

    pub fn set_wpm_slider(&mut self, val: i32) {
        let clamped = val.clamp(30, 1000);
        self.wpm_val = clamped;
        self.ai_mode = clamped >= 800;
        self.inhuman_mode = (300..800).contains(&clamped);
    }

    pub fn sync_to_engine(&self, engine: &TypingEngine) {
        if let Ok(mut cfg) = engine.config.lock() {
            cfg.mistake_rate = self.mistake_val as f64 / 1000.0;
            cfg.safety_delay = self.safety_val as f64 / 10.0;
            cfg.wpm = self.wpm_val as f64;
            cfg.ai_mode = self.ai_mode;
            cfg.inhuman_mode = self.inhuman_mode;
            cfg.cursor_wandering_enabled = self.cursor_wander;
            cfg.complexity_throttler_enabled = self.complexity_throttler;
            cfg.incremental_construction_mode = self.incremental_mode;
            cfg.refactoring_simulation_enabled = self.refactor_sim;
        }
    }
}

struct AppState {
    hwnd: HWND,
    editor_hwnd: HWND,
    editor_brush: HBRUSH,
    canvas: Option<Canvas>,
    fonts: Fonts,
    scale: f32,
    width: i32,
    height: i32,
    ui: UiState,
    engine: TypingEngine,
    hotkey_mgr: Option<GlobalHotKeyManager>,
    last_clip_seq: u32,
    last_clip_text: String,
    hovered: Option<HitId>,
    dragging: Option<HitId>,
    hitboxes: Vec<HitBox>,
    slider_mistake_rect: RectF,
    slider_safety_rect: RectF,
    slider_wpm_rect: RectF,
    editor_rect: RectF,
    suppress_editor_change: bool,
}

static SUPPRESS_EDITOR_CHANGE: AtomicBool = AtomicBool::new(false);

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn with_app<R>(f: impl FnOnce(&mut AppState) -> R) -> Option<R> {
    APP.with(|cell| {
        let mut borrow = cell.try_borrow_mut().ok()?;
        borrow.as_mut().map(f)
    })
}

fn s_val(v: f32, scale: f32) -> f32 {
    v * scale
}

fn get_editor_text(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as INT);
        String::from_utf16_lossy(&buf[..copied.max(0) as usize])
    }
}

fn set_editor_text(app: &mut AppState, text: &str) {
    if app.editor_hwnd.is_null() {
        return;
    }
    let normalized = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let wide = to_wide_null(&normalized);
    SUPPRESS_EDITOR_CHANGE.store(true, Ordering::SeqCst);
    app.suppress_editor_change = true;
    unsafe {
        SetWindowTextW(app.editor_hwnd, wide.as_ptr());
    }
    app.suppress_editor_change = false;
    SUPPRESS_EDITOR_CHANGE.store(false, Ordering::SeqCst);
    update_code_stats(app, &normalized);
}

fn update_code_stats(app: &mut AppState, raw_text: &str) {
    let text = raw_text.replace("\r\n", "\n");
    if text.is_empty() || text.starts_with("Windows clipboard buffer is empty.") {
        app.ui.code_meta = "Clipboard empty".to_string();
        app.ui.code_has_content = false;
        return;
    }
    let stats = clipboard::analyze_clipboard_content(&text);
    let tag = if stats.has_code {
        " • Code detected"
    } else {
        ""
    };
    app.ui.code_meta = format!(
        "{} characters • {} lines • {} tokens{}",
        stats.char_count, stats.line_count, stats.word_count, tag
    );
    app.ui.code_has_content = true;
}

fn sync_clipboard(app: &mut AppState, force: bool) {
    let st = app.engine.state();
    if !force && matches!(st, EngineState::Countdown | EngineState::Typing) {
        return;
    }

    let seq = clipboard::get_clipboard_sequence_number();
    if !force && seq != 0 && seq == app.last_clip_seq {
        return;
    }

    let (text, is_empty, _) = clipboard::get_current_clipboard();
    app.last_clip_seq = seq;

    if !is_empty && !text.is_empty() {
        let editor_now = get_editor_text(app.editor_hwnd).replace("\r\n", "\n");
        let text_norm = text.replace("\r\n", "\n");
        if force || text_norm != app.last_clip_text || text_norm != editor_now {
            app.last_clip_text = text_norm;
            set_editor_text(app, &text);
            invalidate(app.hwnd);
        }
    } else if is_empty {
        let editor_now = get_editor_text(app.editor_hwnd);
        if force || editor_now.is_empty() || editor_now.starts_with("Windows clipboard buffer is empty.") {
            app.last_clip_text.clear();
            app.ui.code_meta = "Clipboard empty".to_string();
            app.ui.code_has_content = false;
            invalidate(app.hwnd);
        }
    }
}

fn load_sample(app: &mut AppState) {
    set_editor_text(app, SAMPLE_CODE);
    app.last_clip_text = SAMPLE_CODE.replace("\r\n", "\n");
    clipboard::set_clipboard_text(SAMPLE_CODE);
    app.last_clip_seq = clipboard::get_clipboard_sequence_number();
    unsafe {
        MessageBeep(MB_OK);
    }
    invalidate(app.hwnd);
}

fn trigger_execution(app: &mut AppState) {
    let st = app.engine.state();
    if matches!(st, EngineState::Countdown | EngineState::Typing) {
        return;
    }

    sync_clipboard(app, false);
    let mut text = get_editor_text(app.editor_hwnd).replace("\r\n", "\n");
    if text.is_empty() || text.starts_with("Windows clipboard buffer is empty.") {
        let (cb_text, is_empty, _) = clipboard::get_current_clipboard();
        if !is_empty && !cb_text.is_empty() {
            text = cb_text.replace("\r\n", "\n");
        } else {
            text = SAMPLE_CODE.replace("\r\n", "\n");
            set_editor_text(app, SAMPLE_CODE);
        }
    }

    app.ui.sync_to_engine(&app.engine);
    app.ui.target_text = "⏳ Armed...".to_string();
    let hwnd_usize = app.hwnd as usize;
    app.engine.start(text, move |evt| match evt {
        EngineEvent::StateChanged(new_state, detail) => {
            let _ = detail;
            unsafe {
                PostMessageW(hwnd_usize as HWND, WM_APP_STATE, new_state as usize, 0);
            }
        }
        EngineEvent::Countdown(left) => {
            let tenths = (left * 10.0).round() as usize;
            unsafe {
                PostMessageW(hwnd_usize as HWND, WM_APP_COUNTDOWN, tenths, 0);
            }
        }
        EngineEvent::Error => unsafe {
            PostMessageW(hwnd_usize as HWND, WM_APP_ERROR, 0, 0);
        },
    });
    unsafe {
        MessageBeep(MB_OK);
    }
    invalidate(app.hwnd);
}

fn trigger_abort(app: &mut AppState) {
    app.engine.stop();
    app.engine.set_idle_if_finished();
    app.ui.target_text = "● Target: Standby".to_string();
    unsafe {
        KillTimer(app.hwnd, TIMER_RESET_IDLE);
        MessageBeep(MB_ICONHAND);
    }
    invalidate(app.hwnd);
}

fn toggle_execution(app: &mut AppState) {
    if matches!(app.engine.state(), EngineState::Countdown | EngineState::Typing) {
        trigger_abort(app);
    } else {
        trigger_execution(app);
    }
}

fn invalidate(hwnd: HWND) {
    if !hwnd.is_null() {
        unsafe {
            InvalidateRect(hwnd, ptr::null(), 0);
        }
    }
}

fn position_editor(app: &mut AppState) {
    if app.editor_hwnd.is_null() {
        return;
    }
    if app.ui.active_tab == Tab::Studio && app.editor_rect.w > 20.0 && app.editor_rect.h > 20.0 {
        unsafe {
            MoveWindow(
                app.editor_hwnd,
                app.editor_rect.x.round() as i32,
                app.editor_rect.y.round() as i32,
                app.editor_rect.w.round() as i32,
                app.editor_rect.h.round() as i32,
                1,
            );
            ShowWindow(app.editor_hwnd, SW_SHOW);
        }
    } else {
        unsafe {
            ShowWindow(app.editor_hwnd, 0); // SW_HIDE
        }
    }
}

fn apply_slider_at(app: &mut AppState, id: HitId, px: f32) {
    let (rect, min_v, max_v) = match id {
        HitId::SliderMistake => (app.slider_mistake_rect, 0, 50),
        HitId::SliderSafety => (app.slider_safety_rect, 10, 80),
        HitId::SliderWpm => (app.slider_wpm_rect, 30, 1000),
        _ => return,
    };
    if rect.w <= 1.0 {
        return;
    }
    let pad = s_val(7.0, app.scale);
    let track_x0 = rect.x + pad;
    let track_w = (rect.w - pad * 2.0).max(1.0);
    let t = ((px - track_x0) / track_w).clamp(0.0, 1.0);
    let val = min_v + (t * (max_v - min_v) as f32).round() as i32;

    match id {
        HitId::SliderMistake => app.ui.mistake_val = val,
        HitId::SliderSafety => app.ui.safety_val = val,
        HitId::SliderWpm => app.ui.set_wpm_slider(val),
        _ => {}
    }
    app.ui.sync_to_engine(&app.engine);
    invalidate(app.hwnd);
}

fn handle_click(app: &mut AppState, id: HitId) {
    match id {
        HitId::NavStudio | HitId::TabStudio => {
            app.ui.active_tab = Tab::Studio;
            compute_layout_only(app);
            position_editor(app);
        }
        HitId::NavSpeed | HitId::TabSpeed => {
            app.ui.active_tab = Tab::Speed;
            position_editor(app);
        }
        HitId::HotkeyCapsule => trigger_execution(app),
        HitId::AbortBtn => trigger_abort(app),
        HitId::TargetPill => toggle_execution(app),
        HitId::PlusBtn | HitId::BtnLoadSample => load_sample(app),
        HitId::BtnRefresh => {
            sync_clipboard(app, true);
            unsafe { MessageBeep(MB_OK) };
        }
        HitId::SwCursorWander => {
            app.ui.cursor_wander = !app.ui.cursor_wander;
            app.ui.sync_to_engine(&app.engine);
        }
        HitId::SwComplexity => {
            app.ui.complexity_throttler = !app.ui.complexity_throttler;
            app.ui.sync_to_engine(&app.engine);
        }
        HitId::SwIncremental => {
            app.ui.incremental_mode = !app.ui.incremental_mode;
            app.ui.sync_to_engine(&app.engine);
        }
        HitId::SwRefactor => {
            app.ui.refactor_sim = !app.ui.refactor_sim;
            app.ui.sync_to_engine(&app.engine);
        }
        HitId::BtnEngage1000 => {
            app.ui.engage_1000_wpm();
            app.ui.sync_to_engine(&app.engine);
            unsafe { MessageBeep(MB_ICONASTERISK) };
        }
        HitId::SwAi => {
            app.ui.set_ai_toggled(!app.ui.ai_mode);
            app.ui.sync_to_engine(&app.engine);
        }
        HitId::BtnEngage360 => {
            app.ui.engage_360_wpm();
            app.ui.sync_to_engine(&app.engine);
            unsafe { MessageBeep(MB_ICONASTERISK) };
        }
        HitId::SwInhuman => {
            app.ui.set_inhuman_toggled(!app.ui.inhuman_mode);
            app.ui.sync_to_engine(&app.engine);
        }
        HitId::SliderMistake | HitId::SliderSafety | HitId::SliderWpm => {}
    }
    invalidate(app.hwnd);
}

fn draw_switch(c: &mut Canvas, r: RectF, checked: bool, s: f32) {
    let radius = r.h * 0.5;
    let track_fill = if checked { COLOR_INK } else { COLOR_SWITCH_OFF };
    let border = if checked { COLOR_INK } else { COLOR_BORDER };
    c.card(r, radius, track_fill, border, 1.0 * s);
    let knob_r = r.h * 0.5 - 3.0 * s;
    let knob_cx = if checked {
        r.x + r.w - radius
    } else {
        r.x + radius
    };
    let knob_cy = r.y + radius;
    let knob_color = if checked { COLOR_SURFACE } else { COLOR_INK };
    c.fill_circle(knob_cx, knob_cy, knob_r, knob_color);
}

fn draw_slider(c: &mut Canvas, r: RectF, val: i32, min_v: i32, max_v: i32, hovered: bool, s: f32) {
    let pad = 7.0 * s;
    let track_x = r.x + pad;
    let track_w = (r.w - pad * 2.0).max(1.0);
    let cy = r.y + r.h * 0.5;
    let th = 4.0 * s;
    let t = ((val - min_v) as f32 / (max_v - min_v) as f32).clamp(0.0, 1.0);
    let knob_x = track_x + t * track_w;

    c.fill_round_rect(RectF::new(track_x, cy - th * 0.5, track_w, th), th * 0.5, COLOR_BORDER);
    c.fill_round_rect(
        RectF::new(track_x, cy - th * 0.5, (knob_x - track_x).max(0.0), th),
        th * 0.5,
        COLOR_INK,
    );
    let knob_fill = if hovered { COLOR_DETAIL } else { COLOR_INK };
    c.circle_bordered(knob_x, cy, 7.5 * s, knob_fill, COLOR_SURFACE, 2.0 * s);
}

fn draw_pill_btn(
    c: &mut Canvas,
    r: RectF,
    label: &str,
    font: HFONT,
    primary: bool,
    hovered: bool,
    s: f32,
) {
    let (bg, border, fg) = if primary {
        (if hovered { COLOR_DETAIL } else { COLOR_INK }, if hovered { COLOR_DETAIL } else { COLOR_INK }, COLOR_SURFACE)
    } else {
        (if hovered { COLOR_BG } else { COLOR_SURFACE }, if hovered { COLOR_INK } else { COLOR_BORDER }, COLOR_INK)
    };
    c.card(r, 6.0 * s, bg, border, 1.0 * s);
    c.draw_text(label, r, font, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
}

fn compute_layout_only(app: &mut AppState) {
    let s = app.scale;
    let w = app.width as f32;
    let h = app.height as f32;
    let m = 14.0 * s;
    let gap = 12.0 * s;
    let sb_w = 204.0 * s;
    let ws_x = m + sb_w + gap;
    let ws_w = (w - ws_x - m).max(200.0);
    let header_h = 46.0 * s;
    let capsule_y = m + header_h + 10.0 * s;
    let capsule_h = 38.0 * s;
    let deck_y = capsule_y + capsule_h + gap;
    let deck_h = (h - deck_y - m).max(160.0);

    if app.ui.active_tab == Tab::Studio {
        let sliders_h = 78.0 * s;
        let stealth_h = 154.0 * s;
        let buf_y = deck_y + sliders_h + gap;
        let buf_h = (deck_h - sliders_h - stealth_h - gap * 2.0).max(100.0);
        app.editor_rect = RectF::new(
            buf_x_pad(ws_x, s),
            buf_y + 42.0 * s,
            (ws_w - 32.0 * s).max(80.0),
            (buf_h - 68.0 * s).max(40.0),
        );
    }
}

#[inline]
fn buf_x_pad(ws_x: f32, s: f32) -> f32 {
    ws_x + 16.0 * s
}

fn paint_app(app: &mut AppState, target_hdc: *mut c_void) {
    let w = app.width;
    let h = app.height;
    if w <= 0 || h <= 0 {
        return;
    }

    if app.canvas.is_none() {
        app.canvas = Canvas::new(target_hdc, w, h);
    }
    let Some(mut canvas) = app.canvas.take() else {
        return;
    };
    canvas.ensure_size(target_hdc, w, h);

    let s = app.scale;
    let fw = w as f32;
    let fh = h as f32;
    let fonts = app.fonts.clone();
    let hovered = app.hovered;
    app.hitboxes.clear();

    // Ground
    canvas.clear(COLOR_BG);

    let m = 14.0 * s;
    let gap = 12.0 * s;
    let sb_w = 204.0 * s;
    let sb_r = RectF::new(m, m, sb_w, (fh - m * 2.0).max(100.0));

    // =========================================================================
    // 1. Left Sidebar Panel
    // =========================================================================
    canvas.card(sb_r, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);

    let sb_px = sb_r.x + 12.0 * s;
    let sb_pw = sb_r.w - 24.0 * s;
    let mut sy = sb_r.y + 12.0 * s;

    // Profile Card
    let prof_r = RectF::new(sb_px, sy, sb_pw, 50.0 * s);
    canvas.card(prof_r, 6.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
    let logo_r = RectF::new(prof_r.x + 8.0 * s, prof_r.y + 9.0 * s, 32.0 * s, 32.0 * s);
    canvas.fill_round_rect(logo_r, 4.0 * s, COLOR_INK);
    canvas.draw_text("T", logo_r, fonts.logo, COLOR_SURFACE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    canvas.draw_text(
        "TYPO STUDIO",
        RectF::new(logo_r.x + logo_r.w + 8.0 * s, prof_r.y + 10.0 * s, 108.0 * s, 16.0 * s),
        fonts.body_semi,
        COLOR_INK,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    canvas.draw_text(
        "Precision Automation",
        RectF::new(logo_r.x + logo_r.w + 8.0 * s, prof_r.y + 25.0 * s, 114.0 * s, 14.0 * s),
        fonts.small,
        COLOR_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    canvas.fill_circle(prof_r.x + prof_r.w - 13.0 * s, prof_r.y + prof_r.h * 0.5, 3.2 * s, COLOR_WARNING);
    sy += 50.0 * s + 12.0 * s;

    // Nav Groups
    let nav_groups: &[(&str, &[(&str, Option<HitId>, bool)])] = &[
        ("CONTROL DECK", &[("Control Deck", Some(HitId::NavStudio), false)]),
        ("PRECISION INPUT ENGINE", &[("Live Chat", Some(HitId::NavStudio), false), ("Images", Some(HitId::NavStudio), false)]),
        ("SEQUENCER", &[("Sequencer Deck", Some(HitId::NavStudio), true), ("Biometrics Lab", Some(HitId::NavSpeed), false)]),
        ("TOOLS", &[("Code Memory", Some(HitId::NavStudio), false), ("Session Telemetry", Some(HitId::NavStudio), false)]),
    ];
    for (heading, items) in nav_groups {
        canvas.draw_text(
            heading,
            RectF::new(sb_px + 2.0 * s, sy, sb_pw, 16.0 * s),
            fonts.tiny,
            COLOR_MUTED,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        sy += 17.0 * s;
        for &(name, target, has_beacon) in *items {
            let is_active = (name == "Control Deck" && app.ui.active_tab == Tab::Studio)
                || (name == "Biometrics Lab" && app.ui.active_tab == Tab::Speed);
            let nr = RectF::new(sb_px, sy, sb_pw, 28.0 * s);
            if is_active {
                canvas.fill_round_rect(nr, 6.0 * s, COLOR_INK);
                canvas.draw_text(
                    "•",
                    RectF::new(nr.x + 8.0 * s, nr.y, 12.0 * s, nr.h),
                    fonts.body,
                    COLOR_WARNING,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                canvas.draw_text(
                    name,
                    RectF::new(nr.x + 24.0 * s, nr.y, nr.w - 32.0 * s, nr.h),
                    fonts.body,
                    COLOR_SURFACE,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
            } else {
                let is_hov = hovered == target && name == "Biometrics Lab";
                if is_hov {
                    canvas.card(nr, 6.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
                }
                canvas.draw_text(
                    "•",
                    RectF::new(nr.x + 8.0 * s, nr.y, 12.0 * s, nr.h),
                    fonts.body,
                    COLOR_MUTED,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                );
                canvas.draw_text(
                    name,
                    RectF::new(nr.x + 24.0 * s, nr.y, nr.w - 38.0 * s, nr.h),
                    fonts.body,
                    COLOR_INK,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );
                if has_beacon {
                    canvas.fill_circle(nr.x + nr.w - 12.0 * s, nr.y + nr.h * 0.5, 2.8 * s, COLOR_WARNING);
                }
            }
            if let Some(hid) = target {
                if name == "Control Deck" || name == "Biometrics Lab" {
                    app.hitboxes.push(HitBox { id: hid, rect: nr, clickable: true });
                }
            }
            sy += 30.0 * s;
        }
        sy += 6.0 * s;
    }

    // Bottom Hardware Hotkey Card
    let hk_h = 84.0 * s;
    let hk_r = RectF::new(sb_px, sb_r.y + sb_r.h - 12.0 * s - hk_h, sb_pw, hk_h);
    canvas.card(hk_r, 6.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
    canvas.draw_text(
        "HARDWARE HOTKEY",
        RectF::new(hk_r.x + 10.0 * s, hk_r.y + 8.0 * s, hk_r.w - 20.0 * s, 14.0 * s),
        fonts.tiny,
        COLOR_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let kc_r = RectF::new(hk_r.x + 10.0 * s, hk_r.y + 26.0 * s, hk_r.w - 20.0 * s, 28.0 * s);
    let kc_bg = if hovered == Some(HitId::HotkeyCapsule) { COLOR_DETAIL } else { COLOR_INK };
    canvas.fill_round_rect(kc_r, 4.0 * s, kc_bg);
    canvas.fill_circle(kc_r.x + 14.0 * s, kc_r.y + kc_r.h * 0.5, 3.2 * s, COLOR_WARNING);
    canvas.draw_text(
        PRIMARY_HOTKEY_LABEL,
        RectF::new(kc_r.x + 26.0 * s, kc_r.y, kc_r.w - 32.0 * s, kc_r.h),
        fonts.mono_sm,
        COLOR_SURFACE,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    app.hitboxes.push(HitBox { id: HitId::HotkeyCapsule, rect: kc_r, clickable: true });

    let ab_r = RectF::new(hk_r.x + 10.0 * s, hk_r.y + 58.0 * s, hk_r.w - 20.0 * s, 20.0 * s);
    let ab_col = if hovered == Some(HitId::AbortBtn) { COLOR_INK } else { COLOR_MUTED };
    canvas.draw_text(
        "!  Emergency Abort [ Esc ]",
        ab_r,
        fonts.mono_sm,
        ab_col,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    app.hitboxes.push(HitBox { id: HitId::AbortBtn, rect: ab_r, clickable: true });

    // =========================================================================
    // 2. Right Workspace Header
    // =========================================================================
    let ws_x = m + sb_w + gap;
    let ws_w = (fw - ws_x - m).max(200.0);
    let header_h = 46.0 * s;

    canvas.draw_text(
        "TYPO ⚡",
        RectF::new(ws_x + 4.0 * s, m + 2.0 * s, 160.0 * s, 16.0 * s),
        fonts.small,
        COLOR_MUTED,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE,
    );
    let deck_title = match app.ui.active_tab {
        Tab::Studio => "Control Deck · Studio Sequencer",
        Tab::Speed => "Speed Deck · Cadence & AI Mode",
    };
    canvas.draw_text(
        deck_title,
        RectF::new(ws_x + 4.0 * s, m + 16.0 * s, ws_w - 210.0 * s, 28.0 * s),
        fonts.title,
        COLOR_INK,
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
    );

    let tp_w = 188.0 * s;
    let tp_r = RectF::new(ws_x + ws_w - tp_w, m + 8.0 * s, tp_w, 32.0 * s);
    draw_pill_btn(
        &mut canvas,
        tp_r,
        &app.ui.target_text,
        fonts.body_semi,
        true,
        hovered == Some(HitId::TargetPill),
        s,
    );
    app.hitboxes.push(HitBox { id: HitId::TargetPill, rect: tp_r, clickable: true });

    // =========================================================================
    // 3. Capsule Navigation Bar
    // =========================================================================
    let capsule_y = m + header_h + 10.0 * s;
    let capsule_h = 38.0 * s;
    let cap_r = RectF::new(ws_x, capsule_y, ws_w, capsule_h);
    canvas.card(cap_r, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);

    let plus_r = RectF::new(cap_r.x + 6.0 * s, cap_r.y + 5.0 * s, 28.0 * s, 28.0 * s);
    let plus_bg = if hovered == Some(HitId::PlusBtn) { COLOR_DETAIL } else { COLOR_INK };
    canvas.fill_round_rect(plus_r, 4.0 * s, plus_bg);
    canvas.draw_text("+", plus_r, fonts.heading, COLOR_SURFACE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
    app.hitboxes.push(HitBox { id: HitId::PlusBtn, rect: plus_r, clickable: true });

    let t_studio_r = RectF::new(plus_r.x + plus_r.w + 6.0 * s, plus_r.y, 82.0 * s, 28.0 * s);
    let t_speed_r = RectF::new(t_studio_r.x + t_studio_r.w + 4.0 * s, plus_r.y, 80.0 * s, 28.0 * s);
    for (tab, tr, hid, name) in [
        (Tab::Studio, t_studio_r, HitId::TabStudio, "Studio"),
        (Tab::Speed, t_speed_r, HitId::TabSpeed, "Speed"),
    ] {
        let active = app.ui.active_tab == tab;
        if active {
            canvas.fill_round_rect(tr, 4.0 * s, COLOR_INK);
            let txt = format!("● {}", name);
            canvas.draw_text(&txt, tr, fonts.body, COLOR_SURFACE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        } else {
            if hovered == Some(hid) {
                canvas.card(tr, 4.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
            }
            let fg = if hovered == Some(hid) { COLOR_INK } else { COLOR_MUTED };
            canvas.draw_text(name, tr, fonts.body, fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
        }
        app.hitboxes.push(HitBox { id: hid, rect: tr, clickable: true });
    }

    // =========================================================================
    // 4. Active Deck Content
    // =========================================================================
    let deck_y = capsule_y + capsule_h + gap;
    let deck_h = (fh - deck_y - m).max(160.0);

    match app.ui.active_tab {
        Tab::Studio => {
            // A. Dual Sliders Row
            let sliders_h = 78.0 * s;
            let card_w = (ws_w - gap) * 0.5;
            let c1 = RectF::new(ws_x, deck_y, card_w, sliders_h);
            let c2 = RectF::new(ws_x + card_w + gap, deck_y, card_w, sliders_h);

            // Left: Typo & Mistake Rate
            canvas.card(c1, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);
            canvas.draw_text("Typo & Mistake Rate", RectF::new(c1.x + 16.0 * s, c1.y + 10.0 * s, c1.w - 90.0 * s, 20.0 * s), fonts.heading, COLOR_INK, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let b1 = RectF::new(c1.x + c1.w - 66.0 * s, c1.y + 11.0 * s, 50.0 * s, 20.0 * s);
            canvas.card(b1, 4.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
            canvas.draw_text(&format!("{:.1}%", app.ui.mistake_val as f32 / 10.0), b1, fonts.mono_sm, COLOR_INK, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            app.slider_mistake_rect = RectF::new(c1.x + 14.0 * s, c1.y + 33.0 * s, c1.w - 28.0 * s, 20.0 * s);
            draw_slider(&mut canvas, app.slider_mistake_rect, app.ui.mistake_val, 0, 50, hovered == Some(HitId::SliderMistake) || app.dragging == Some(HitId::SliderMistake), s);
            app.hitboxes.push(HitBox { id: HitId::SliderMistake, rect: app.slider_mistake_rect, clickable: true });
            canvas.draw_text("0.0% (Flawless)", RectF::new(c1.x + 16.0 * s, c1.y + 54.0 * s, 120.0 * s, 14.0 * s), fonts.small, COLOR_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            canvas.draw_text("5.0% (Natural Typos)", RectF::new(c1.x + c1.w - 136.0 * s, c1.y + 54.0 * s, 120.0 * s, 14.0 * s), fonts.small, COLOR_MUTED, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

            // Right: Safety Focus Countdown
            canvas.card(c2, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);
            canvas.draw_text("Safety Focus Countdown", RectF::new(c2.x + 16.0 * s, c2.y + 10.0 * s, c2.w - 90.0 * s, 20.0 * s), fonts.heading, COLOR_INK, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            let b2 = RectF::new(c2.x + c2.w - 66.0 * s, c2.y + 11.0 * s, 50.0 * s, 20.0 * s);
            canvas.card(b2, 4.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
            canvas.draw_text(&format!("{:.1}s", app.ui.safety_val as f32 / 10.0), b2, fonts.mono_sm, COLOR_INK, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            app.slider_safety_rect = RectF::new(c2.x + 14.0 * s, c2.y + 33.0 * s, c2.w - 28.0 * s, 20.0 * s);
            draw_slider(&mut canvas, app.slider_safety_rect, app.ui.safety_val, 10, 80, hovered == Some(HitId::SliderSafety) || app.dragging == Some(HitId::SliderSafety), s);
            app.hitboxes.push(HitBox { id: HitId::SliderSafety, rect: app.slider_safety_rect, clickable: true });
            canvas.draw_text("1.0s (Fast Switch)", RectF::new(c2.x + 16.0 * s, c2.y + 54.0 * s, 120.0 * s, 14.0 * s), fonts.small, COLOR_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            canvas.draw_text("8.0s (Relaxed)", RectF::new(c2.x + c2.w - 136.0 * s, c2.y + 54.0 * s, 120.0 * s, 14.0 * s), fonts.small, COLOR_MUTED, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);

            // B. Live Code Buffer Card
            let stealth_h = 154.0 * s;
            let buf_y = deck_y + sliders_h + gap;
            let buf_h = (deck_h - sliders_h - stealth_h - gap * 2.0).max(100.0);
            let buf_card = RectF::new(ws_x, buf_y, ws_w, buf_h);
            canvas.card(buf_card, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);
            canvas.fill_circle(buf_card.x + 20.0 * s, buf_card.y + 22.0 * s, 3.0 * s, COLOR_WARNING);
            canvas.draw_text(
                "Live Code Buffer & Non-Destructive Inspection",
                RectF::new(buf_card.x + 30.0 * s, buf_card.y + 10.0 * s, buf_card.w - 260.0 * s, 24.0 * s),
                fonts.heading,
                COLOR_INK,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            let ls_r = RectF::new(buf_card.x + buf_card.w - 142.0 * s, buf_card.y + 9.0 * s, 126.0 * s, 26.0 * s);
            draw_pill_btn(&mut canvas, ls_r, "Load Sample Code", fonts.body, true, hovered == Some(HitId::BtnLoadSample), s);
            app.hitboxes.push(HitBox { id: HitId::BtnLoadSample, rect: ls_r, clickable: true });

            let rf_r = RectF::new(ls_r.x - 76.0 * s, buf_card.y + 9.0 * s, 68.0 * s, 26.0 * s);
            draw_pill_btn(&mut canvas, rf_r, "Refresh", fonts.body, false, hovered == Some(HitId::BtnRefresh), s);
            app.hitboxes.push(HitBox { id: HitId::BtnRefresh, rect: rf_r, clickable: true });

            // Recessed border around native EDIT control
            let ed_r = RectF::new(buf_card.x + 16.0 * s, buf_card.y + 42.0 * s, (buf_card.w - 32.0 * s).max(80.0), (buf_card.h - 68.0 * s).max(40.0));
            app.editor_rect = ed_r;
            let frame_r = RectF::new(ed_r.x - 1.0 * s, ed_r.y - 1.0 * s, ed_r.w + 2.0 * s, ed_r.h + 2.0 * s);
            canvas.card(frame_r, 4.0 * s, COLOR_INK, COLOR_DETAIL, 1.0 * s);

            let meta_col = if app.ui.code_has_content { COLOR_INK } else { COLOR_MUTED };
            canvas.draw_text(
                &app.ui.code_meta,
                RectF::new(buf_card.x + 16.0 * s, buf_card.y + buf_card.h - 22.0 * s, buf_card.w - 32.0 * s, 16.0 * s),
                fonts.mono_sm,
                meta_col,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            // C. Stealth Matrix Card (2x2 Grid)
            let st_y = buf_y + buf_h + gap;
            let st_card = RectF::new(ws_x, st_y, ws_w, stealth_h);
            canvas.card(st_card, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);
            canvas.fill_circle(st_card.x + 20.0 * s, st_card.y + 20.0 * s, 3.0 * s, COLOR_WARNING);
            canvas.draw_text(
                "Anti-Detection & Algorithmic Stealth Matrix",
                RectF::new(st_card.x + 30.0 * s, st_card.y + 9.0 * s, st_card.w - 50.0 * s, 22.0 * s),
                fonts.heading,
                COLOR_INK,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            let grid_gap = 8.0 * s;
            let cell_w = (st_card.w - 32.0 * s - grid_gap) * 0.5;
            let cell_h = 52.0 * s;
            let features = [
                ("Simulated Cursor Wandering", "Subtle mouse drift with cubic easing defeats gaze & mouse anomaly sensors", app.ui.cursor_wander, HitId::SwCursorWander, 0, 0),
                ("Complexity Cadence Throttler", "Throttles to 35-50 WPM on nested DP & bitwise logic; fast on boilerplate", app.ui.complexity_throttler, HitId::SwComplexity, 0, 1),
                ("Incremental Code Construction", "Outlines signature stub first, then navigates back inside function", app.ui.incremental_mode, HitId::SwIncremental, 1, 0),
                ("Selection & Refactoring Simulation", "Simulates Shift+Left selection & backspace replacement of variable", app.ui.refactor_sim, HitId::SwRefactor, 1, 1),
            ];
            for (title, desc, checked, hid, r_i, c_i) in features {
                let cx = st_card.x + 16.0 * s + c_i as f32 * (cell_w + grid_gap);
                let cy = st_card.y + 36.0 * s + r_i as f32 * (cell_h + grid_gap);
                let cell = RectF::new(cx, cy, cell_w, cell_h);
                canvas.card(cell, 6.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);

                let ib = RectF::new(cx + 10.0 * s, cy + (cell_h - 24.0 * s) * 0.5, 24.0 * s, 24.0 * s);
                canvas.fill_round_rect(ib, 4.0 * s, COLOR_INK);
                canvas.draw_text("•", ib, fonts.body, COLOR_SURFACE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

                let sw_r = RectF::new(cx + cell_w - 46.0 * s, cy + (cell_h - 20.0 * s) * 0.5, 36.0 * s, 20.0 * s);
                let tx = ib.x + ib.w + 8.0 * s;
                let tw = (sw_r.x - tx - 8.0 * s).max(40.0);
                canvas.draw_text(title, RectF::new(tx, cy + 6.0 * s, tw, 16.0 * s), fonts.body_semi, COLOR_INK, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS);
                canvas.draw_text(desc, RectF::new(tx, cy + 22.0 * s, tw, 24.0 * s), fonts.small, COLOR_MUTED, DT_LEFT | DT_WORDBREAK);

                draw_switch(&mut canvas, sw_r, checked, s);
                app.hitboxes.push(HitBox { id: hid, rect: sw_r, clickable: true });
            }
        }
        Tab::Speed => {
            // A. Hero AI Mode Card (1000 WPM)
            let ai_card = RectF::new(ws_x, deck_y, ws_w, 86.0 * s);
            canvas.card(ai_card, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);
            canvas.draw_text(
                "AI Mode (1000 WPM)",
                RectF::new(ai_card.x + 16.0 * s, ai_card.y + 14.0 * s, 170.0 * s, 24.0 * s),
                fonts.heading,
                COLOR_INK,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let ai_badge = RectF::new(ai_card.x + 178.0 * s, ai_card.y + 16.0 * s, 128.0 * s, 20.0 * s);
            if app.ui.ai_mode {
                canvas.fill_round_rect(ai_badge, 4.0 * s, COLOR_INK);
                canvas.draw_text("ACTIVE · 1000 WPM", ai_badge, fonts.mono_bold, COLOR_SURFACE, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            } else {
                canvas.card(ai_badge, 4.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
                canvas.draw_text("STANDBY", ai_badge, fonts.mono_sm, COLOR_MUTED, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }

            let sw_ai = RectF::new(ai_card.x + ai_card.w - 52.0 * s, ai_card.y + 16.0 * s, 36.0 * s, 20.0 * s);
            canvas.draw_text("AI", RectF::new(sw_ai.x - 24.0 * s, ai_card.y + 14.0 * s, 20.0 * s, 24.0 * s), fonts.mono_bold, COLOR_INK, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
            draw_switch(&mut canvas, sw_ai, app.ui.ai_mode, s);
            app.hitboxes.push(HitBox { id: HitId::SwAi, rect: sw_ai, clickable: true });

            let btn_1000 = RectF::new(sw_ai.x - 168.0 * s, ai_card.y + 12.0 * s, 134.0 * s, 28.0 * s);
            draw_pill_btn(&mut canvas, btn_1000, "Engage 1000 WPM", fonts.body, true, hovered == Some(HitId::BtnEngage1000), s);
            app.hitboxes.push(HitBox { id: HitId::BtnEngage1000, rect: btn_1000, clickable: true });

            canvas.draw_text(
                "Overclocks typing velocity to 1000 WPM (~12ms cadence) with 0% error rate, zero jitter, and eliminated cognitive pauses for flawless machine-speed code generation.",
                RectF::new(ai_card.x + 16.0 * s, ai_card.y + 46.0 * s, ai_card.w - 32.0 * s, 32.0 * s),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_WORDBREAK,
            );

            // B. Hero Inhuman Mode Card (360 WPM)
            let inh_card = RectF::new(ws_x, ai_card.y + ai_card.h + gap, ws_w, 86.0 * s);
            canvas.card(inh_card, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);
            canvas.draw_text(
                "Inhuman Mode (360 WPM)",
                RectF::new(inh_card.x + 16.0 * s, inh_card.y + 14.0 * s, 190.0 * s, 24.0 * s),
                fonts.heading,
                COLOR_INK,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            let inh_badge = RectF::new(inh_card.x + 206.0 * s, inh_card.y + 16.0 * s, 124.0 * s, 20.0 * s);
            if app.ui.inhuman_mode {
                canvas.fill_round_rect(inh_badge, 4.0 * s, COLOR_WARNING);
                canvas.draw_text("ACTIVE · 360 WPM", inh_badge, fonts.mono_bold, COLOR_INK, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            } else {
                canvas.card(inh_badge, 4.0 * s, COLOR_BG, COLOR_BORDER, 1.0 * s);
                canvas.draw_text("STANDBY", inh_badge, fonts.mono_sm, COLOR_MUTED, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            }

            let sw_inh = RectF::new(inh_card.x + inh_card.w - 52.0 * s, inh_card.y + 16.0 * s, 36.0 * s, 20.0 * s);
            draw_switch(&mut canvas, sw_inh, app.ui.inhuman_mode, s);
            app.hitboxes.push(HitBox { id: HitId::SwInhuman, rect: sw_inh, clickable: true });

            let btn_360 = RectF::new(sw_inh.x - 142.0 * s, inh_card.y + 12.0 * s, 130.0 * s, 28.0 * s);
            draw_pill_btn(&mut canvas, btn_360, "Engage 360 WPM", fonts.body, true, hovered == Some(HitId::BtnEngage360), s);
            app.hitboxes.push(HitBox { id: HitId::BtnEngage360, rect: btn_360, clickable: true });

            canvas.draw_text(
                "Overclocks typing velocity to 360 WPM (~33.3ms inter-keystroke cadence) with adaptive 12ms micro-dwell dynamics to bypass OS queue choke and blast through speed tests.",
                RectF::new(inh_card.x + 16.0 * s, inh_card.y + 46.0 * s, inh_card.w - 32.0 * s, 32.0 * s),
                fonts.small,
                COLOR_MUTED,
                DT_LEFT | DT_WORDBREAK,
            );

            // C. Typing Velocity Fader Card
            let fad_card = RectF::new(ws_x, inh_card.y + inh_card.h + gap, ws_w, 92.0 * s);
            canvas.card(fad_card, 8.0 * s, COLOR_SURFACE, COLOR_BORDER, 1.0 * s);
            canvas.draw_text(
                "Typing Velocity",
                RectF::new(fad_card.x + 16.0 * s, fad_card.y + 14.0 * s, 200.0 * s, 22.0 * s),
                fonts.heading,
                COLOR_INK,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );

            let (badge_txt, badge_bg, badge_fg, badge_font) = if app.ui.ai_mode {
                (format!("⚡ {} WPM (AI Mode)", app.ui.wpm_val), COLOR_INK, COLOR_SURFACE, fonts.mono_bold)
            } else if app.ui.inhuman_mode {
                (format!("⚡ {} WPM (Inhuman)", app.ui.wpm_val), COLOR_WARNING, COLOR_INK, fonts.mono_bold)
            } else {
                (format!("{} WPM", app.ui.wpm_val), COLOR_BG, COLOR_INK, fonts.mono_sm)
            };
            let wb = RectF::new(fad_card.x + fad_card.w - 190.0 * s, fad_card.y + 14.0 * s, 174.0 * s, 22.0 * s);
            if app.ui.ai_mode || app.ui.inhuman_mode {
                canvas.fill_round_rect(wb, 4.0 * s, badge_bg);
            } else {
                canvas.card(wb, 4.0 * s, badge_bg, COLOR_BORDER, 1.0 * s);
            }
            canvas.draw_text(&badge_txt, wb, badge_font, badge_fg, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

            app.slider_wpm_rect = RectF::new(fad_card.x + 14.0 * s, fad_card.y + 42.0 * s, fad_card.w - 28.0 * s, 20.0 * s);
            draw_slider(
                &mut canvas,
                app.slider_wpm_rect,
                app.ui.wpm_val,
                30,
                1000,
                hovered == Some(HitId::SliderWpm) || app.dragging == Some(HitId::SliderWpm),
                s,
            );
            app.hitboxes.push(HitBox { id: HitId::SliderWpm, rect: app.slider_wpm_rect, clickable: true });

            let ly = fad_card.y + 64.0 * s;
            let track_x = fad_card.x + 21.0 * s;
            let track_w = (fad_card.w - 42.0 * s).max(100.0);
            let tick_x = |wpm: f32| -> f32 {
                track_x + ((wpm - 30.0) / (1000.0 - 30.0)).clamp(0.0, 1.0) * track_w
            };
            canvas.draw_text("30 (Relaxed)", RectF::new(fad_card.x + 16.0 * s, ly, 95.0 * s, 16.0 * s), fonts.small, COLOR_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            canvas.draw_text("80 (Human)", RectF::new((tick_x(80.0) - 10.0 * s).max(fad_card.x + 110.0 * s), ly, 90.0 * s, 16.0 * s), fonts.small, COLOR_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            canvas.draw_text("180 (Extreme)", RectF::new((tick_x(180.0) - 10.0 * s).max(fad_card.x + 205.0 * s), ly, 98.0 * s, 16.0 * s), fonts.small, COLOR_MUTED, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
            canvas.draw_text("360 (Inhuman)", RectF::new(tick_x(360.0) - 45.0 * s, ly, 105.0 * s, 16.0 * s), fonts.small, COLOR_MUTED, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
            canvas.draw_text("1000 WPM (AI)", RectF::new(fad_card.x + fad_card.w - 130.0 * s, ly, 114.0 * s, 16.0 * s), fonts.body_semi, COLOR_INK, DT_RIGHT | DT_VCENTER | DT_SINGLELINE);
        }
    }

    canvas.present(target_hdc);
    app.canvas = Some(canvas);
}

fn hit_test(app: &AppState, px: f32, py: f32) -> Option<HitId> {
    for hb in app.hitboxes.iter().rev() {
        if hb.clickable && hb.rect.contains(px, py) {
            return Some(hb.id);
        }
    }
    None
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: UINT, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_GETMINMAXINFO => {
            let mmi = &mut *(lparam as *mut MINMAXINFO);
            let scale = with_app(|a| a.scale).unwrap_or(1.0);
            mmi.ptMinTrackSize.x = (980.0 * scale) as i32;
            mmi.ptMinTrackSize.y = (540.0 * scale) as i32;
            0
        }
        WM_SIZE => {
            let w = (lparam & 0xFFFF) as u16 as i32;
            let h = ((lparam >> 16) & 0xFFFF) as u16 as i32;
            with_app(|app| {
                app.width = w;
                app.height = h;
                compute_layout_only(app);
                position_editor(app);
            });
            invalidate(hwnd);
            0
        }
        WM_PAINT => {
            let mut ps = mem::zeroed::<PAINTSTRUCT>();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_app(|app| {
                paint_app(app, hdc);
            });
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as *mut c_void;
            if let Some(brush) = with_app(|app| {
                win32::SetTextColor(hdc, COLOR_SURFACE.to_colorref());
                win32::SetBkColor(hdc, COLOR_INK.to_colorref());
                app.editor_brush
            }) {
                return brush as LRESULT;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = wparam & 0xFFFF;
            let code = ((wparam >> 16) & 0xFFFF) as u16;
            if id == ID_EDITOR && code == EN_CHANGE && !SUPPRESS_EDITOR_CHANGE.load(Ordering::SeqCst) {
                with_app(|app| {
                    if !app.suppress_editor_change {
                        let txt = get_editor_text(app.editor_hwnd);
                        update_code_stats(app, &txt);
                        invalidate(hwnd);
                    }
                });
            }
            0
        }
        WM_SETCURSOR => {
            let is_pointer = with_app(|app| app.hovered.is_some() || app.dragging.is_some()).unwrap_or(false);
            let low = (lparam & 0xFFFF) as u16;
            if low == 1 && is_pointer {
                SetCursor(LoadCursorW(ptr::null_mut(), IDC_HAND as *const u16));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let x = (lparam & 0xFFFF) as u16 as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as f32;
            with_app(|app| {
                if let Some(drag_id) = app.dragging {
                    apply_slider_at(app, drag_id, x);
                    return;
                }
                let hit = hit_test(app, x, y);
                if hit != app.hovered {
                    app.hovered = hit;
                    let cur = if hit.is_some() { IDC_HAND } else { IDC_ARROW };
                    SetCursor(LoadCursorW(ptr::null_mut(), cur as *const u16));
                    invalidate(hwnd);
                }
            });
            0
        }
        WM_LBUTTONDOWN => {
            let x = (lparam & 0xFFFF) as u16 as i16 as f32;
            let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as f32;
            SetFocus(hwnd);
            with_app(|app| {
                if let Some(hit) = hit_test(app, x, y) {
                    if matches!(hit, HitId::SliderMistake | HitId::SliderSafety | HitId::SliderWpm) {
                        app.dragging = Some(hit);
                        SetCapture(hwnd);
                        apply_slider_at(app, hit, x);
                    } else {
                        handle_click(app, hit);
                    }
                }
            });
            0
        }
        WM_LBUTTONUP => {
            with_app(|app| {
                if app.dragging.is_some() {
                    app.dragging = None;
                    ReleaseCapture();
                    invalidate(hwnd);
                }
            });
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE as usize {
                with_app(trigger_abort);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) != 0 {
                with_app(|app| sync_clipboard(app, false));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLIPBOARDUPDATE => {
            with_app(|app| sync_clipboard(app, false));
            0
        }
        WM_TIMER => {
            match wparam {
                TIMER_CLIPBOARD => {
                    with_app(|app| sync_clipboard(app, false));
                }
                TIMER_TARGET => {
                    with_app(|app| {
                        let st = app.engine.state();
                        if matches!(st, EngineState::Idle | EngineState::Completed | EngineState::Stopped) {
                            let info = win32::get_foreground_window_info();
                            let low = info.process_name.to_ascii_lowercase();
                            if !info.process_name.is_empty() && !low.contains("typo") && !low.contains("python") && low != "unknown" {
                                let short: String = info.process_name.chars().take(16).collect();
                                let new_txt = format!("● Target: {}", short);
                                if app.ui.target_text != new_txt {
                                    app.ui.target_text = new_txt;
                                    invalidate(hwnd);
                                }
                            }
                        }
                    });
                }
                TIMER_RESET_IDLE => {
                    KillTimer(hwnd, TIMER_RESET_IDLE);
                    with_app(|app| {
                        app.engine.set_idle_if_finished();
                        if app.engine.state() == EngineState::Idle {
                            app.ui.target_text = "● Target: Standby".to_string();
                            invalidate(hwnd);
                        }
                    });
                }
                _ => {}
            }
            0
        }
        WM_APP_HOTKEY => {
            with_app(trigger_execution);
            0
        }
        WM_APP_ABORT => {
            with_app(trigger_abort);
            0
        }
        WM_APP_COUNTDOWN => {
            with_app(|app| {
                let left = wparam as f32 / 10.0;
                app.ui.target_text = if left > 0.0 {
                    format!("⏳ Armed: {:.1}s", left)
                } else {
                    "⚡ Typing...".to_string()
                };
                invalidate(hwnd);
            });
            0
        }
        WM_APP_STATE => {
            with_app(|app| {
                let state = match wparam {
                    x if x == EngineState::Idle as usize => EngineState::Idle,
                    x if x == EngineState::Countdown as usize => EngineState::Countdown,
                    x if x == EngineState::Typing as usize => EngineState::Typing,
                    x if x == EngineState::Paused as usize => EngineState::Paused,
                    x if x == EngineState::Stopped as usize => EngineState::Stopped,
                    _ => EngineState::Completed,
                };
                match state {
                    EngineState::Idle => app.ui.target_text = "● Target: Standby".to_string(),
                    EngineState::Countdown => app.ui.target_text = format!("⏳ Switch: {:.1}s", app.ui.safety_val as f32 / 10.0),
                    EngineState::Typing => app.ui.target_text = "⚡ Typing...".to_string(),
                    EngineState::Paused => app.ui.target_text = "⏸ Paused".to_string(),
                    EngineState::Stopped => {
                        app.ui.target_text = "🛑 Stopped".to_string();
                        SetTimer(hwnd, TIMER_RESET_IDLE, 1500, ptr::null());
                    }
                    EngineState::Completed => {
                        app.ui.target_text = "✔ Done (100%)".to_string();
                        SetTimer(hwnd, TIMER_RESET_IDLE, 2500, ptr::null());
                    }
                }
                invalidate(hwnd);
            });
            0
        }
        WM_APP_ERROR => {
            with_app(|app| {
                app.ui.target_text = "❌ Clipboard empty".to_string();
                invalidate(hwnd);
            });
            0
        }
        WM_CLOSE => {
            RemoveClipboardFormatListener(hwnd);
            KillTimer(hwnd, TIMER_CLIPBOARD);
            KillTimer(hwnd, TIMER_TARGET);
            KillTimer(hwnd, TIMER_RESET_IDLE);
            with_app(|app| {
                app.engine.stop();
                if let Some(mut hk) = app.hotkey_mgr.take() {
                    hk.stop();
                }
                app.canvas = None;
                app.fonts.destroy();
                if !app.editor_brush.is_null() {
                    DeleteObject(app.editor_brush);
                    app.editor_brush = ptr::null_mut();
                }
            });
            win32::DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run() -> i32 {
    win32::enable_dpi_awareness();

    unsafe {
        let hinstance = GetModuleHandleW(ptr::null());
        let class_name = to_wide_null("TypoNativeStudioClass");
        let title = to_wide_null("TYPO — Precision Studio");

        let wc = WNDCLASSEXW {
            cbSize: mem::size_of::<WNDCLASSEXW>() as UINT,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW as *const u16),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let scr_w = GetSystemMetrics(SM_CXSCREEN);
        let scr_h = GetSystemMetrics(SM_CYSCREEN);
        let init_w = 1024;
        let init_h = 560;
        let x = ((scr_w - init_w) / 2).max(0);
        let y = ((scr_h - init_h) / 2).max(0);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_MAXIMIZE,
            x,
            y,
            init_w,
            init_h,
            ptr::null_mut(),
            ptr::null_mut(),
            hinstance,
            ptr::null_mut(),
        );
        if hwnd.is_null() {
            return 1;
        }

        win32::setup_dwm_window(hwnd);

        let dpi = win32::GetDpiForWindow(hwnd).max(96);
        let scale = dpi as f32 / 96.0;
        let fonts = Fonts::create(dpi);

        let edit_class = to_wide_null("EDIT");
        let edit_init = to_wide_null(EMPTY_PLACEHOLDER);
        let editor_hwnd = CreateWindowExW(
            0,
            edit_class.as_ptr(),
            edit_init.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_VSCROLL | ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN,
            0,
            0,
            100,
            100,
            hwnd,
            ID_EDITOR as win32::HMENU,
            hinstance,
            ptr::null_mut(),
        );
        SendMessageW(editor_hwnd, WM_SETFONT, fonts.mono as WPARAM, 1);
        let pad_px = (10.0 * scale) as usize;
        SendMessageW(editor_hwnd, EM_SETMARGINS, EC_LEFTMARGIN | EC_RIGHTMARGIN, (pad_px | (pad_px << 16)) as LPARAM);

        let editor_brush = CreateSolidBrush(COLOR_INK.to_colorref());

        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc);

        let hwnd_usize = hwnd as usize;
        let mut hk = GlobalHotKeyManager::new(
            move || {
                PostMessageW(hwnd_usize as HWND, WM_APP_HOTKEY, 0, 0);
            },
            move || {
                PostMessageW(hwnd_usize as HWND, WM_APP_ABORT, 0, 0);
            },
        );
        hk.start();

        let state = AppState {
            hwnd,
            editor_hwnd,
            editor_brush,
            canvas: None,
            fonts,
            scale,
            width: rc.right - rc.left,
            height: rc.bottom - rc.top,
            ui: UiState::default(),
            engine: TypingEngine::new(),
            hotkey_mgr: Some(hk),
            last_clip_seq: clipboard::get_clipboard_sequence_number(),
            last_clip_text: String::new(),
            hovered: None,
            dragging: None,
            hitboxes: Vec::with_capacity(24),
            slider_mistake_rect: RectF::default(),
            slider_safety_rect: RectF::default(),
            slider_wpm_rect: RectF::default(),
            editor_rect: RectF::default(),
            suppress_editor_change: false,
        };

        APP.with(|cell| {
            *cell.borrow_mut() = Some(state);
        });

        with_app(|app| {
            compute_layout_only(app);
            position_editor(app);
            sync_clipboard(app, true);
        });

        AddClipboardFormatListener(hwnd);
        SetTimer(hwnd, TIMER_CLIPBOARD, 400, ptr::null());
        SetTimer(hwnd, TIMER_TARGET, 800, ptr::null());

        ShowWindow(hwnd, SW_SHOWMAXIMIZED);
        UpdateWindow(hwnd);

        let mut msg = mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            // Support Ctrl+A inside native multiline EDIT control
            if msg.message == WM_KEYDOWN && msg.wParam == VK_A as usize && msg.hwnd == editor_hwnd {
                if (GetKeyState(VK_CONTROL as INT) as u16 & 0x8000) != 0 {
                    SendMessageW(editor_hwnd, EM_SETSEL, 0, -1);
                    continue;
                }
            }
            // Allow Esc from anywhere inside the window
            if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
                with_app(trigger_abort);
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        APP.with(|cell| {
            *cell.borrow_mut() = None;
        });
        msg.wParam as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_deck_ai_and_inhuman_mutual_exclusivity() {
        let mut ui = UiState::default();
        assert!(!ui.ai_mode);
        assert!(!ui.inhuman_mode);
        assert_eq!(ui.wpm_val, 80);

        ui.engage_1000_wpm();
        assert!(ui.ai_mode);
        assert!(!ui.inhuman_mode);
        assert_eq!(ui.wpm_val, 1000);

        ui.engage_360_wpm();
        assert!(ui.inhuman_mode);
        assert!(!ui.ai_mode);
        assert_eq!(ui.wpm_val, 360);

        ui.set_ai_toggled(true);
        assert!(ui.ai_mode);
        assert!(!ui.inhuman_mode);
        assert_eq!(ui.wpm_val, 1000);

        ui.set_ai_toggled(false);
        assert!(!ui.ai_mode);
        assert_eq!(ui.wpm_val, 80);

        ui.set_wpm_slider(900);
        assert!(ui.ai_mode);
        assert!(!ui.inhuman_mode);

        ui.set_wpm_slider(500);
        assert!(!ui.ai_mode);
        assert!(ui.inhuman_mode);

        ui.set_wpm_slider(120);
        assert!(!ui.ai_mode);
        assert!(!ui.inhuman_mode);
    }
}
