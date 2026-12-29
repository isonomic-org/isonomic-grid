// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Multiple choices use semicolons between labels. Quote a label
//! containing a semicolon or quote, doubling quotes inside it.

use std::borrow::Cow;

/// Keep the original slices so the picker can replace just the last part.
pub(crate) fn parts(text: &str) -> impl Iterator<Item = &str> {
    let mut quoted = false;
    let mut start = true;
    text.split(move |ch: char| {
        if ch == '"' && (start || quoted) {
            quoted = !quoted;
            start = !quoted;
            return false;
        }
        if ch == ';' && !quoted {
            start = true;
            return true;
        }
        if !ch.is_whitespace() {
            start = false;
        }
        false
    })
}

pub(crate) fn decode(part: &str) -> Cow<'_, str> {
    let label = part.trim();
    match label.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        Some(inner) => Cow::Owned(inner.replace("\"\"", "\"")),
        None => Cow::Borrowed(part),
    }
}

pub(crate) fn encode(label: &str) -> String {
    if label.contains([';', '"']) || label.trim() != label || label.is_empty() {
        format!("\"{}\"", label.replace('"', "\"\""))
    } else {
        label.to_owned()
    }
}
