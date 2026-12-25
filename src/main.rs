#![cfg_attr(not(test), windows_subsystem = "windows")]

mod clipboard;
mod engine;
mod gfx;
mod rng;
mod ui;
mod win32;

use std::thread;
use std::time::{Duration, Instant};

fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

#[inline]
fn is_closing_bracket(c: char) -> bool {
    matches!(c, '}' | ')' | ']')
}

fn count_closing_brackets(s: &str) -> (usize, usize, usize) {
    let (mut curly, mut paren, mut square) = (0usize, 0usize, 0usize);
    for c in s.chars() {
        match c {
            '}' => curly += 1,
            ')' => paren += 1,
            ']' => square += 1,
            _ => {}
        }
    }
    (curly, paren, square)
}

fn is_bracket_only_line(line: &str) -> bool {
    let trimmed = line.trim();
    !trimmed.is_empty() && trimmed.chars().all(is_closing_bracket)
}

/// Pure analyzer comparing expected clipboard text against actual editor text.
/// Inspects up to the last 3 non-empty lines for unmatched orphan closing brackets
/// (`}`, `)`, `]`) left behind by editor auto-close.
/// Returns `Some(delete_steps)` where `delete_steps` is the exact number of
/// `Shift + Left` steps from EOF to erase only the stray trailing bracket(s).
pub fn compute_orphan_cleanup_steps(expected_raw: &str, actual_raw: &str) -> Option<usize> {
    let expected = normalize_newlines(expected_raw);
    let actual = normalize_newlines(actual_raw);

    let (ec, ep, es) = count_closing_brackets(&expected);
    let (ac, ap, asq) = count_closing_brackets(&actual);

    // Total closing brackets in editor must strictly exceed expected clipboard code.
    let mut excess_curly = ac.saturating_sub(ec);
    let mut excess_paren = ap.saturating_sub(ep);
    let mut excess_square = asq.saturating_sub(es);
    if excess_curly == 0 && excess_paren == 0 && excess_square == 0 {
        return None;
    }

    let exp_trimmed_end = expected.trim_end_matches(|c: char| c == '\n' || c == ' ' || c == '\t');
    let exp_lines: Vec<&str> = exp_trimmed_end.split('\n').collect();
    let act_lines: Vec<&str> = actual.split('\n').collect();

    // Count trailing completely blank lines at EOF (must step back across them first).
    let mut last_idx = act_lines.len();
    let mut trailing_blank_steps = 0usize;
    while last_idx > 0 && act_lines[last_idx - 1].trim().is_empty() {
        last_idx -= 1;
        // Include newline separator + any whitespace on that blank line.
        trailing_blank_steps += act_lines[last_idx].chars().count() + 1;
    }
    if last_idx == 0 {
        return None;
    }

    // Walk up to the last 3 non-empty lines looking for extra bracket-only lines.
    let mut orphan_lines = 0usize;
    let mut delete_steps = 0usize;
    let mut scan = last_idx;
    while scan > 0 && orphan_lines < 3 {
        let line = act_lines[scan - 1];
        if !is_bracket_only_line(line) {
            break;
        }
        // Only treat line as orphan if it actually lies beyond expected line count
        // OR if all of its closing brackets are accounted for by excess counts.
        let (lc, lp, ls) = count_closing_brackets(line);
        let matches_excess = lc <= excess_curly && lp <= excess_paren && ls <= excess_square;
        let beyond_expected = (scan - 1) >= exp_lines.len();
        if !matches_excess && !beyond_expected {
            break;
        }
        if !matches_excess {
            break;
        }
        // Do not delete a valid matching closing line if expected ends identically.
        if !beyond_expected {
            if let Some(exp_line) = exp_lines.get(scan - 1) {
                if exp_line.trim() == line.trim() {
                    break;
                }
            }
        }

        excess_curly -= lc;
        excess_paren -= lp;
        excess_square -= ls;
        // Delete newline before this line (if not the first line) + the entire line.
        delete_steps += line.chars().count() + if scan > 1 { 1 } else { 0 };
        orphan_lines += 1;
        scan -= 1;
    }

    if orphan_lines > 0 {
        return Some(trailing_blank_steps + delete_steps);
    }

    // Inline fallback: stray closing bracket appended directly to the final expected line (e.g. `};}` vs `};`).
    if let (Some(exp_last), Some(act_last)) = (exp_lines.last(), Some(act_lines[last_idx - 1])) {
        let exp_t = exp_last.trim_end();
        let act_t = act_last.trim_end();
        if let Some(extra) = act_t.strip_prefix(exp_t) {
            let trimmed_extra = extra.trim();
            if !trimmed_extra.is_empty() && trimmed_extra.chars().all(is_closing_bracket) {
                let (xc, xp, xs) = count_closing_brackets(trimmed_extra);
                if xc <= excess_curly && xp <= excess_paren && xs <= excess_square {
                    let trailing_ws = act_last.chars().count() - act_t.chars().count();
                    return Some(trailing_blank_steps + trailing_ws + extra.chars().count());
                }
            }
        }
    }

    None
}

