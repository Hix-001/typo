# TYPO — Strategic Architectural Roadmap & Innovation Catalog (Rust v1.0)

Master engineering roadmap for **TYPO** — now a zero-dependency native **Rust** Win32 application (~363 KB standalone `TYPO.exe`, ~4–9 MB private RAM, instant launch, zero Python/Qt runtime).

---

## Roadmap Index & Implementation Status

| ID | Feature / System | Category | Status |
|---|---|---|---|
| **CORE-RS** | Complete Native Rust Migration (Zero External Crates) | Architecture | **Implemented** |
| **IMP-01** | Biometric Keystroke Dynamics & Dwell Times | Anti-Detection | **Implemented** |
| **IMP-02** | Autonomous Mistake Injection & Backspace Engine | Realism | **Implemented** |
| **IMP-04** | Zero-Focus Transparent Ghost HUD (`WS_EX_NOACTIVATE`) | Stealth UI | **Removed** *(dropped with CustomTkinter purge)* |
| **NEW-05** | Simulated Eye Gaze & Cursor Wandering Engine | Anti-Gaze Bypass | **Implemented** |
| **NEW-15** | Incremental Code Construction (Signature → Body Fill) | Development Cadence | **Implemented** |
| **NEW-17** | Complexity Cadence Throttler (Line Pacing) | Cognitive Realism | **Implemented** |
| **NEW-18** | Selection & Refactoring Simulation (`Shift + Left`) | Live Editing | **Implemented** |
| **SPD-01** | Inhuman Mode (360 WPM / 12ms Micro-Dwell) | Velocity | **Implemented** |
| **SPD-02** | AI Mode (1000 WPM / 12ms Flat / 0% Errors / 3ms Dwell) | Velocity | **Implemented** |
| **BRK-01** | One-Shot Post-Typing Orphan Bracket Verifier (0B Persistent RAM) | Code Integrity | **Implemented** |
| **UI-07** | Native Win32 Nothing OS UI + SDF-Antialiased DIB Renderer | Design System | **Implemented** |
| **MEM-01** | Zero-Bloat Asset Purge (41 MB SF Fonts & PySide6 Removed) | Memory / Footprint | **Implemented** |
| **MEM-02** | Zero-Lock Clipboard Sync (`WM_CLIPBOARDUPDATE` + Seq Check) | Memory / Footprint | **Implemented** |
| **MEM-03** | RAII Win32 Resource Guards (Clipboard, Handles, 1ms Timer) | Safety / Stability | **Implemented** |
| **MEM-04** | Re-Entrancy-Safe `wnd_proc` (`try_borrow_mut` + Atomic Guard) | Safety / Stability | **Implemented** |
| **MEM-05** | Compile-Time 64-bit Win32 ABI Verification (`sizeof(INPUT)==40`) | Safety / Stability | **Implemented** |
| **NEXT-01** | Synthetic Mechanical Typing Acoustics (Mic Loopback) | Audio Telemetry | Planned |
| **NEXT-02** | Smart Levenshtein Diff & In-Place Code Patching | Minimal Diffs | Planned |
| **NEXT-03** | Dynamic Tab-Switching & Decoy Doc Simulator | Behavioral Telemetry | Planned |
| **NEXT-04** | Multimodal Screen-Solver Vision Pipeline (RAM-Only) | Vision Automation | Planned |
| **NEXT-05** | Hardware-Level USB HID Microcontroller Mode (Pico/Arduino) | Kernel/Raw Input | Planned |
| **NEXT-06** | Biometric Profile Cloner (Personal Rhythm Importer) | Realism | Planned |
| **NEXT-07** | Windows Code Signing & GitHub Releases CI Pipeline | Public Distribution | Planned |
| **NEXT-08** | True Borderless Fullscreen Toggle & System Tray Mode | UX Polish | Planned |
| **NEXT-09** | Multi-Clipboard Slot Bank & CP Template Matrix | Productivity | Planned |
| **NEXT-10** | Configurable Custom Global Hotkey Rebinding | UX Polish | Planned |

---

## Completed Architecture (Rust v1.0)

