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
//!
//! All rules that are specific to Korean share one classification of
//! characters into the classes of klreq's punctuation table.

use icu_properties::props::LineBreak;
use typst_library::text::FontInstance;

use super::linebreak::LINEBREAK_DATA;

/// The character classes of klreq's punctuation table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum Klass {
    /// cl1: Hangul opening parenthesis.
    OpenBracket,
    /// cl2: Hangul closing parenthesis.
    CloseBracket,
    /// cl4: Latin closing parenthesis. UAX #14 already forbids a break before
    /// it (LB13); the class makes the line-head rule explicit.
    LatinCloseParen,
    /// cl5: Hyphen symbols.
    Hyphen,
    /// cl6: Dividing punctuation marks.
    Dividing,
    /// cl7: Middle dots.
    MiddleDot,
    /// cl8: Period marks.
    Period,
    /// cl9: Commas.
    Comma,
    /// cl10: Inseparable characters.
    Inseparable,
    /// cl11: Ditto mark.
    Ditto,
    /// cl12: Prolonged sound mark.
    Prolonged,
    /// cl13: Prefixed abbreviations.
    Prefix,
    /// cl14: Postfixed abbreviations.
    Suffix,
    /// cl15: The ideographic space.
    IdeographicSpace,
    /// Arabic and Hanja numerals (klreq 7.1.4).
    Numeral,
    /// Everything else.
    Other,
}

impl Klass {
    /// Whether this is a period or comma mark, after which a line break stays
    /// allowed.
    fn is_mark(self) -> bool {
        matches!(self, Klass::Period | Klass::Comma)
    }
}

/// The class of a character in klreq's punctuation table.
fn classify(c: char) -> Klass {
    match c {
        '（' | '｛' | '［' | '〔' | '《' | '「' | '『' | '‘' | '“' => Klass::OpenBracket,
        '）' | '｝' | '］' | '〕' | '》' | '」' | '』' | '’' | '”' => Klass::CloseBracket,
        ')' | ']' | '}' => Klass::LatinCloseParen,
        '‐' | '-' | '—' | '―' | '〜' | '～' => Klass::Hyphen,
        '？' | '！' => Klass::Dividing,
        '·' | ':' | ';' | '：' | '；' | '・' => Klass::MiddleDot,
        '.' | '。' | '．' | '\u{FF61}' => Klass::Period,
        ',' | '、' | '，' | '\u{FF64}' => Klass::Comma,
        '…' | '‥' => Klass::Inseparable,
        '〃' => Klass::Ditto,
        'ー' => Klass::Prolonged,
        '$' | '¥' | '₩' => Klass::Prefix,
        '%' | '℃' | '℉' => Klass::Suffix,
        '\u{3000}' => Klass::IdeographicSpace,
        _ if c.is_numeric() => Klass::Numeral,
        _ => Klass::Other,
    }
}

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
pub(super) fn no_line_start(c: char) -> bool {
    matches!(
        classify(c),
        Klass::CloseBracket
            | Klass::LatinCloseParen
            | Klass::Hyphen
            | Klass::Dividing
            | Klass::MiddleDot
            | Klass::Period
            | Klass::Comma
            | Klass::Ditto
            | Klass::Prolonged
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
            !classify(c).is_mark()
        }
        // Postfix symbols (`50%가`), inseparable characters (`글쎄…라고`) and
        // symbols (`서울/부산행`).
        LineBreak::PostfixNumeric | LineBreak::Inseparable | LineBreak::BreakSymbols => true,
        _ => false,
    }
}

/// Whether the inter-character width between `before` and `after` may not be
/// widened when a Korean line is adjusted (klreq 7.2.2).
///
/// This is done so that characters and symbols that belong together stay
/// grouped as one word.
pub(super) fn no_widen_between(before: char, after: char) -> bool {
    /// The classes that may not be widened apart from their neighbors.
    const ADJACENT: [Klass; 8] = [
        Klass::OpenBracket,
        Klass::CloseBracket,
        Klass::Period,
        Klass::Comma,
        Klass::MiddleDot,
        Klass::Dividing,
        Klass::Hyphen,
        Klass::IdeographicSpace,
    ];

    let (a, b) = (classify(before), classify(after));

    // klreq 7.2.2: Before and after parentheses, periods, commas, middle dots,
    // dividing punctuation marks, hyphens and fullwidth spaces.
    if ADJACENT.contains(&a) || ADJACENT.contains(&b) {
        return true;
    }

    // The cases of klreq 7.1.4: Sequences of ellipses, numerals and numerals
    // with their prefix or suffix symbols. Sequences of em dashes are covered
    // by the hyphen class above.
    (a == Klass::Inseparable && b == Klass::Inseparable)
        || (a == Klass::Numeral && b == Klass::Numeral)
        || (a == Klass::Prefix && b == Klass::Numeral)
        || (a == Klass::Numeral && b == Klass::Suffix)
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
    fn test_classify() {
        assert_eq!(classify('（'), Klass::OpenBracket);
        assert_eq!(classify('」'), Klass::CloseBracket);
        assert_eq!(classify(')'), Klass::LatinCloseParen);
        assert_eq!(classify('—'), Klass::Hyphen);
        assert_eq!(classify('！'), Klass::Dividing);
        assert_eq!(classify('·'), Klass::MiddleDot);
        assert_eq!(classify('。'), Klass::Period);
        assert_eq!(classify('、'), Klass::Comma);
        assert_eq!(classify('…'), Klass::Inseparable);
        assert_eq!(classify('〃'), Klass::Ditto);
        assert_eq!(classify('ー'), Klass::Prolonged);
        assert_eq!(classify('₩'), Klass::Prefix);
        assert_eq!(classify('℃'), Klass::Suffix);
        assert_eq!(classify('\u{3000}'), Klass::IdeographicSpace);
        assert_eq!(classify('7'), Klass::Numeral);
        assert_eq!(classify('한'), Klass::Other);
    }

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
        for c in [
            '）', '」', '』', '”', ')', ']', '}', '—', '―', '·', '〃', '？', '！', '：', '；',
            '。', '、', ',', '.', 'ー',
        ] {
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
