//! Korean text layout.
//!
//! Korean is written with spaces between its words (어절), but a line may also
//! be broken between any two Hangul syllables or Hanja (글자 단위). The
//! Requirements for Korean Text Layout (klreq) specify which punctuation may
//! not be split off from a word, how fullwidth punctuation sits within its
//! character frame, which punctuation marks vertical writing uses and where
//! line adjustment may not widen the inter-character width.
//!
//! - Line breaking: klreq 7.1, and the CSS WG issue that `word-break:
//!   keep-all` is too specific to provide correct Korean line breaking
//!   (<https://github.com/w3c/csswg-drafts/issues/14627>).
//! - Punctuation: klreq 4.1.2 (letter face position in the character frame),
//!   6.1.2 and 6.1.3 (punctuation marks per writing direction).
//! - Justification: klreq 7.2.2 (restrictions on inter-character width
//!   adjustment).

use icu_properties::props::LineBreak;
use typst_library::text::FontInstance;

use super::linebreak::LINEBREAK_DATA;

/// Whether the character is a Hangul syllable or a Hanja, i.e. a character
/// that Korean line breaking treats as part of a word. CSS WG issue #14627
/// reclassifies both as `AL`.
pub(super) fn is_letter(c: char) -> bool {
    matches!(
        LINEBREAK_DATA.get(c),
        LineBreak::H2 | LineBreak::H3 | LineBreak::Ideographic
    )
}

/// Whether the character is a typographic letter unit, i.e. a character
/// between which `word-break: keep-all` suppresses implicit break
/// opportunities (CSS Text 3 §5.2). Hangul is treated like Latin.
pub(super) fn is_letter_unit(c: char) -> bool {
    matches!(
        LINEBREAK_DATA.get(c),
        LineBreak::Alphabetic
            | LineBreak::HebrewLetter
            | LineBreak::Numeric
            | LineBreak::Ambiguous
            | LineBreak::Ideographic
            | LineBreak::H2
            | LineBreak::H3
    )
}

/// Whether the character may not start a line in Korean text (klreq 7.1.2).
///
/// The default line breaking rules already forbid a break before closing
/// punctuation, exclamation marks, non-starters, infix separators and symbols.
/// This adds the characters that klreq lists but UAX #14 leaves breakable: the
/// em dash (cl5), the middle dot (cl7) and the ditto mark (cl11).
pub(super) fn no_line_start(c: char) -> bool {
    matches!(
        c,
        // cl2: Closing parentheses and quotation marks.
        '）' | '｝' | '］' | '〕' | '》' | '」' | '』' | '’' | '”'
            | ')' | '}' | ']'
        // cl5: Hyphen symbols.
        | '‐' | '-' | '—' | '―' | '〜' | '～'
        // cl6: Dividing punctuation marks.
        | '？' | '！'
        // cl7: Middle dots.
        | '·' | ':' | ';' | '：' | '；'
        // cl8, cl9: Periods and commas.
        | '.' | '。' | '．' | '、' | ',' | '，'
        // cl11: Ditto mark. cl12: Prolonged sound mark.
        | '〃' | 'ー'
        // Halfwidth forms.
        | '\u{FF61}' | '\u{FF64}'
    )
}

/// Whether a line break after `c` would split punctuation or a symbol off from
/// the Hangul or Hanja that follows it (CSS WG issue #14627).
pub(super) fn attached_to_next(c: char) -> bool {
    match LINEBREAK_DATA.get(c) {
        // Closing brackets and quotation marks: `)는`, `』를`, `”라고`. The
        // periods and commas share the class of the closing brackets, but a
        // break after them stays allowed.
        LineBreak::ClosePunctuation | LineBreak::CloseParenthesis | LineBreak::Quotation => {
            !is_mark(c)
        }
        // Postfix symbols (`50%가`), inseparable characters (`글쎄…라고`) and
        // symbols (`서울/부산행`).
        LineBreak::PostfixNumeric | LineBreak::Inseparable | LineBreak::BreakSymbols => true,
        _ => false,
    }
}

/// Whether the character is a period or comma mark (klreq cl8, cl9).
pub(super) fn is_mark(c: char) -> bool {
    matches!(c, '.' | '。' | '．' | '、' | ',' | '，' | '\u{FF61}' | '\u{FF64}')
}

/// Whether the character is a Hangul opening or closing parenthesis (klreq
/// cl1, cl2).
pub(super) fn is_bracket(c: char) -> bool {
    matches!(
        c,
        '（' | '｛' | '［' | '〔' | '《' | '「' | '『' | '‘' | '“'
            | '）' | '｝' | '］' | '〕' | '》' | '」' | '』' | '’' | '”'
    )
}

/// Whether the character is a middle dot (klreq cl7).
pub(super) fn is_middle_dot(c: char) -> bool {
    matches!(c, '·' | ':' | ';' | '：' | '；' | '・')
}

