//! TYPO Typing Engine & Automation Orchestrator (1:1 parity with typo/typing_engine.py).
//! Includes Smart Auto-Indent, Bracket Neutralizer, Electric Dedent Sync,
//! Biometric Dwell Time, Gaussian Jitter, QWERTY Mistake Injection,
//! Complexity Cadence Throttler, Incremental Code Construction,
//! Selection & Refactoring Simulation, Inhuman Mode (360 WPM),
//! and AI Mode (1000 WPM, 0% errors, 12ms flat cadence, 3ms dwell).

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::rng::Rng;
use crate::win32::{
    self, HighResTimerGuard, WindowInfo, VK_BACK, VK_DELETE, VK_DOWN, VK_RETURN, VK_TAB, VK_UP,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineState {
    Idle,
    Countdown,
    Typing,
    Paused,
    Stopped,
    Completed,
}

#[derive(Clone, Debug)]
pub enum EngineEvent {
    StateChanged(EngineState, String),
    Countdown(f64),
    Error,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    LineStart(f64),
    Enter,
    Tab(usize),
    Backspace(usize),
    DeleteAutoClose,
    NavUp(usize),
    NavDown(usize),
    RefactorSim(String, String),
    Char(char),
}

#[derive(Clone, Debug)]
pub struct EngineConfig {
    pub wpm: f64,
    pub variance: f64,
    pub safety_delay: f64,
    pub code_editor_mode: bool,
    pub smart_auto_indent: bool,
    pub neutralize_auto_closing_brackets: bool,
    pub auto_pause_on_focus_loss: bool,
    pub burst_digraphs: bool,
    pub biometric_dynamics_enabled: bool,
    pub base_dwell_ms: f64,
    pub dwell_variance: f64,
    pub mistake_injection_enabled: bool,
    pub mistake_rate: f64,
    pub cursor_wandering_enabled: bool,
    pub incremental_construction_mode: bool,
    pub complexity_throttler_enabled: bool,
    pub refactoring_simulation_enabled: bool,
    pub refactoring_rate: f64,
    pub inhuman_mode: bool,
    pub ai_mode: bool,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            wpm: 80.0,
            variance: 0.25,
            safety_delay: 3.0,
            code_editor_mode: true,
            smart_auto_indent: true,
            neutralize_auto_closing_brackets: true,
            auto_pause_on_focus_loss: true,
            burst_digraphs: true,
            biometric_dynamics_enabled: true,
            base_dwell_ms: 55.0,
            dwell_variance: 0.20,
            mistake_injection_enabled: true,
            mistake_rate: 0.015,
            cursor_wandering_enabled: true,
            incremental_construction_mode: false,
            complexity_throttler_enabled: true,
            refactoring_simulation_enabled: true,
            refactoring_rate: 0.02,
            inhuman_mode: false,
            ai_mode: false,
        }
    }
}

pub fn qwerty_neighbors(c: char) -> &'static [char] {
    match c.to_ascii_lowercase() {
        'a' => &['q', 'w', 's', 'z'],
        'b' => &['v', 'g', 'h', 'n'],
        'c' => &['x', 'd', 'f', 'v'],
        'd' => &['s', 'e', 'r', 'f', 'c', 'x'],
        'e' => &['w', 's', 'd', 'r', '3', '4'],
        'f' => &['d', 'r', 't', 'g', 'v', 'c'],
        'g' => &['f', 't', 'y', 'h', 'b', 'v'],
        'h' => &['g', 'y', 'u', 'j', 'n', 'b'],
        'i' => &['u', 'j', 'k', 'o', '8', '9'],
        'j' => &['h', 'u', 'i', 'k', 'm', 'n'],
        'k' => &['j', 'i', 'o', 'l', 'm'],
        'l' => &['k', 'o', 'p', ';'],
        'm' => &['n', 'j', 'k'],
        'n' => &['b', 'h', 'j', 'm'],
        'o' => &['i', 'k', 'l', 'p', '9', '0'],
        'p' => &['o', 'l', '[', '-'],
        'q' => &['1', '2', 'w', 'a'],
        'r' => &['e', 'd', 'f', 't', '4', '5'],
        's' => &['a', 'w', 'e', 'd', 'x', 'z'],
        't' => &['r', 'f', 'g', 'y', '5', '6'],
        'u' => &['y', 'h', 'j', 'i', '7', '8'],
        'v' => &['c', 'f', 'g', 'b'],
        'w' => &['q', 'a', 's', 'e', '2', '3'],
        'x' => &['z', 's', 'd', 'c'],
        'y' => &['t', 'g', 'h', 'u', '6', '7'],
        'z' => &['a', 's', 'x'],
        '0' => &['9', '-', 'o', 'p'],
        '1' => &['2', 'q'],
        '2' => &['1', '3', 'q', 'w'],
        '3' => &['2', '4', 'w', 'e'],
        '4' => &['3', '5', 'e', 'r'],
        '5' => &['4', '6', 'r', 't'],
        '6' => &['5', '7', 't', 'y'],
        '7' => &['6', '8', 'y', 'u'],
        '8' => &['7', '9', 'u', 'i'],
        '9' => &['8', '0', 'i', 'o'],
        _ => &[],
    }
}

