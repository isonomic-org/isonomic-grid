// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Internationalized domain names shown in their readable form: each
//! `xn--` label of a host decoded from punycode (RFC 3492).

const BASE: u32 = 36;
const T_MIN: u32 = 1;
const T_MAX: u32 = 26;
const SKEW: u32 = 38;
const DAMP: u32 = 700;
const INITIAL_BIAS: u32 = 72;
const INITIAL_N: u32 = 128;

/// The longest label decoded, in bytes; DNS allows 63.
const MOST_LABEL_BYTES: usize = 63;

fn adapt(delta: u32, points: u32, first: bool) -> u32 {
    let mut delta = if first { delta / DAMP } else { delta / 2 };
    delta += delta / points;
    let mut k = 0;
    while delta > ((BASE - T_MIN) * T_MAX) / 2 {
        delta /= BASE - T_MIN;
        k += BASE;
    }
    k + (BASE - T_MIN + 1) * delta / (delta + SKEW)
}

fn digit(byte: u8) -> Option<u32> {
    match byte {
        b'0'..=b'9' => Some(u32::from(byte - b'0') + 26),
        b'a'..=b'z' => Some(u32::from(byte - b'a')),
        b'A'..=b'Z' => Some(u32::from(byte - b'A')),
        _ => None,
    }
}

/// Decodes the punycode after `xn--`; `None` for anything malformed,
/// overflowing, decoding to plain ASCII or to control characters.
fn decode(code: &str) -> Option<String> {
    if code.len() > MOST_LABEL_BYTES || !code.is_ascii() {
        return None;
    }
    let (basic, rest) = match code.rfind('-') {
        Some(at) => (&code[..at], &code[at + 1..]),
        None => ("", code),
    };
    let mut out: Vec<char> = basic.chars().collect();
    let (mut n, mut i, mut bias) = (INITIAL_N, 0u32, INITIAL_BIAS);
    let mut bytes = rest.bytes().peekable();
    while bytes.peek().is_some() {
        let old = i;
        let (mut weight, mut k) = (1u32, BASE);
        loop {
            let d = digit(bytes.next()?)?;
            i = i.checked_add(d.checked_mul(weight)?)?;
            let t = if k <= bias {
                T_MIN
            } else if k >= bias + T_MAX {
                T_MAX
            } else {
                k - bias
            };
            if d < t {
                break;
            }
            weight = weight.checked_mul(BASE - t)?;
            k += BASE;
        }
        let points = u32::try_from(out.len() + 1).ok()?;
        bias = adapt(i - old, points, old == 0);
        n = n.checked_add(i / points)?;
        i %= points;
        let at = usize::try_from(i).ok()?;
        out.insert(at, char::from_u32(n)?);
        i += 1;
    }
    // A label that decodes to control characters or spaces is not a
    // name anyone would read; it is kept as written.
    let readable = out.iter().all(|c| !c.is_control() && !c.is_whitespace());
    (readable && out.iter().any(|c| !c.is_ascii())).then(|| out.into_iter().collect())
}

/// A host with each `xn--` label shown decoded: `xn--bcher-kva.example`
/// shows as `bücher.example`. A label that does not decode is kept as
/// written.
pub fn readable_host(host: &str) -> String {
    let labels = host.split('.').map(|label| {
        let lower = label.get(..4).map(str::to_ascii_lowercase);
        match lower.as_deref() {
            // Hosts are not case-sensitive; a decoded label is shown
            // in lower case.
            Some("xn--") => {
                decode(&label[4..].to_ascii_lowercase()).unwrap_or_else(|| label.to_owned())
            }
            _ => label.to_owned(),
        }
    });
    labels.collect::<Vec<_>>().join(".")
}

#[cfg(test)]
mod tests {
    use super::readable_host;

    #[test]
    fn punycode_labels_decode_and_others_stay() {
        assert_eq!(readable_host("xn--bcher-kva.example"), "bücher.example");
        assert_eq!(readable_host("www.XN--MNCHEN-3YA.de"), "www.münchen.de");
        assert_eq!(readable_host("xn--fiqs8s.cn"), "中国.cn");
        assert_eq!(readable_host("xn--ls8h.la"), "💩.la");
        assert_eq!(readable_host("example.org"), "example.org");
        // Malformed or overflowing codes are kept as written.
        for kept in ["xn--.a", "xn--99999999999999.b", "xn--a-!.c", "xn--abc"] {
            assert_eq!(readable_host(kept), kept, "{kept}");
        }
        assert_eq!(readable_host(&format!("xn--{}", "z".repeat(200))).len(), 204);
    }
}