/// Whether the character is a dividing punctuation mark (klreq cl6).
pub(super) fn is_dividing(c: char) -> bool {
    matches!(c, '？' | '！')
}

/// Whether the character is a hyphen symbol (klreq cl5).
pub(super) fn is_hyphen(c: char) -> bool {
    matches!(c, '‐' | '-' | '—' | '―' | '〜' | '～')
}

/// Whether the inter-character width between `before` and `after` may not be
/// widened when a Korean line is adjusted (klreq 7.2.2).
///
/// This is done so that characters and symbols that belong together stay
/// grouped as one word.
pub(super) fn no_widen_between(before: char, after: char) -> bool {
    // Before and after parentheses, periods, commas, middle dots, dividing
    // punctuation marks, hyphens and fullwidth spaces.
    if is_bracket(before)
        || is_bracket(after)
        || is_mark(before)
        || is_mark(after)
        || is_middle_dot(before)
        || is_middle_dot(after)
        || is_dividing(before)
        || is_dividing(after)
        || is_hyphen(before)
        || is_hyphen(after)
        || before == '\u{3000}'
        || after == '\u{3000}'
    {
        return true;
    }

    // The cases of klreq 7.1.4: Sequences of em dashes and ellipses, numerals
    // and numerals with their prefix or suffix symbols.
    let inseparable = |c: char| matches!(c, '—' | '―' | '…' | '‥');
    let numeral = |c: char| c.is_numeric();
    let prefix = |c: char| matches!(c, '$' | '¥' | '₩');
    let suffix = |c: char| matches!(c, '%' | '℃' | '℉');

    (inseparable(before) && inseparable(after))
        || (numeral(before) && numeral(after))
        || (prefix(before) && numeral(after))
        || (numeral(before) && suffix(after))
}

/// The character that Korean vertical writing uses instead of `c` (klreq
/// 6.1.2, 6.1.3).
fn substitute_char(c: char) -> Option<char> {
    Some(match c {
        // Vertical writing uses the ideographic comma and full stop, while
        // horizontal writing uses the halfwidth or fullwidth Latin ones.
        ',' => '、',
        '.' => '。',
        '\u{FF0C}' => '、',
        '\u{FF0E}' => '。',
        // Vertical writing uses the corner brackets instead of the curly
        // quotation marks.
        '\u{201C}' => '「',
        '\u{201D}' => '」',
        '\u{2018}' => '『',
        '\u{2019}' => '』',
        _ => return None,
    })
}

/// Whether the character at byte offset `i` in `text` is substituted in Korean
/// vertical writing.
fn substitute_at(text: &str, i: usize, c: char, sideways: bool) -> Option<char> {
    let new = substitute_char(c)?;
    let prev = text[..i].chars().next_back();
    let next = text[i + c.len_utf8()..].chars().next();
    let latin = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphabetic());
    let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());

    match c {
        // The halfwidth marks are only substituted in upright text: Within a
        // rotated Latin word they stay as they are. Decimal points and
        // thousands separators are not sentence punctuation, and neither is a
        // mark that belongs to a Latin phrase.
        ',' | '.'
            if sideways || latin(prev) || latin(next) || (digit(prev) && digit(next)) =>
        {
            None
        }
        // An apostrophe within a Latin word stays one.
        '\u{2018}' | '\u{2019}' if latin(prev) && latin(next) => None,
        _ => Some(new),
    }
}

/// A text in which some characters were substituted, with the mapping from byte
/// offsets in the new text back to offsets in the original one.
pub(super) struct Substituted {
    text: String,
    offsets: Vec<usize>,
}

impl Substituted {
    /// The substituted text.
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// The offset in the original text that corresponds to `offset` in the
    /// substituted text.
    pub(super) fn map(&self, offset: usize) -> usize {
        self.offsets
            .get(offset)
            .copied()
            .unwrap_or_else(|| self.offsets[self.offsets.len() - 1])
    }
}