### Core Native Rewrite (`CORE-RS`, `UI-07`, `MEM-01`–`MEM-05`)
* **Files:** [`Cargo.toml`](Cargo.toml), [`src/win32.rs`](src/win32.rs), [`src/gfx.rs`](src/gfx.rs), [`src/ui.rs`](src/ui.rs), [`src/engine.rs`](src/engine.rs), [`src/clipboard.rs`](src/clipboard.rs), [`src/rng.rs`](src/rng.rs), [`src/main.rs`](src/main.rs), [`run.bat`](run.bat)
* **Outcome:**
  - Completely eliminated Python, PySide6, `pynput`, PyInstaller, CustomTkinter, and 41 MB of bundled Apple SF fonts (`SF-Pro.ttf`, `SF-Compact.ttf`, `NewYork.ttf`, `Inter-Variable.ttf`).
  - Zero external crate dependencies — links directly against Windows system import libs (`user32`, `kernel32`, `gdi32`, `dwmapi`, `winmm`).
  - Custom 32-bit DIB double-buffered renderer with SDF anti-aliasing and fast interior `slice::fill` bands — zero GPU/OpenGL/WebView2 driver dependencies, runs cleanly on older low-spec Windows PCs.
  - Opens maximized (`WS_MAXIMIZE` + `SW_SHOWMAXIMIZED`) with Per-Monitor DPI v2 awareness and native ClearType `Segoe UI` + `Consolas`.
  - Release profile (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`) produces a **~363 KB** single portable executable with **~4–9 MB** private RAM.
  - **22 / 22 unit tests** passing via `cargo test` with zero warnings.

### Speed & Code Integrity (`SPD-01`, `SPD-02`, `BRK-01`)
* **Inhuman Mode (360 WPM):** Overclocked velocity with adaptive 12ms micro-dwell scaling (`src/engine.rs`, `src/ui.rs`).
* **AI Mode (1000 WPM):** Dedicated `AI` toggle in the Speed deck — locks cadence to an exact 12ms flat interval with 3ms dwell, 0% mistake injection, zero jitter, and bypassed cognitive/refactoring pauses.
* **Post-Typing Orphan Bracket Verifier (`src/main.rs`):** One-shot verification runs immediately after typing completes (skipped on `Esc` abort or bracket-free text). Snapshots editor text non-destructively (saving and restoring user clipboard), inspects up to the last 3 non-empty lines for unmatched stray closing brackets (`}`, `)`, `]`) pushed down by IDE auto-close, removes only confirmed excess bracket(s) via exact `Shift + Left` + `Backspace` steps, and drops all temporary buffers so persistent RAM overhead is 0 bytes.

### Anti-Detection & Realism (`IMP-01`, `IMP-02`, `NEW-05`, `NEW-15`, `NEW-17`, `NEW-18`)
* **Biometric Keystroke Dynamics:** Explicit `SendInput` KeyDown/KeyUp events with Gaussian dwell times (`55ms` mean, clamped `25–140ms`), adjusted for shifted symbols, whitespace, and frequent home-row letters.
* **Mistake Injection & Backspace Recovery:** Full QWERTY adjacency map (`0.0%–5.0%` configurable rate, 14-char cooldown, visual recognition & motor recovery delays).
* **Simulated Cursor Wandering:** Cubic-eased micro-drift on pauses to avoid static-mouse telemetry anomalies.
* **Complexity Cadence Throttler:** Evaluates per-line complexity (`0.5–2.8`) across indentation depth, bracket nesting, bitwise ops, and algorithmic keywords.
* **Incremental Code Construction:** Types signature + closing stub, navigates back up (`VK_UP`), fills the body, and navigates down (`VK_DOWN`).
* **Selection & Refactoring Simulation:** Drafts provisional identifier, hesitates, selects with `Shift + Left`, deletes, and types the refined name.
* **Global Hotkey (`Alt + Z + T`) & Safety Shield:** `WH_KEYBOARD_LL` hook ignoring `LLKHF_INJECTED` events, instant `Esc` abort via `GetAsyncKeyState`, and automatic pause/resume on target window focus loss.

### Removed Systems
* **Ghost HUD (`IMP-04`):** Removed `typo/ghost_hud.py` and `customtkinter` dependency to simplify window handling and eliminate dual GUI runtime overhead.
* **Legacy Python Stack:** Deleted `typo/`, `tests/test_typo.py`, `main.py`, `build_exe.py`, `requirements.txt`, and unused font assets; flattened `typo-rs/` into the repo root.

---

## Upcoming Roadmap (v1.x – v2.0)

### 1. Public Distribution & Release Automation (`NEXT-07`)
* **Goal:** Smooth public v1.0+ releases without manual builds.
* **Plan:** Add a GitHub Actions workflow compiling `cargo test` + `cargo build --release` on `windows-latest`, attaching signed/checksummed `TYPO.exe` binaries to tagged releases, and optionally embedding an application icon + version info resource via `build.rs`.

### 2. True Borderless Fullscreen & System Tray Mode (`NEXT-08`)
* **Goal:** Give users a choice between maximized window, borderless fullscreen, and a minimal background tray icon (`Shell_NotifyIconW`) consuming even less RAM when idle (dropping the full-screen backbuffer completely while minimized to tray).

### 3. Configurable Global Hotkey Rebinding (`NEXT-10`)
* **Goal:** Let users customize the trigger chord beyond `Alt + Z + T` and persist preferences in a tiny INI/JSON config next to `TYPO.exe` (or `%LOCALAPPDATA%\TYPO`).

### 4. Multi-Clipboard Slot Bank & CP Template Matrix (`NEXT-09`)
* **Goal:** Quick-access slots (`Alt + 1`..`Alt + 9`) for reusable competitive programming snippets (DSU, Segment Tree, Dijkstra, Fast I/O, ModPow) stored cleanly in memory or an optional local template file.

### 5. Biometric Profile Cloner (`NEXT-06`)
* **Goal:** Built-in 60-second typing calibration inside the Speed deck that captures personal mean dwell time, variance, and digraph speed ratios to replay code with an authentic personal rhythm.

### 6. Synthetic Mechanical Typing Acoustics (`NEXT-01`)
* **Goal:** Optional low-latency key click/clack audio playback synced to KeyDown/KeyUp events (e.g., via WinMM `PlaySoundW` with tiny embedded PCM snippets) routed through virtual microphone loopback.

### 7. Smart Levenshtein Diff & In-Place Patching (`NEXT-02`)
* **Goal:** Compute minimal edit diffs between existing editor starter stubs and the target solution, inserting only missing logic rather than typing over boilerplate.

### 8. Hardware USB HID Microcontroller Mode (`NEXT-05`)
* **Goal:** Optional serial bridge to a Raspberry Pi Pico / Arduino Leonardo running USB HID firmware so keystrokes arrive as physical USB keyboard events without `LLKHF_INJECTED` flags.

### 9. Dynamic Tab-Switching & Decoy Simulator (`NEXT-03`)
* **Goal:** Optional periodic documentation lookup simulation and instant panic-switch shortcut that clears clipboard history and focuses a benign scratchpad.

### 10. Multimodal Screen-Solver Pipeline (`NEXT-04`)
* **Goal:** Optional RAM-only screen capture via Win32 Desktop Duplication feeding a local (Ollama) or remote vision model without touching disk or clipboard copy hooks.

---

*Updated for TYPO Rust v1.0 • MIT License • © 2026*