fn refactor_candidate(word: &str) -> Option<&'static str> {
    match word {
        "ans" => Some("res"),
        "res" => Some("ans"),
        "total" => Some("ans"),
        "curr" => Some("temp"),
        "temp" => Some("curr"),
        "count" => Some("cnt"),
        "cnt" => Some("count"),
        "nums" => Some("arr"),
        "result" => Some("ret"),
        "diff" => Some("delta"),
        "val" => Some("target"),
        _ => None,
    }
}

/// Evaluates algorithmic & cognitive complexity of a single line (Feature 17).
/// Returns coefficient clamped to [0.5, 2.8].
pub fn calculate_line_complexity(line: &str) -> f64 {
    let stripped = line.trim();
    if stripped.is_empty() {
        return 0.5;
    }

    const BOILERPLATE_PREFIXES: &[&str] = &[
        "#", "//", "/*", "*", "import ", "from ", "#include", "package ", "using ",
    ];
    if BOILERPLATE_PREFIXES.iter().any(|p| stripped.starts_with(p)) {
        return 0.55;
    }

    const SIMPLE_LINES: &[&str] = &[
        "}", "};", "]", ")", "):", "pass", "return 0;", "return 0", "return false;", "return true;",
    ];
    if SIMPLE_LINES.contains(&stripped) {
        return 0.50;
    }

    let mut score = 1.0f64;

    let leading_spaces = line.len() - line.trim_start_matches(' ').len();
    let indent_depth = leading_spaces / 4;
    score += (indent_depth as f64 * 0.15).min(0.6);

    const ALGORITHMIC_TOKENS: &[&str] = &[
        "dp[", "memo[", "dfs(", "bfs(", "solve(", "recurse(", "binary_search",
        "matrix[", "grid[", "curr", "prev", "next", "parent", "adj[", "heap",
        "priority_queue", "lower_bound", "upper_bound", "max(", "min(",
        "Math.max", "Math.min", "std::max", "std::min", "modulo", "MOD", "1e9",
    ];
    for tok in ALGORITHMIC_TOKENS {
        if stripped.contains(tok) {
            score += 0.35;
        }
    }

    const BITWISE_TOKENS: &[&str] = &["<<", ">>", "^", " & ", " | ", "~", "?", ":"];
    for op in BITWISE_TOKENS {
        if stripped.contains(op) {
            score += 0.25;
        }
    }

    let bracket_pairs = stripped.bytes().filter(|&b| b == b'[' || b == b'(').count();
    if bracket_pairs >= 4 {
        score += 0.40;
    } else if bracket_pairs >= 2 {
        score += 0.20;
    }

    if (stripped.contains(" if ") && stripped.contains(" else "))
        || (stripped.contains('?') && stripped.contains(':'))
    {
        score += 0.45;
    }

    score.clamp(0.5, 2.8)
}

/// Detects whether code uses 4-space, 2-space, or tab indentation.
pub fn detect_indent_unit(lines: &[&str]) -> usize {
    for line in lines {
        if line.starts_with("  ") && !line.starts_with("    ") {
            return 2;
        } else if line.starts_with('\t') {
            return 1;
        }
    }
    4
}

pub fn compile_incremental_actions(raw_text: &str) -> Option<Vec<Action>> {
    let normalized = raw_text.replace("\r\n", "\n").replace('\r', "\n");
    let trimmed = normalized.trim();
    let lines: Vec<&str> = trimmed.split('\n').collect();
    if lines.len() < 4 {
        return None;
    }

    let first = lines[0].trim();
    const FN_PREFIXES: &[&str] = &[
        "def ", "int ", "void ", "bool ", "string ", "vector<", "public ", "private ",
        "class ", "function ", "const ", "auto ", "double ", "long ",
    ];
    if !FN_PREFIXES.iter().any(|kw| first.starts_with(kw)) {
        return None;
    }

    let last = lines[lines.len() - 1].trim();
    let has_closing = matches!(last, "}" | "};" | "pass")
        || last.starts_with("return ")
        || lines[lines.len() - 2].contains("return ");
    if !has_closing {
        return None;
    }

    let header_line = lines[0];
    let body_lines = &lines[1..lines.len() - 1];
    let tail_line = lines[lines.len() - 1];
    let indent_unit = detect_indent_unit(&lines) as f64;

    let mut actions = Vec::with_capacity(raw_text.len() + lines.len() * 2);

    // 1. Type header
    actions.push(Action::LineStart(calculate_line_complexity(header_line)));
    for ch in header_line.chars() {
        actions.push(Action::Char(ch));
    }
    actions.push(Action::Enter);

    // 2. Type tail stub
    actions.push(Action::LineStart(calculate_line_complexity(tail_line)));
    let tail_stripped = tail_line.trim_start();
    let tail_indent = ((tail_line.len() - tail_stripped.len()) as f64 / indent_unit).round() as usize;
    if tail_indent > 0 {
        actions.push(Action::Tab(tail_indent));
    }
    for ch in tail_stripped.chars() {
        actions.push(Action::Char(ch));
    }

    // 3. Navigate back up into body cavity
    actions.push(Action::NavUp(1));
    actions.push(Action::Enter);

    // 4. Fill in body
    for (b_idx, bline) in body_lines.iter().enumerate() {
        if b_idx > 0 {
            actions.push(Action::Enter);
        }
        let bstripped = bline.trim_start();
        if bstripped.is_empty() {
            continue;
        }
        let b_indent = ((bline.len() - bstripped.len()) as f64 / indent_unit).round() as usize;
        if b_indent > 0 {
            actions.push(Action::Tab(b_indent));
        }
        actions.push(Action::LineStart(calculate_line_complexity(bline)));
        for ch in bstripped.chars() {
            actions.push(Action::Char(ch));
        }
    }

    // 5. Navigate down to end of function
    actions.push(Action::NavDown(1));
    Some(actions)
}