/// One-shot post-typing verifier & orphan bracket cleaner.
/// Runs immediately after typing finishes, uses only short-lived stack buffers,
/// restores the original clipboard, and leaves 0 bytes of persistent RAM until the next session.
pub fn verify_and_clean_trailing_brackets(expected_text: &str) -> usize {
    if expected_text.is_empty() {
        return 0;
    }
    let (exp_c, exp_p, exp_s) = count_closing_brackets(expected_text);
    // Skip entirely for plain text without any brackets.
    if exp_c == 0 && exp_p == 0 && exp_s == 0 {
        return 0;
    }

    // Save current user clipboard so verification is completely non-destructive.
    let (saved_clip, saved_empty, _) = win32::read_clipboard_unicode(2, 15);
    let seq_before = win32::get_clipboard_sequence_number();

    // Give editor a brief settle moment after the final keystroke.
    thread::sleep(Duration::from_millis(60));

    // Read current editor contents safely via Ctrl+A -> Ctrl+C, then collapse at EOF via Ctrl+End.
    win32::send_ctrl_key(win32::VK_A);
    thread::sleep(Duration::from_millis(25));
    win32::send_ctrl_key(win32::VK_C);

    let deadline = Instant::now() + Duration::from_millis(160);
    while win32::get_clipboard_sequence_number() == seq_before && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }

    let (actual_text, act_empty, _) = win32::read_clipboard_unicode(2, 10);
    win32::send_ctrl_key(win32::VK_END);
    thread::sleep(Duration::from_millis(20));

    let mut deleted_steps = 0usize;
    if !act_empty && !actual_text.is_empty() {
        if let Some(steps) = compute_orphan_cleanup_steps(expected_text, &actual_text) {
            win32::delete_trailing_chars(steps);
            deleted_steps = steps;
        }
    }

    // Restore original clipboard immediately and drop all temporary Strings.
    if !saved_empty && !saved_clip.is_empty() {
        let _ = win32::write_clipboard_unicode(&saved_clip);
    }

    deleted_steps
}

fn main() {
    let exit_code = ui::run();
    std::process::exit(exit_code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_single_orphan_closing_brace_from_last_line() {
        let expected = "    return prod;\n}\n};";
        let actual = "    return prod;\n}\n};\n    }";
        assert_eq!(compute_orphan_cleanup_steps(expected, actual), Some("\n    }".chars().count()));
    }

    #[test]
    fn removes_multiple_orphan_brackets_in_last_three_lines() {
        let expected = "int f() {\n    return 0;\n}";
        let actual = "int f() {\n    return 0;\n}\n    }\n  }\n}";
        assert_eq!(
            compute_orphan_cleanup_steps(expected, actual),
            Some("\n    }\n  }\n}".chars().count())
        );
    }

    #[test]
    fn leaves_matching_code_untouched() {
        let code = "class Solution {\npublic:\n    int f() {\n        return 1;\n    }\n};";
        assert_eq!(compute_orphan_cleanup_steps(code, code), None);
    }

    #[test]
    fn never_deletes_real_trailing_code() {
        let expected = "void f() {\n    int x = 1;\n}";
        let actual = "void f() {\n    int x = 1;\n}\nreturn 0;";
        assert_eq!(compute_orphan_cleanup_steps(expected, actual), None);
    }

    #[test]
    fn removes_inline_orphan_brace_on_last_line() {
        let expected = "class S {\n};\n";
        let actual = "class S {\n};}";
        assert_eq!(compute_orphan_cleanup_steps(expected, actual), Some(1));
    }

    #[test]
    fn handles_crlf_and_trailing_blank_lines() {
        let expected = "int main() {\r\n    return 0;\r\n}";
        let actual = "int main() {\r\n    return 0;\r\n}\r\n    }\r\n";
        assert_eq!(
            compute_orphan_cleanup_steps(expected, actual),
            Some("\n    }\n".chars().count())
        );
    }
}
