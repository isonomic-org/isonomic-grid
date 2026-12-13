// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a long text is cut for painting, never inside a character as
//! the reader sees it.

/// Whether a character joins the one before it: combining marks,
/// variation selectors, skin tones, the zero-width joiner and tag
/// characters.
fn joins(c: char) -> bool {
    matches!(
        c as u32,
        0x0300..=0x036F
            | 0x0483..=0x0489
            | 0x0591..=0x05BD
            | 0x0610..=0x061A
            | 0x064B..=0x065F
            | 0x0E31..=0x0E3A
            | 0x1AB0..=0x1AFF
            | 0x1DC0..=0x1DFF
            | 0x200C..=0x200D
            | 0x20D0..=0x20FF
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
            | 0x1F3FB..=0x1F3FF
            | 0xE0020..=0xE007F
            | 0xE0100..=0xE01EF
    )
}

/// The byte length of the first `most` characters of `text`, moved on
/// past any marks that join the last one, and past the character a
/// zero-width joiner joins; `None` when the text has no more than
/// `most` characters. A paint cut there never splits an accent from its
/// letter or an emoji sequence.
pub fn painted_cut(text: &str, most: usize) -> Option<usize> {
    let (mut cut, _) = text.char_indices().nth(most)?;
    let mut rest = text[cut..].chars().peekable();
    let mut after_joiner = false;
    while let Some(&c) = rest.peek() {
        if !(joins(c) || after_joiner) {
            break;
        }
        after_joiner = c == '\u{200D}';
        cut += c.len_utf8();
        rest.next();
    }
    (cut < text.len()).then_some(cut)
}

#[cfg(test)]
mod tests {
    use super::painted_cut;

    #[test]
    fn a_cut_never_splits_a_letter_from_its_marks() {
        assert_eq!(painted_cut("abc", 3), None);
        assert_eq!(painted_cut("abcd", 3), Some(3));
        // "e" then a combining acute: the mark stays with its letter.
        let text = "abe\u{301}d";
        assert_eq!(painted_cut(text, 3), Some("abe\u{301}".len()));
        // A family emoji joined by zero-width joiners stays whole.
        let family = "x\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}y";
        assert_eq!(painted_cut(family, 2), Some(family.len() - 1));
        // A text that ends in the marks is not cut at all.
        assert_eq!(painted_cut("ae\u{301}\u{302}", 2), None);
    }
}
