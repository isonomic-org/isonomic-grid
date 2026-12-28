// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! JSON and bytes as cells show them: JSON checked when it is read and
//! shown on one line, bytes as a short hex prefix and their size.

/// How deep JSON may nest, arrays and objects counted; deeper is
/// refused when read, so nothing walks it by recursion.
pub const MAX_JSON_DEPTH: usize = 512;

/// How many bytes a cell shows in hex before their size.
pub const SHOWN_BYTES: usize = 8;

/// Whether text is one JSON value (RFC 8259), with whitespace around
/// it allowed, nesting at most [`MAX_JSON_DEPTH`]. Read in one pass
/// without recursion, so any input ends in linear time.
pub fn is_json(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut at = 0;
    // Each open array (b'[') or object (b'{'), innermost last.
    let mut open: Vec<u8> = Vec::new();
    loop {
        at = skip_space(bytes, at);
        // A value.
        match bytes.get(at) {
            Some(b'[' | b'{') if open.len() >= MAX_JSON_DEPTH => return false,
            Some(&bracket @ (b'[' | b'{')) => {
                open.push(bracket);
                at = skip_space(bytes, at + 1);
                let close = if bracket == b'[' { b']' } else { b'}' };
                if bytes.get(at) == Some(&close) {
                    open.pop();
                    at += 1;
                } else if bracket == b'{' {
                    let Some(after) = key(bytes, at) else { return false };
                    at = after;
                    continue;
                } else {
                    continue;
                }
            }
            Some(b'"') => match string_end(bytes, at) {
                Some(end) => at = end,
                None => return false,
            },
            Some(_) => match scalar_end(bytes, at) {
                Some(end) => at = end,
                None => return false,
            },
            None => return false,
        }
        // After a value: a comma, a close, or the end.
        loop {
            at = skip_space(bytes, at);
            let Some(&inner) = open.last() else { return at == bytes.len() };
            let close = if inner == b'[' { b']' } else { b'}' };
            match bytes.get(at) {
                Some(&b) if b == close => {
                    open.pop();
                    at += 1;
                }
                Some(b',') if inner == b'[' => {
                    at += 1;
                    break;
                }
                Some(b',') => match key(bytes, at + 1) {
                    Some(after) => {
                        at = after;
                        break;
                    }
                    None => return false,
                },
                _ => return false,
            }
        }
    }
}

/// An object's key and its colon from `at`: where its value starts.
fn key(bytes: &[u8], at: usize) -> Option<usize> {
    let at = skip_space(bytes, at);
    if bytes.get(at) != Some(&b'"') {
        return None;
    }
    let at = skip_space(bytes, string_end(bytes, at)?);
    (bytes.get(at) == Some(&b':')).then_some(at + 1)
}

fn skip_space(bytes: &[u8], mut at: usize) -> usize {
    while matches!(bytes.get(at), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        at += 1;
    }
    at
}

/// The end of the string whose quote is at `at`; `None` if it is not
/// closed or holds a control character or a bad escape.
fn string_end(bytes: &[u8], at: usize) -> Option<usize> {
    let mut at = at + 1;
    loop {
        match *bytes.get(at)? {
            b'"' => return Some(at + 1),
            b'\\' => {
                at += 1;
                match *bytes.get(at)? {
                    b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't' => at += 1,
                    b'u' => {
                        let hex = bytes.get(at + 1..at + 5)?;
                        if !hex.iter().all(u8::is_ascii_hexdigit) {
                            return None;
                        }
                        at += 5;
                    }
                    _ => return None,
                }
            }
            0..=0x1f => return None,
            _ => at += 1,
        }
    }
}

/// The end of a literal or number starting at `at`.
fn scalar_end(bytes: &[u8], at: usize) -> Option<usize> {
    for word in [&b"true"[..], b"false", b"null"] {
        if bytes[at..].starts_with(word) {
            return Some(at + word.len());
        }
    }
    let digits = |mut at: usize| {
        let start = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        (at > start).then_some(at)
    };
    let mut at = at + usize::from(bytes.get(at) == Some(&b'-'));
    at = match bytes.get(at) {
        Some(b'0') => at + 1,
        Some(b'1'..=b'9') => digits(at)?,
        _ => return None,
    };
    if bytes.get(at) == Some(&b'.') {
        at = digits(at + 1)?;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        at += usize::from(matches!(bytes.get(at), Some(b'+' | b'-')));
        at = digits(at)?;
    }
    Some(at)
}

