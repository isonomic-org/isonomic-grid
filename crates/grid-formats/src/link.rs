// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which link texts may be opened, and as what; how a link cell
//! reads typed text and shows its link.

use grid_core::{ColumnSpec, Value};

use crate::{ParseError, display_value, parse_value};

/// The ID of the built-in type of links: a text column whose
/// `type_name` is this holds URLs or e-mail addresses as text.
pub const LINK_TYPE: &str = "link";

/// The longest link text that may be opened, in bytes. A longer one is
/// shown and never opened.
pub const MAX_LINK_BYTES: usize = 8 * 1024;

/// What a link cell's text opens, or `None` when it must not be
/// opened. Only `http`, `https` and `mailto` open, with a host or an
/// address after the scheme; a bare e-mail address (`name@example.org`)
/// opens as `mailto:`. Any other scheme (`javascript:`, `file:`,
/// `data:`), text with spaces or control characters, and text longer
/// than [`MAX_LINK_BYTES`] is shown but never opened.
pub fn link_target(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.len() > MAX_LINK_BYTES {
        return None;
    }
    if text.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    for scheme in ["https://", "http://"] {
        if let Some(rest) = lower.strip_prefix(scheme) {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            let host = host.rsplit('@').next().unwrap_or("");
            return (!host.is_empty() && !host.starts_with(':')).then(|| text.to_owned());
        }
    }
    if let Some(address) = lower.strip_prefix("mailto:") {
        let address = address.split('?').next().unwrap_or("");
        return is_address(address).then(|| text.to_owned());
    }
    is_address(text).then(|| format!("mailto:{text}"))
}

/// Reads typed or pasted text for a link column: empty text is null,
/// and text that [`link_target`] would not open is refused, so a link
/// column only takes links that open. A link is kept as typed.
pub fn parse_link(text: &str, spec: &ColumnSpec) -> Result<Value, ParseError> {
    if text.trim().is_empty() {
        return parse_value(text, spec);
    }
    match link_target(text) {
        Some(_) => Ok(Value::text(text.trim())),
        None => Err(ParseError { expected: spec.ty, text: text.chars().take(80).collect() }),
    }
}

/// The text a link cell shows: the link with its host's
/// internationalized labels decoded (`https://xn--bcher-kva.example/`
/// shows as `https://bücher.example/`), the domain of an address too.
/// Its plain text, edited, copied and opened, stays as written.
pub fn display_link(value: &Value, spec: &ColumnSpec) -> String {
    let shown = display_value(value, spec);
    if !shown.contains("xn--") && !shown.contains("XN--") && !shown.contains("Xn--") {
        return shown;
    }
    let lower = shown.to_ascii_lowercase();
    let scheme = ["https://", "http://", "mailto:"].into_iter().find(|s| lower.starts_with(s));
    let start = scheme.map_or(0, str::len);
    let end = shown[start..].find(['/', '?', '#']).map_or(shown.len(), |at| start + at);
    let authority = &shown[start..end];
    // The host is after any name and `@`, and before any port.
    let host_start = authority.rfind('@').map_or(0, |at| at + 1);
    let host = &authority[host_start..];
    let host_end = match host.rfind(':') {
        Some(at) if host[at + 1..].bytes().all(|b| b.is_ascii_digit()) => at,
        _ => host.len(),
    };
    let (from, to) = (start + host_start, start + host_start + host_end);
    format!("{}{}{}", &shown[..from], crate::idn::readable_host(&shown[from..to]), &shown[to..])
}

/// One `@` between a name and a domain with a dot in it, and nothing
/// that would make it a scheme or a path.
fn is_address(text: &str) -> bool {
    let Some((name, domain)) = text.split_once('@') else { return false };
    let plain = |part: &str| !part.contains(['@', ':', '/', '\\', '<', '>', '"']);
    !name.is_empty()
        && plain(name)
        && plain(domain)
        && domain.split('.').count() >= 2
        && domain.split('.').all(|label| !label.is_empty())
}

#[cfg(test)]
mod tests {
    use super::link_target;

    #[test]
    fn links_show_their_host_readable_and_read_only_links() {
        use grid_core::{ColumnSpec, ColumnType, Value};

        use super::{display_link, parse_link};
        let spec = ColumnSpec::new("l", "L", ColumnType::Text);
        let shown = |text: &str| display_link(&Value::text(text), &spec);
        assert_eq!(shown("https://xn--bcher-kva.example/a?b"), "https://bücher.example/a?b");
        assert_eq!(shown("http://me@xn--bcher-kva.example:8080"), "http://me@bücher.example:8080");
        assert_eq!(shown("ada@xn--bcher-kva.example"), "ada@bücher.example");
        assert_eq!(shown("https://example.org/xn--"), "https://example.org/xn--");
        assert_eq!(display_link(&Value::Null, &spec), "");
        assert_eq!(parse_link(" https://a.b ", &spec), Ok(Value::text("https://a.b")));
        assert_eq!(parse_link("", &spec), Ok(Value::Null));
        for refused in ["javascript:alert(1)", "two words", "x@y"] {
            assert!(parse_link(refused, &spec).is_err(), "{refused}");
        }
        let long = format!("https://a.b/{}", "x".repeat(1 << 20));
        assert!(parse_link(&long, &spec).is_err_and(|error| error.text.len() <= 80));
    }

    #[test]
    fn web_and_mail_links_open_and_others_do_not() {
        assert_eq!(link_target("https://a.b/c").as_deref(), Some("https://a.b/c"));
        assert_eq!(link_target(" HTTP://a.b ").as_deref(), Some("HTTP://a.b"));
        assert_eq!(link_target("x@y.z").as_deref(), Some("mailto:x@y.z"));
        assert_eq!(
            link_target("mailto:x@y.z?subject=hi").as_deref(),
            Some("mailto:x@y.z?subject=hi")
        );
        assert_eq!(
            link_target("https://bücher.example/").as_deref(),
            Some("https://bücher.example/")
        );
        for refused in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,hi",
            "https://",
            "https:///path",
            "http://a b",
            "x@y",
            "@y.z",
            "x@@y.z",
            "mailto:",
            "plain words",
            "",
        ] {
            assert_eq!(link_target(refused), None, "{refused}");
        }
        assert_eq!(link_target(&format!("https://a.b/{}", "x".repeat(1 << 20))), None);
    }
}
