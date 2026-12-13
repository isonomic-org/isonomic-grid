// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which link texts may be opened, and as what.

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