pub fn compile_typing_actions(cfg: &EngineConfig, raw_text: &str, rng: &mut Rng) -> Vec<Action> {
    if cfg.incremental_construction_mode {
        if let Some(inc) = compile_incremental_actions(raw_text) {
            return inc;
        }
    }

    let normalized = raw_text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    let indent_unit = detect_indent_unit(&lines) as f64;

    let mut actions = Vec::with_capacity(normalized.len() + lines.len() * 2);
    let mut editor_indent: isize = 0;
    let mut prev_opened_block = false;
    let mut refactor_injected = false;

    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            actions.push(Action::Enter);
        }

        let stripped = line.trim_start();
        if stripped.is_empty() {
            continue;
        }

        let line_complexity = calculate_line_complexity(line);
        actions.push(Action::LineStart(line_complexity));

        let indent_level: isize = if line.starts_with('\t') {
            (line.len() - line.trim_start_matches('\t').len()) as isize
        } else {
            let leading_spaces = line.len() - stripped.len();
            (leading_spaces as f64 / indent_unit).round() as isize
        };

        if cfg.smart_auto_indent {
            if i == 0 {
                if indent_level > 0 {
                    actions.push(Action::Tab(indent_level as usize));
                }
                editor_indent = indent_level;
            } else {
                let expected_indent = editor_indent + if prev_opened_block { 1 } else { 0 };
                let diff = indent_level - expected_indent;
                let is_closing_bracket = stripped.starts_with('}')
                    || stripped.starts_with(']')
                    || stripped.starts_with(')');

                if diff > 0 {
                    actions.push(Action::Tab(diff as usize));
                } else if diff < 0 {
                    let abs_diff = (-diff) as usize;
                    if is_closing_bracket && cfg.code_editor_mode {
                        let needed_bs = abs_diff.saturating_sub(1);
                        if needed_bs > 0 {
                            actions.push(Action::Backspace(needed_bs));
                        }
                    } else {
                        actions.push(Action::Backspace(abs_diff));
                    }
                }
                editor_indent = indent_level;
            }
        } else if indent_level > 0 {
            actions.push(Action::Tab(indent_level as usize));
        }

        let mut refactor_on_this_line = false;
        if cfg.refactoring_simulation_enabled && !refactor_injected && i > 0 {
            for raw_w in stripped.split_whitespace() {
                let w = raw_w.trim_matches(|c: char| "(),:;[]{}".contains(c));
                if let Some(draft_token) = refactor_candidate(w) {
                    if rng.next_f64() < (cfg.refactoring_rate * 3.5) {
                        if let Some(w_pos) = stripped.find(w) {
                            let before = &stripped[..w_pos];
                            let after = &stripped[w_pos + w.len()..];
                            for ch in before.chars() {
                                actions.push(Action::Char(ch));
                            }
                            actions.push(Action::RefactorSim(
                                draft_token.to_string(),
                                w.to_string(),
                            ));
                            for ch in after.chars() {
                                actions.push(Action::Char(ch));
                            }
                            refactor_injected = true;
                            refactor_on_this_line = true;
                            break;
                        }
                    }
                }
            }
        }

        if !refactor_on_this_line {
            for ch in stripped.chars() {
                actions.push(Action::Char(ch));
            }
        }

        let clean_end = stripped.trim_end();
        let code_part = clean_end
            .split("//")
            .next()
            .unwrap_or("")
            .split('#')
            .next()
            .unwrap_or("")
            .trim_end();
        prev_opened_block = code_part.ends_with(':')
            || code_part.ends_with('{')
            || code_part.ends_with('(')
            || code_part.ends_with('[');

        if cfg.neutralize_auto_closing_brackets
            && (code_part.ends_with('{') || code_part.ends_with('(') || code_part.ends_with('['))
        {
            actions.push(Action::DeleteAutoClose);
        }
    }

    actions
}