/// Substitutes the punctuation marks that Korean vertical writing uses (klreq
/// 6.1.2, 6.1.3).
///
/// A character is only substituted if the font provides a glyph for the
/// replacement. The substitution happens before shaping, so that the font's
/// vertical alternates apply to the substituted characters.
pub(super) fn substitute(
    text: &str,
    font: &FontInstance,
    sideways: bool,
) -> Option<Substituted> {
    if !text.chars().any(|c| substitute_char(c).is_some()) {
        return None;
    }

    let mut new_text = String::with_capacity(text.len());
    let mut offsets = Vec::with_capacity(text.len() + 1);
    for (i, c) in text.char_indices() {
        let new = substitute_at(text, i, c, sideways)
            .filter(|&new| font.ttf().glyph_index(new).is_some());
        let start = new_text.len();
        new_text.push(new.unwrap_or(c));
        for k in start..new_text.len() {
            // Every byte of a substituted character maps to the start of the
            // original one.
            offsets.push(if new.is_some() { i } else { i + (k - start) });
        }
    }
    offsets.push(text.len());

    if new_text == text {
        return None;
    }

    Some(Substituted { text: new_text, offsets })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_letter() {
        for c in ['한', '글', '漢', '字'] {
            assert!(is_letter(c), "{c:?} should be a Korean letter");
        }
        for c in ['a', '1', '(', '。', '·'] {
            assert!(!is_letter(c), "{c:?} should not be a Korean letter");
        }
    }

    #[test]
    fn test_no_line_start() {
        // klreq 7.1.2: The characters that UAX #14 leaves breakable.
        for c in ['—', '―', '·', '〃'] {
            assert!(no_line_start(c), "{c:?} may not start a line");
        }
        // The other ones are already covered by the default rules.
        for c in ['）', '」', '』', '”', '？', '！', '：', '；', '。', '、', ',', '.', 'ー'] {
            assert!(no_line_start(c), "{c:?} may not start a line");
        }
        // Opening parentheses and letters may start a line.
        for c in ['（', '「', '『', '“', '한', 'a'] {
            assert!(!no_line_start(c), "{c:?} may start a line");
        }
    }

    #[test]
    fn test_attached_to_next() {
        // CSS WG issue #14627.
        for c in [')', '）', '」', '』', '》', '”', '%', '℃', '…', '‥', '/'] {
            assert!(attached_to_next(c), "{c:?} stays attached to the next letter");
        }
        // A break after a wide comma, period, colon or semicolon stays allowed.
        for c in ['、', '。', '，', '．', '：', '；', ',', '.', ':', ';'] {
            assert!(!attached_to_next(c), "a break after {c:?} is allowed");
        }
        for c in ['한', 'a', '1', '（', '「'] {
            assert!(!attached_to_next(c), "{c:?} does not attach to the next letter");
        }
    }

    #[test]
    fn test_no_widen_between() {
        // klreq 7.2.2: Before and after brackets, marks, middle dots, dividing
        // punctuation, hyphens and fullwidth spaces.
        for (before, after) in [
            ('한', '（'), ('）', '한'), ('한', '。'), ('。', '한'), ('한', '·'),
            ('·', '한'), ('한', '？'), ('？', '한'), ('한', '-'), ('-', '한'),
            ('한', '\u{3000}'), ('\u{3000}', '한'),
        ] {
            assert!(
                no_widen_between(before, after),
                "{before:?} {after:?} may not be widened apart"
            );
        }

        // klreq 7.1.4: Sequences of em dashes and ellipses, numerals and
        // numerals with their prefix or suffix symbols.
        for (before, after) in [
            ('—', '—'), ('…', '…'), ('1', '2'), ('$', '5'), ('5', '%'),
        ] {
            assert!(
                no_widen_between(before, after),
                "{before:?} {after:?} may not be widened apart"
            );
        }

        // Ordinary gaps between Hangul syllables may be widened.
        for (before, after) in [('한', '글'), ('한', 'a'), ('한', '1'), ('a', 'b')] {
            assert!(
                !no_widen_between(before, after),
                "{before:?} {after:?} may be widened apart"
            );
        }
    }

    #[test]
    fn test_substitute_char() {
        assert_eq!(substitute_char(','), Some('、'));
        assert_eq!(substitute_char('.'), Some('。'));
        assert_eq!(substitute_char('\u{FF0C}'), Some('、'));
        assert_eq!(substitute_char('\u{FF0E}'), Some('。'));
        assert_eq!(substitute_char('\u{201C}'), Some('「'));
        assert_eq!(substitute_char('\u{201D}'), Some('」'));
        assert_eq!(substitute_char('\u{2018}'), Some('『'));
        assert_eq!(substitute_char('\u{2019}'), Some('』'));
        assert_eq!(substitute_char('한'), None);
        assert_eq!(substitute_char('。'), None);
    }

    #[test]
    fn test_substitute_at() {
        // Sentence punctuation after Hangul is substituted.
        assert_eq!(substitute_at("서울,부산", 6, ',', false), Some('、'));
        assert_eq!(substitute_at("서울.부산", 6, '.', false), Some('。'));
        assert_eq!(substitute_at("“안녕”", 0, '\u{201C}', false), Some('「'));

        // Decimal points and thousands separators are not sentence punctuation.
        assert_eq!(substitute_at("3.14", 1, '.', false), None);
        assert_eq!(substitute_at("1,234", 1, ',', false), None);

        // Punctuation of a Latin phrase stays as it is.
        assert_eq!(substitute_at("abc, def", 3, ',', false), None);
        assert_eq!(substitute_at("don’t", 3, '\u{2019}', false), None);

        // Within a rotated run, the halfwidth marks stay as they are.
        assert_eq!(substitute_at("서울,부산", 6, ',', true), None);
        assert_eq!(substitute_at("“안녕”", 0, '\u{201C}', true), Some('「'));
    }
}