/// JSON on one line: the whitespace between its tokens taken out,
/// strings as they are (a newline in one is written `\n`, so it never
/// breaks the line). Text that is not JSON comes back with its line
/// breaks as spaces.
pub fn compact_json(text: &str) -> String {
    if !is_json(text) {
        return text.replace(['\n', '\r'], " ");
    }
    let mut out = String::with_capacity(text.len());
    let mut in_string = false;
    let mut escaped = false;
    for c in text.chars() {
        if in_string {
            out.push(c);
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
        } else if c == '"' {
            in_string = true;
            out.push(c);
        } else if !matches!(c, ' ' | '\t' | '\n' | '\r') {
            out.push(c);
        }
    }
    out
}

/// Bytes as a cell shows them: all in hex when few, else the first
/// [`SHOWN_BYTES`] in hex, an ellipsis and the size: `"0a1b…, 4 KB"`.
pub fn display_bytes(bytes: &[u8]) -> String {
    let hex = |bytes: &[u8]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    if bytes.len() <= SHOWN_BYTES {
        return hex(bytes);
    }
    format!("{}…, {}", hex(&bytes[..SHOWN_BYTES]), byte_size(bytes.len()))
}

/// A size in bytes, kilobytes or megabytes of 1,024: "12 bytes",
/// "4 KB", "1.5 MB".
pub fn byte_size(len: usize) -> String {
    const KB: f64 = 1024.0;
    let len_f = len as f64;
    let (value, unit) = match len {
        0..1_024 => return format!("{len} bytes"),
        1_024..1_048_576 => (len_f / KB, "KB"),
        _ => (len_f / (KB * KB), "MB"),
    };
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0} {unit}")
    } else {
        format!("{rounded:.1} {unit}")
    }
}

/// Bytes as assistive technology hears them, the size in words in
/// place of the hex shown: "binary, 1 byte", "binary, 4 kilobytes",
/// "binary, 1.5 megabytes".
pub fn spoken_bytes(len: usize) -> String {
    let shown = byte_size(len);
    let (number, unit) = shown.split_once(' ').unwrap_or((&shown, "bytes"));
    let word = match unit {
        "KB" => "kilobyte",
        "MB" => "megabyte",
        _ => "byte",
    };
    let plural = if number == "1" { "" } else { "s" };
    format!("binary, {number} {word}{plural}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_checked() {
        for good in ["1", " [1, 2] ", "{\"a\": {\"b\": [true, null, -0.5e3]}}", "\"x\\n\"", "[]"] {
            assert!(is_json(good), "{good}");
        }
        for bad in ["", "{", "[1,]", "{\"a\" 1}", "01", "\"a\nb\"", "tru", "1 2", "{1: 2}"] {
            assert!(!is_json(bad), "{bad}");
        }
        assert!(is_json(&format!("{}{}", "[".repeat(512), "]".repeat(512))));
        let deep = format!("{}{}", "[".repeat(10_000), "]".repeat(10_000));
        assert!(!is_json(&deep), "past the depth limit, and no stack overflow");
    }

    #[test]
    fn json_shows_on_one_line() {
        assert_eq!(
            compact_json("{\n  \"a\": [1, 2],\n  \"b\": \"x y\\n\"\n}"),
            r#"{"a":[1,2],"b":"x y\n"}"#
        );
        assert_eq!(compact_json("not\njson"), "not json");
    }

    #[test]
    fn bytes_show_a_prefix_and_their_size() {
        assert_eq!(display_bytes(&[0x0a, 0xff]), "0aff");
        assert_eq!(display_bytes(&[1; 4096]), "0101010101010101…, 4 KB");
        assert_eq!(byte_size(12), "12 bytes");
        assert_eq!(byte_size(1_536), "1.5 KB");
        assert_eq!(byte_size(1 << 20), "1 MB");
    }

    #[test]
    fn bytes_are_heard_by_their_size_in_words() {
        assert_eq!(spoken_bytes(0), "binary, 0 bytes");
        assert_eq!(spoken_bytes(1), "binary, 1 byte");
        assert_eq!(spoken_bytes(12), "binary, 12 bytes");
        assert_eq!(spoken_bytes(1_024), "binary, 1 kilobyte");
        assert_eq!(spoken_bytes(4_096), "binary, 4 kilobytes");
        assert_eq!(spoken_bytes(1_536), "binary, 1.5 kilobytes");
        assert_eq!(spoken_bytes(1 << 20), "binary, 1 megabyte");
        assert_eq!(spoken_bytes(3 << 19), "binary, 1.5 megabytes");
        assert_eq!(spoken_bytes(usize::MAX), spoken_bytes(usize::MAX), "no panic");
    }
}