pub fn calculate_character_delay(
    cfg: &EngineConfig,
    current_char: char,
    prev_char: Option<char>,
    line_complexity: f64,
    rng: &mut Rng,
) -> f64 {
    let cpm = cfg.wpm.max(30.0) * 5.0;
    let base_delay = 60.0 / cpm;

    // AI Mode overclocks to machine speed (1000 WPM = exact 12ms flat cadence, zero jitter)
    if cfg.ai_mode || cfg.wpm >= 800.0 {
        return base_delay;
    }

    let std_dev = base_delay * cfg.variance;
    let mut delay = rng.gauss(base_delay, std_dev);

    if current_char == '\n' {
        delay += base_delay * if cfg.code_editor_mode { 1.8 } else { 1.2 };
    } else if matches!(current_char, '.' | '!' | '?') {
        delay += base_delay * 1.3;
    } else if matches!(current_char, ',' | ';' | ':') {
        delay += base_delay * 0.7;
    } else if current_char == ' ' {
        delay += base_delay * 0.25;
    } else if cfg.burst_digraphs {
        if let Some(pc) = prev_char {
            if pc.is_alphanumeric() && current_char.is_alphanumeric() {
                delay -= base_delay * 0.15;
            }
        }
    }

    if cfg.complexity_throttler_enabled && (line_complexity - 1.0).abs() > f64::EPSILON {
        delay *= 0.65 + line_complexity * 0.35;
    }

    let min_clamp: f64 = if cfg.inhuman_mode || cfg.wpm >= 300.0 {
        0.005
    } else {
        0.015
    };
    let min_delay = min_clamp.max(base_delay * 0.35);
    let max_delay = base_delay * 3.2;
    delay.clamp(min_delay, max_delay)
}

pub fn calculate_dwell_time(cfg: &EngineConfig, ch: char, rng: &mut Rng) -> f64 {
    if cfg.ai_mode || cfg.wpm >= 800.0 {
        return 0.003;
    }

    let effective_dwell_ms = if cfg.inhuman_mode || cfg.wpm >= 300.0 {
        12.0
    } else {
        cfg.base_dwell_ms
    };
    let base = effective_dwell_ms / 1000.0;
    let std = base * cfg.dwell_variance;
    let mut dwell = rng.gauss(base, std);

    if ch.is_uppercase()
        || matches!(
            ch,
            '{' | '}'
                | '['
                | ']'
                | '('
                | ')'
                | '<'
                | '>'
                | ':'
                | '"'
                | '?'
                | '!'
                | '@'
                | '#'
                | '$'
                | '%'
                | '^'
                | '&'
                | '*'
                | '+'
                | '_'
        )
    {
        dwell += base * 0.40;
    } else if matches!(ch, ' ' | '\n' | '\t') {
        dwell += base * 0.35;
    } else if matches!(ch.to_ascii_lowercase(), 'e' | 't' | 'a' | 'o' | 'i' | 'n' | 's') {
        dwell -= base * 0.15;
    }

    let (min_clamp, max_clamp) = if cfg.inhuman_mode || cfg.wpm >= 300.0 {
        (0.008, 0.024)
    } else {
        (0.025, 0.140)
    };
    dwell.clamp(min_clamp, max_clamp)
}

pub fn should_inject_mistake(cfg: &EngineConfig) -> bool {
    !cfg.ai_mode && cfg.mistake_injection_enabled && cfg.mistake_rate > 0.0
}

// =========================================================================
// Threaded Engine Controller
// =========================================================================
pub struct TypingEngine {
    pub config: Arc<Mutex<EngineConfig>>,
    state: Arc<Mutex<EngineState>>,
    stop_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    last_wander_ms: Arc<AtomicU64>,
    worker: Option<JoinHandle<()>>,
}

impl Default for TypingEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TypingEngine {
    pub fn new() -> Self {
        Self {
            config: Arc::new(Mutex::new(EngineConfig::default())),
            state: Arc::new(Mutex::new(EngineState::Idle)),
            stop_flag: Arc::new(AtomicBool::new(false)),
            paused_flag: Arc::new(AtomicBool::new(false)),
            last_wander_ms: Arc::new(AtomicU64::new(0)),
            worker: None,
        }
    }

