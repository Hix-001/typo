//! Non-destructive clipboard analytics and helpers.

use crate::win32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardStats {
    pub char_count: usize,
    pub word_count: usize,
    pub line_count: usize,
    pub has_unicode: bool,
    pub has_code: bool,
    pub preview: String,
}

pub fn get_current_clipboard() -> (String, bool, String) {
    win32::read_clipboard_unicode(3, 50)
}

pub fn get_clipboard_sequence_number() -> u32 {
    win32::get_clipboard_sequence_number()
}

pub fn set_clipboard_text(text: &str) -> bool {
    win32::write_clipboard_unicode(text)
}

/// Real-time telemetry and character analysis for clipboard text.
/// Avoids unbounded allocations on multi-MB buffers.
pub fn analyze_clipboard_content(text: &str) -> ClipboardStats {
    if text.is_empty() {
        return ClipboardStats {
            char_count: 0,
            word_count: 0,
            line_count: 0,
            has_unicode: false,
            has_code: false,
            preview: "(Clipboard is empty)".to_string(),
        };
    }

    let char_count = text.chars().count();
    let mut line_count = text.bytes().filter(|&b| b == b'\n').count();
    if !text.ends_with('\n') || line_count == 0 {
        line_count += 1;
    }

    let has_unicode = !text.is_ascii();

    let word_count = if char_count <= 25_000 {
        text.split_whitespace().count()
    } else {
        let end_byte = char_boundary_prefix(text, 25_000);
        let sample_words = text[..end_byte].split_whitespace().count();
        ((sample_words as f64 / 25_000.0) * char_count as f64).max(1.0) as usize
    };

    let scan_end = char_boundary_prefix(text, 12_000);
    let scan_chunk = &text[..scan_end];
    const CODE_INDICATORS: &[&str] = &[
        "def ",
        "class ",
        "function ",
        "const ",
        "let ",
        "var ",
        "import ",
        "return ",
        "{",
        "}",
        ";",
        "=>",
        "print(",
    ];
    let has_code = CODE_INDICATORS.iter().any(|ind| scan_chunk.contains(ind))
        || scan_chunk.contains('\t')
        || scan_chunk.contains("    ");

    let preview = if char_count > 600 {
        let preview_end = char_boundary_prefix(text, 600);
        format!(
            "{}\n\n... [Truncated: {} more characters] ...",
            &text[..preview_end],
            char_count - 600
        )
    } else {
        text.to_string()
    };

    ClipboardStats {
        char_count,
        word_count,
        line_count,
        has_unicode,
        has_code,
        preview,
    }
}

fn char_boundary_prefix(s: &str, max_chars: usize) -> usize {
    match s.char_indices().nth(max_chars) {
        Some((idx, _)) => idx,
        None => s.len(),
    }
}
