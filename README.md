# TYPO — Precision Studio (Rust v1.0)

**TYPO** is an ultra-lightweight, zero-dependency native Windows typing automation utility written in pure **Rust** with direct Win32 FFI and a custom SDF-antialiased double-buffered GDI interface.

Designed to run effortlessly even on older low-spec Windows PCs:

- **Single standalone executable**: ~364 KB (`TYPO.exe`)
- **RAM usage**: ~4–9 MB private memory
- **Zero external crate dependencies** & zero bundled font bloat (uses native Windows ClearType `Segoe UI` + `Consolas`)
- **Zero runtime requirements**: no installer, no browser engine, no GPU/OpenGL dependency

Activated globally via **`Alt + Z + T`** with instant **`Esc`** emergency abort.

---

## Features

- **Native Win32 Keystroke Engine (`SendInput`)**:
  - Uses `KEYEVENTF_UNICODE` with full UTF-16 surrogate pair support (emojis, math symbols, international characters).
  - High-resolution 1ms timer guard (`timeBeginPeriod(1)`) while typing for accurate high-speed cadence.
- **Dedicated Global Hotkey (`Alt + Z + T`)**:
  - Low-level `WH_KEYBOARD_LL` hook ignoring injected events (`LLKHF_INJECTED`) so TYPO never self-triggers.
  - Supports simultaneous and sequential chords (`Alt` held, `Z` then `T` within 1.5s).
  - Physical `Esc` emergency abort checked continuously during typing and pauses.
- **Smart Code Indentation & Bracket Integrity**:
  - Auto-detects 4-space, 2-space, or tab indentation.
  - Syncs with editor auto-indent using `VK_TAB` and `VK_BACK` instead of spamming spaces.
  - Neutralizes editor auto-closing brackets and syncs electric closing-bracket dedents.
  - **One-shot post-typing orphan bracket verifier** (`src/main.rs`): inspects up to the last 3 non-empty lines after typing finishes, removes stray unmatched closing brackets (`}`, `)`, `]`), restores the original clipboard, and holds 0 bytes of persistent RAM.
- **Two Decks (`Studio` & `Speed`)**:
  - **Studio**: Typo rate slider (0.0%–5.0%), safety focus countdown (1.0s–8.0s), dark live code buffer with real-time `WM_CLIPBOARDUPDATE` sync, and 2×2 stealth matrix (Cursor Wandering, Complexity Cadence Throttler, Incremental Code Construction, Selection & Refactoring Simulation).
  - **Speed**:
    - **AI Mode (1000 WPM)**: exact 12ms flat cadence, 3ms dwell, 0% errors, zero jitter, zero cognitive pauses.
    - **Inhuman Mode (360 WPM)**: ultra-fast cadence with adaptive 12ms micro-dwell.
    - Full **Typing Velocity** slider (30–1000 WPM) with mutual exclusivity between modes.
- **Safety Shield**:
  - Locks onto the target foreground window after countdown and auto-pauses if focus switches away, resuming automatically when you return.

---

## Project Layout

```text
.
├── Cargo.toml         # Zero-dependency release profile (opt-level="z", LTO, strip, abort)
├── Cargo.lock
├── run.bat            # Quick launcher (builds release exe if missing)
└── src/
    ├── main.rs        # GUI entrypoint + one-shot orphan bracket verifier
    ├── win32.rs       # Direct Win32 FFI (SendInput, WH_KEYBOARD_LL, RAII clipboard, DWM)
    ├── clipboard.rs   # Clipboard analytics and Unicode helpers
    ├── engine.rs      # Typing engine, smart indent, biometrics, Inhuman & AI modes
    ├── gfx.rs         # SDF anti-aliased 32-bit DIB software renderer
    ├── rng.rs         # Lightweight xorshift64* PRNG + Box-Muller Gaussian sampler
    └── ui.rs          # Nothing OS minimal native Win32 UI (opens maximized)
```

---

## Build & Test

### Prerequisites
- Windows 10 or Windows 11 (64-bit)
- Rust toolchain (`x86_64-pc-windows-gnu` or `x86_64-pc-windows-msvc`)

### Launch
Double-click `run.bat` (builds `target\release\TYPO.exe` automatically if missing, then launches it).

### Run Unit Tests
```powershell
cargo test
```

### Build Release Executable
```powershell
cargo build --release
```

The standalone binary is output to:
`target\release\TYPO.exe`

---

## License

MIT — see [LICENSE](LICENSE).