    pub fn state(&self) -> EngineState {
        *self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set_idle_if_finished(&self) {
        if let Ok(mut s) = self.state.lock() {
            if matches!(*s, EngineState::Stopped | EngineState::Completed) {
                *s = EngineState::Idle;
            }
        }
    }

    pub fn start<F>(&mut self, raw_text: String, on_event: F) -> bool
    where
        F: Fn(EngineEvent) + Send + Sync + 'static,
    {
        if matches!(self.state(), EngineState::Countdown | EngineState::Typing) {
            return false;
        }
        if raw_text.is_empty() {
            on_event(EngineEvent::Error);
            return false;
        }

        // Reap any finished worker handle
        if let Some(prev) = self.worker.take() {
            let _ = prev.join();
        }

        self.stop_flag.store(false, Ordering::SeqCst);
        self.paused_flag.store(false, Ordering::SeqCst);

        let config = Arc::clone(&self.config);
        let state = Arc::clone(&self.state);
        let stop_flag = Arc::clone(&self.stop_flag);
        let paused_flag = Arc::clone(&self.paused_flag);
        let last_wander_ms = Arc::clone(&self.last_wander_ms);
        let cb = Arc::new(on_event);

        let handle = thread::Builder::new()
            .name("TypoWorkerThread".to_string())
            .spawn(move || {
                run_typing_worker(raw_text, config, state, stop_flag, paused_flag, last_wander_ms, cb);
            });

        match handle {
            Ok(h) => {
                self.worker = Some(h);
                true
            }
            Err(e) => {
                let _ = e;
                false
            }
        }
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.paused_flag.store(false, Ordering::SeqCst);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        if let Ok(mut s) = self.state.lock() {
            *s = EngineState::Stopped;
        }
    }
}

impl Drop for TypingEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn sleep_interruptible(duration_s: f64, stop_flag: &AtomicBool) -> bool {
    if duration_s <= 0.0 {
        return stop_flag.load(Ordering::Relaxed) || win32::is_escape_pressed();
    }
    let deadline = Instant::now() + Duration::from_secs_f64(duration_s);
    loop {
        if stop_flag.load(Ordering::Relaxed) || win32::is_escape_pressed() {
            stop_flag.store(true, Ordering::SeqCst);
            return true;
        }
        let now = Instant::now();
        if now >= deadline {
            return false;
        }
        let remaining = deadline - now;
        thread::sleep(remaining.min(Duration::from_millis(12)));
    }
}

fn maybe_wander_cursor(cfg: &EngineConfig, last_wander_ms: &AtomicU64, epoch: Instant, rng: &mut Rng) {
    if !cfg.cursor_wandering_enabled || cfg.ai_mode {
        return;
    }
    let now_ms = epoch.elapsed().as_millis() as u64 + 1;
    let prev = last_wander_ms.load(Ordering::Relaxed);
    if prev != 0 && now_ms.saturating_sub(prev) < 2000 {
        return;
    }
    last_wander_ms.store(now_ms, Ordering::Relaxed);
    let dx = rng.range_i32(-24, 24);
    let dy = rng.range_i32(-14, 14);
    let dur = rng.range_f64(0.18, 0.28);
    let _ = thread::Builder::new()
        .name("TypoWanderThread".to_string())
        .spawn(move || {
            win32::smooth_cursor_drift(dx, dy, dur, 10);
        });
}

fn set_state(state: &Arc<Mutex<EngineState>>, cb: &Arc<impl Fn(EngineEvent)>, new_state: EngineState, detail: String) {
    if let Ok(mut s) = state.lock() {
        *s = new_state;
    }
    cb(EngineEvent::StateChanged(new_state, detail));
}

fn inject_mistake_and_correct(cfg: &EngineConfig, target_char: char, stop_flag: &AtomicBool, rng: &mut Rng) -> bool {
    if !should_inject_mistake(cfg) {
        return false;
    }
    let candidates = qwerty_neighbors(target_char);
    if candidates.is_empty() {
        return false;
    }
    let mut typo_char = candidates[rng.index(candidates.len())];
    if target_char.is_uppercase() {
        typo_char = typo_char.to_ascii_uppercase();
    }

    let typo_dwell = if cfg.biometric_dynamics_enabled {
        calculate_dwell_time(cfg, typo_char, rng)
    } else {
        0.04
    };
    if cfg.biometric_dynamics_enabled {
        win32::type_character_biometric(typo_char, typo_dwell);
    } else {
        win32::type_character_native(typo_char);
    }

    if sleep_interruptible(rng.range_f64(0.12, 0.28), stop_flag) {
        return true;
    }
    let bs_dwell = rng.range_f64(0.045, 0.080);
    win32::send_virtual_key_with_dwell(VK_BACK, bs_dwell);

    sleep_interruptible(rng.range_f64(0.06, 0.13), stop_flag)
}

fn run_typing_worker<F>(
    raw_text: String,
    config: Arc<Mutex<EngineConfig>>,
    state: Arc<Mutex<EngineState>>,
    stop_flag: Arc<AtomicBool>,
    paused_flag: Arc<AtomicBool>,
    last_wander_ms: Arc<AtomicU64>,
    cb: Arc<F>,
) where
    F: Fn(EngineEvent) + Send + Sync + 'static,
{
    let _timer_guard = HighResTimerGuard::acquire();
    let mut rng = Rng::from_entropy();
    let epoch = Instant::now();

    let cfg_snapshot = config.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let actions = compile_typing_actions(&cfg_snapshot, &raw_text, &mut rng);

    // Phase 1: Safety Countdown
    let delay = cfg_snapshot.safety_delay.max(0.0);
    set_state(&state, &cb, EngineState::Countdown, format!("{:.1}", delay));
    let mut left = delay;
    while left > 0.0 {
        if stop_flag.load(Ordering::Relaxed) || win32::is_escape_pressed() {
            set_state(&state, &cb, EngineState::Stopped, "Cancelled during countdown".to_string());
            return;
        }
        cb(EngineEvent::Countdown((left * 10.0).round() / 10.0));
        let chunk = left.min(0.1);
        if sleep_interruptible(chunk, &stop_flag) {
            set_state(&state, &cb, EngineState::Stopped, "Cancelled during countdown".to_string());
            return;
        }
        left -= chunk;
    }
    cb(EngineEvent::Countdown(0.0));

    // Phase 2: Lock Target Window
    let mut target_window: WindowInfo = win32::get_foreground_window_info();
    set_state(&state, &cb, EngineState::Typing, target_window.process_name.clone());

    // Phase 3: Execute Typing Actions
    let mut prev_char: Option<char> = None;
    let mut current_line_complexity = 1.0f64;
    let mut mistake_cooldown: usize = 0;

    for action in &actions {
        if stop_flag.load(Ordering::Relaxed) || win32::is_escape_pressed() {
            set_state(&state, &cb, EngineState::Stopped, "Emergency stop".to_string());
            return;
        }

        let cfg = config.lock().unwrap_or_else(|e| e.into_inner()).clone();

        // Focus loss shield
        if cfg.auto_pause_on_focus_loss {
            let current = win32::get_foreground_window_info();
            let t_proc = target_window.process_name.to_ascii_lowercase();
            let t_title = target_window.title.to_ascii_lowercase();
            let is_typo_target = t_title.contains("typo") || t_proc.contains("typo.exe");

            if target_window.hwnd == 0 || (is_typo_target && current.hwnd != target_window.hwnd) {
                if current.hwnd != 0 {
                    target_window = current;
                    set_state(&state, &cb, EngineState::Typing, target_window.process_name.clone());
                }
            } else if current.hwnd != 0 && current.hwnd != target_window.hwnd {
                paused_flag.store(true, Ordering::SeqCst);
                set_state(&state, &cb, EngineState::Paused, current.title);
                while paused_flag.load(Ordering::Relaxed) {
                    if stop_flag.load(Ordering::Relaxed) || win32::is_escape_pressed() {
                        set_state(&state, &cb, EngineState::Stopped, "Cancelled while paused".to_string());
                        return;
                    }
                    let active = win32::get_foreground_window_info();
                    if active.hwnd == target_window.hwnd {
                        paused_flag.store(false, Ordering::SeqCst);
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                set_state(&state, &cb, EngineState::Typing, target_window.process_name.clone());
            }
        }

        let base_char_delay = 12.0 / cfg.wpm.max(30.0);

        match action {
            Action::LineStart(complexity) => {
                current_line_complexity = *complexity;
                if cfg.complexity_throttler_enabled && !cfg.ai_mode && current_line_complexity > 1.35 {
                    let cog_pause = rng.range_f64(0.25, 0.65) * (current_line_complexity - 0.9);
                    if sleep_interruptible(cog_pause, &stop_flag) {
                        set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                        return;
                    }
                    maybe_wander_cursor(&cfg, &last_wander_ms, epoch, &mut rng);
                }
            }
            Action::Enter => {
                let dwell = if cfg.ai_mode {
                    0.003
                } else if cfg.biometric_dynamics_enabled {
                    calculate_dwell_time(&cfg, '\n', &mut rng)
                } else {
                    0.04
                };
                win32::send_virtual_key_with_dwell(VK_RETURN, dwell);
                if !cfg.ai_mode {
                    maybe_wander_cursor(&cfg, &last_wander_ms, epoch, &mut rng);
                }
                let pause_len = if cfg.ai_mode {
                    0.012
                } else {
                    base_char_delay * if cfg.code_editor_mode { 1.8 } else { 1.2 }
                };
                if sleep_interruptible(pause_len, &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }
                prev_char = Some('\n');
            }
            Action::NavUp(count) => {
                let dwell = if cfg.biometric_dynamics_enabled {
                    calculate_dwell_time(&cfg, ' ', &mut rng)
                } else {
                    0.035
                };
                for _ in 0..*count {
                    win32::send_virtual_key_with_dwell(VK_UP, dwell);
                    thread::sleep(Duration::from_millis(40));
                }
                if sleep_interruptible(base_char_delay * 0.5, &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }
            }
            Action::NavDown(count) => {
                let dwell = if cfg.biometric_dynamics_enabled {
                    calculate_dwell_time(&cfg, ' ', &mut rng)
                } else {
                    0.035
                };
                for _ in 0..*count {
                    win32::send_virtual_key_with_dwell(VK_DOWN, dwell);
                    thread::sleep(Duration::from_millis(40));
                }
                if sleep_interruptible(base_char_delay * 0.5, &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }
            }
            Action::RefactorSim(draft, target) => {
                if cfg.ai_mode {
                    for ch in target.chars() {
                        win32::type_character_native(ch);
                        thread::sleep(Duration::from_millis(5));
                    }
                    prev_char = target.chars().last();
                    continue;
                }
                let dwell = if cfg.biometric_dynamics_enabled {
                    calculate_dwell_time(&cfg, 'a', &mut rng)
                } else {
                    0.04
                };
                for ch in draft.chars() {
                    if cfg.biometric_dynamics_enabled {
                        win32::type_character_biometric(ch, dwell);
                    } else {
                        win32::type_character_native(ch);
                    }
                    thread::sleep(Duration::from_millis(35));
                }
                if sleep_interruptible(rng.range_f64(0.18, 0.32), &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }
                win32::simulate_select_and_replace(draft.chars().count(), target, dwell);
                prev_char = target.chars().last();
                if sleep_interruptible(base_char_delay * 0.6, &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }
            }
            Action::Tab(count) => {
                let dwell = if cfg.ai_mode {
                    0.003
                } else if cfg.biometric_dynamics_enabled {
                    calculate_dwell_time(&cfg, '\t', &mut rng)
                } else {
                    0.04
                };
                for _ in 0..*count {
                    win32::send_virtual_key_with_dwell(VK_TAB, dwell);
                    thread::sleep(Duration::from_millis(if cfg.ai_mode { 5 } else { 35 }));
                }
                if sleep_interruptible(if cfg.ai_mode { 0.008 } else { base_char_delay * 0.5 }, &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }
            }
            Action::Backspace(count) => {
                let dwell = if cfg.ai_mode { 0.003 } else { 0.045 };
                for _ in 0..*count {
                    win32::send_virtual_key_with_dwell(VK_BACK, dwell);
                    thread::sleep(Duration::from_millis(if cfg.ai_mode { 5 } else { 35 }));
                }
                if sleep_interruptible(if cfg.ai_mode { 0.008 } else { base_char_delay * 0.4 }, &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }
            }
            Action::DeleteAutoClose => {
                if cfg.neutralize_auto_closing_brackets && cfg.code_editor_mode {
                    thread::sleep(Duration::from_millis(if cfg.ai_mode { 6 } else { 25 }));
                    win32::send_virtual_key_with_dwell(VK_DELETE, if cfg.ai_mode { 0.003 } else { 0.035 });
                    thread::sleep(Duration::from_millis(if cfg.ai_mode { 4 } else { 15 }));
                }
            }
            Action::Char(ch) => {
                let delay = calculate_character_delay(&cfg, *ch, prev_char, current_line_complexity, &mut rng);
                if sleep_interruptible(delay, &stop_flag) {
                    set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                    return;
                }

                if !cfg.ai_mode
                    && cfg.mistake_injection_enabled
                    && mistake_cooldown == 0
                    && ch.is_alphanumeric()
                    && rng.next_f64() < cfg.mistake_rate
                {
                    if inject_mistake_and_correct(&cfg, *ch, &stop_flag, &mut rng) {
                        set_state(&state, &cb, EngineState::Stopped, "Stopped".to_string());
                        return;
                    }
                    mistake_cooldown = 14;
                }
                mistake_cooldown = mistake_cooldown.saturating_sub(1);

                if cfg.ai_mode {
                    win32::type_character_native(*ch);
                } else if cfg.biometric_dynamics_enabled {
                    let dwell = calculate_dwell_time(&cfg, *ch, &mut rng);
                    win32::type_character_biometric(*ch, dwell);
                } else {
                    win32::type_character_native(*ch);
                }
                prev_char = Some(*ch);
            }
        }
    }

    // One-shot post-typing verification & orphan bracket cleanup (runs once, zero persistent RAM)
    if !stop_flag.load(Ordering::Relaxed) && !win32::is_escape_pressed() {
        let _ = crate::verify_and_clean_trailing_brackets(&raw_text);
    }
    drop(raw_text);

    set_state(&state, &cb, EngineState::Completed, "Done".to_string());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::analyze_clipboard_content;

    #[test]
    fn indent_unit_detection() {
        assert_eq!(detect_indent_unit(&["def foo():", "    return 1"]), 4);
        assert_eq!(detect_indent_unit(&["function foo() {", "  return 1;", "}"]), 2);
        assert_eq!(detect_indent_unit(&["def foo():", "\treturn 1"]), 1);
    }

    #[test]
    fn smart_auto_indent_no_spacebars() {
        let code = "def solve(nums):\n    total = 0\n    for x in nums:\n        if x > 0:\n            total += x\n    return total";
        let mut cfg = EngineConfig::default();
        cfg.smart_auto_indent = true;
        cfg.refactoring_simulation_enabled = false;
        let mut rng = Rng::from_seed(42);
        let actions = compile_typing_actions(&cfg, code, &mut rng);

        assert!(actions.iter().any(|a| matches!(a, Action::Enter)));
        let bs_total: usize = actions
            .iter()
            .filter_map(|a| match a {
                Action::Backspace(n) => Some(*n),
                _ => None,
            })
            .sum();
        assert_eq!(bs_total, 2);
    }

    #[test]
    fn bracket_neutralizer_actions() {
        let cpp = "int solve() {\n    return 42;\n}";
        let mut cfg = EngineConfig::default();
        cfg.neutralize_auto_closing_brackets = true;
        cfg.refactoring_simulation_enabled = false;
        let mut rng = Rng::from_seed(7);
        let actions = compile_typing_actions(&cfg, cpp, &mut rng);
        assert!(actions.iter().any(|a| matches!(a, Action::DeleteAutoClose)));
    }

    #[test]
    fn closing_bracket_dedent_sync() {
        let cpp = "void foo() {\n    int x = 1;\n}";
        let mut cfg = EngineConfig::default();
        cfg.smart_auto_indent = true;
        cfg.code_editor_mode = true;
        cfg.refactoring_simulation_enabled = false;
        let mut rng = Rng::from_seed(1);
        let actions = compile_typing_actions(&cfg, cpp, &mut rng);
        let bs_total: usize = actions
            .iter()
            .filter_map(|a| match a {
                Action::Backspace(n) => Some(*n),
                _ => None,
            })
            .sum();
        assert_eq!(bs_total, 0);
    }

    #[test]
    fn wpm_timing_calculation() {
        let mut cfg = EngineConfig::default();
        cfg.variance = 0.0;
        let mut rng = Rng::from_seed(9);

        cfg.wpm = 80.0;
        assert!((calculate_character_delay(&cfg, 'a', None, 1.0, &mut rng) - 0.150).abs() < 0.005);

        cfg.wpm = 60.0;
        assert!((calculate_character_delay(&cfg, 'a', None, 1.0, &mut rng) - 0.200).abs() < 0.005);

        cfg.wpm = 100.0;
        assert!((calculate_character_delay(&cfg, 'a', None, 1.0, &mut rng) - 0.120).abs() < 0.005);
    }

    #[test]
    fn cadence_modifiers_and_digraph_burst() {
        let mut cfg = EngineConfig::default();
        cfg.wpm = 80.0;
        cfg.variance = 0.0;
        cfg.burst_digraphs = true;
        let mut rng = Rng::from_seed(3);

        let d_a = calculate_character_delay(&cfg, 'a', None, 1.0, &mut rng);
        let d_period = calculate_character_delay(&cfg, '.', None, 1.0, &mut rng);
        let d_nl = calculate_character_delay(&cfg, '\n', None, 1.0, &mut rng);
        let d_burst = calculate_character_delay(&cfg, 'b', Some('a'), 1.0, &mut rng);

        assert!(d_period > d_a);
        assert!(d_nl > d_a);
        assert!(d_burst < d_a);
    }

    #[test]
    fn biometric_dwell_time_bounds() {
        let mut cfg = EngineConfig::default();
        let mut rng = Rng::from_seed(11);
        for ch in ['a', 'E', '{', '}', ' ', '\n', '5'] {
            let d = calculate_dwell_time(&cfg, ch, &mut rng);
            assert!((0.025..=0.140).contains(&d), "dwell {d} out of range for {ch}");
        }
        cfg.dwell_variance = 0.0;
        assert!(calculate_dwell_time(&cfg, '{', &mut rng) > calculate_dwell_time(&cfg, 'e', &mut rng));
    }

    #[test]
    fn qwerty_neighbors_complete() {
        for ch in "abcdefghijklmnopqrstuvwxyz0123456789".chars() {
            assert!(!qwerty_neighbors(ch).is_empty(), "missing neighbors for {ch}");
        }
    }

    #[test]
    fn line_complexity_and_throttler() {
        assert!(calculate_line_complexity("import math") < 0.7);
        assert!(calculate_line_complexity("#include <iostream>") < 0.7);
        assert!(calculate_line_complexity("}") < 0.7);
        assert!(
            calculate_line_complexity("        dp[i][j] = min(dp[i-1][j], dp[i][j - coins[k]] + 1)")
                > 1.4
        );
        assert!(
            calculate_line_complexity("        mask = (mask ^ (1 << bit)) | (curr & next_state)")
                > 1.4
        );

        let mut cfg = EngineConfig::default();
        cfg.wpm = 80.0;
        cfg.variance = 0.0;
        cfg.complexity_throttler_enabled = true;
        let mut rng = Rng::from_seed(5);
        let d_simple = calculate_character_delay(&cfg, 'x', Some('y'), 0.5, &mut rng);
        let d_normal = calculate_character_delay(&cfg, 'x', Some('y'), 1.0, &mut rng);
        let d_complex = calculate_character_delay(&cfg, 'x', Some('y'), 2.2, &mut rng);
        assert!(d_simple < d_normal);
        assert!(d_complex > d_normal);
    }

    #[test]
    fn incremental_code_construction() {
        let code = "def maxSubArray(nums):\n    total = 0\n    best = nums[0]\n    for x in nums:\n        total = max(x, total + x)\n        best = max(best, total)\n    return best";
        let mut cfg = EngineConfig::default();
        cfg.incremental_construction_mode = true;
        let mut rng = Rng::from_seed(13);
        let actions = compile_typing_actions(&cfg, code, &mut rng);
        assert!(actions.iter().any(|a| matches!(a, Action::NavUp(_))));
        assert!(actions.iter().any(|a| matches!(a, Action::NavDown(_))));
    }

    #[test]
    fn ai_mode_overclock_and_zero_errors() {
        let mut cfg = EngineConfig::default();
        cfg.ai_mode = true;
        cfg.wpm = 1000.0;
        let mut rng = Rng::from_seed(17);

        let delay = calculate_character_delay(&cfg, 'a', Some('b'), 2.5, &mut rng);
        assert!((delay - 0.012).abs() < 1e-4);

        let dwell = calculate_dwell_time(&cfg, 'a', &mut rng);
        assert!((dwell - 0.003).abs() < 1e-4);

        assert!(!should_inject_mistake(&cfg));
    }

    #[test]
    fn clipboard_analytics_unicode_and_code() {
        let empty = analyze_clipboard_content("");
        assert_eq!(empty.char_count, 0);
        assert_eq!(empty.line_count, 0);

        let sample = "def hello():\n    print(\"🚀 hi\")\n";
        let stats = analyze_clipboard_content(sample);
        assert!(stats.has_code);
        assert!(stats.has_unicode);
        assert_eq!(stats.line_count, 2);
        assert!(stats.word_count >= 4);

        let big = "a".repeat(1000);
        let big_stats = analyze_clipboard_content(&big);
        assert!(big_stats.preview.contains("Truncated: 400 more characters"));
    }
}
