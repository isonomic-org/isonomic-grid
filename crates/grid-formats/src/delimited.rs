// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

/// Reads delimited text into rows of fields. Quoted fields may hold
/// the delimiter, quotes (doubled) and line breaks. Any input is
/// accepted; a quote left open runs to the end.
///
/// A blank line is one with nothing on it: not a space, not a
/// delimiter, not `""`. In text one column wide (no line has more than
/// one field) a blank line is a row with one empty field, so a column
/// with empty cells keeps its rows; in wider text, where an empty row
/// would be written with delimiters, it is skipped. Import reads blank
/// lines the same way. `""` on a line of its own is always a row with
/// one empty field.
pub fn read_delimited(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = read_records(text, delimiter);
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    blank_lines(&mut rows, width);
    rows
}

/// Delimited text as a paste reads it: as [`read_delimited`] does,
/// after dropping a blank last line (a line break too many at the end,
/// which some programs add). A last line that holds an empty field,
/// such as `""`, is kept.
pub(crate) fn read_pasted(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = read_records(text, delimiter);
    if rows.last().is_some_and(Vec::is_empty) {
        rows.pop();
    }
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    blank_lines(&mut rows, width);
    rows
}

/// Delimited text as import reads it: the header line, if asked for
/// (the first line that is not blank), the data lines, and the width,
/// the most fields any line has. Blank lines are read as
/// [`read_delimited`] reads them, by the width of the whole text.
pub(crate) fn read_import(
    text: &str,
    delimiter: char,
    headers: bool,
) -> (Option<Vec<String>>, Vec<Vec<String>>, usize) {
    let mut lines = read_records(text, delimiter);
    let width = lines.iter().map(Vec::len).max().unwrap_or(0);
    let header = if headers {
        let first = lines.iter().position(|line| !line.is_empty());
        first.map(|at| {
            let header = std::mem::take(&mut lines[at]);
            lines.drain(..=at);
            header
        })
    } else {
        None
    };
    blank_lines(&mut lines, width);
    (header, lines, width)
}

/// The one rule for blank lines (read as rows of no fields): a row
/// with one empty field in text one column wide, else no row.
fn blank_lines(lines: &mut Vec<Vec<String>>, width: usize) {
    if width == 1 {
        for line in lines.iter_mut().filter(|line| line.is_empty()) {
            line.push(String::new());
        }
    } else {
        lines.retain(|line| !line.is_empty());
    }
}

/// Rows of fields with a blank line read as a row of no fields.
fn read_records(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = text.strip_prefix('\u{feff}').unwrap_or(text).chars().peekable();
    while let Some(ch) = chars.next() {
        if quoted {
            match ch {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    field.push('"');
                }
                '"' => quoted = false,
                other => field.push(other),
            }
            continue;
        }
        match ch {
            '"' if field.is_empty() => {
                quoted = true;
                started = true;
            }
            ch if ch == delimiter => {
                row.push(std::mem::take(&mut field));
                started = true;
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' | '\r' => {
                if started || !field.is_empty() {
                    row.push(std::mem::take(&mut field));
                }
                rows.push(std::mem::take(&mut row));
                started = false;
            }
            other => field.push(other),
        }
    }
    if started || !field.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Writes rows of fields as delimited text, quoting where needed. A
/// row whose only field is empty is written as `""`, never as a blank
/// line, so it reads back as the same row in text of any width.
pub fn write_delimited<R, F>(rows: R, delimiter: char) -> String
where
    R: IntoIterator<Item = F>,
    F: IntoIterator<Item = String>,
{
    let mut out = String::new();
    for row in rows {
        let start = out.len();
        let mut count = 0usize;
        for (index, field) in row.into_iter().enumerate() {
            count = index + 1;
            if index > 0 {
                out.push(delimiter);
            }
            let quote = field.contains([delimiter, '"', '\n', '\r'])
                || (out.is_empty() && field.starts_with('\u{feff}'))
                || field.starts_with(' ')
                || field.ends_with(' ');
            if quote {
                out.push('"');
                out.push_str(&field.replace('"', "\"\""));
                out.push('"');
            } else {
                out.push_str(&field);
            }
        }
        if count == 1 && out.len() == start {
            out.push_str("\"\"");
        }
        out.push('\n');
    }
    out
}
