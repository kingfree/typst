//! Vertical writing mode.
//!
//! In vertical writing mode, the inline layout keeps working in a transposed
//! coordinate system: `x` runs along the line (downwards on the page) and `y`
//! is the cross axis (positive towards the left of the page). Line breaking,
//! justification and punctuation adjustment are reused unchanged. Only when a
//! run's frame is built is the result rotated into place: Upright glyphs are
//! emitted as text items that advance downwards, wrapped in a group that is
//! rotated by 90° counter-clockwise. The page-level layout rotates the whole
//! region by 90° clockwise (see `pages/run.rs`), so the glyphs end up upright
//! while lines run from top to bottom and progress from right to left.

use std::ops::Range;

use az::SaturatingAs;
use ttf_parser::GlyphId;
use typst_library::engine::Engine;
use typst_library::layout::{
    Abs, Em, Frame, FrameItem, GroupItem, Point, Ratio, Size, Transform,
};
use typst_library::text::{
    CombineUpright, FontInstance, Glyph, TextElem, TextItem, WritingMode,
    is_default_ignorable,
};
use typst_utils::SliceExt;
use unicode_bidi::BidiClass;

use super::deco::{Placement, decorate_vertical};
use super::shaping::{CjkPunctStyle, ShapedGlyph, ShapedText};
use super::SpanMapper;
use crate::flow::{flip_y_transform, mirror_transform};
use crate::modifiers::FrameModifyText;

/// How a character is set in vertical writing mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(super) enum Orientation {
    /// Regular horizontal text.
    Horizontal,
    /// Upright text in vertical writing mode.
    Upright,
    /// Text that is rotated sideways in vertical writing mode.
    Sideways,
    /// A run of halfwidth characters that is set upright in a single em box
    /// (縦中横).
    Combined,
}

/// Whether a character is set upright in vertical writing mode.
///
/// This covers the CJK scripts and everything that is fullwidth in CJK fonts,
/// plus whitespace, which neither stands upright nor is rotated.
pub(super) fn is_upright(c: char) -> bool {
    matches!(c,
        '\u{2E80}'..='\u{2FFF}' // CJK radicals, Kangxi radicals, ideographic description
        | '\u{3000}'..='\u{303F}' // CJK symbols and punctuation
        | '\u{3040}'..='\u{30FF}' // Hiragana and Katakana
        | '\u{3100}'..='\u{312F}' // Bopomofo
        | '\u{02EA}'..='\u{02EB}' // Bopomofo tone modifiers
        | '\u{1100}'..='\u{11FF}' // Hangul Jamo (conjoining)
        | '\u{3130}'..='\u{318F}' // Hangul compatibility jamo
        | '\u{3190}'..='\u{31FF}' // Kanbun, enclosed CJK, kana extensions
        | '\u{3200}'..='\u{33FF}' // Enclosed CJK, CJK compatibility
        | '\u{3400}'..='\u{4DBF}' // CJK unified ideographs extension A
        | '\u{4E00}'..='\u{9FFF}' // CJK unified ideographs
        | '\u{A000}'..='\u{A4CF}' // Yi
        | '\u{A960}'..='\u{A97F}' // Hangul Jamo Extended-A
        | '\u{AC00}'..='\u{D7AF}' // Hangul syllables
        | '\u{D7B0}'..='\u{D7FF}' // Hangul Jamo Extended-B
        | '\u{F900}'..='\u{FAFF}' // CJK compatibility ideographs
        | '\u{FE10}'..='\u{FE1F}' // Vertical forms
        | '\u{FE30}'..='\u{FE4F}' // CJK compatibility forms
        | '\u{FE50}'..='\u{FE6F}' // Small form variants
        | '\u{FF00}'..='\u{FFEF}' // Halfwidth and fullwidth forms
        | '\u{16FE0}'..='\u{16FF6}' // Iteration marks, Vietnamese reading marks
        | '\u{17000}'..='\u{187FF}' // Tangut
        | '\u{18800}'..='\u{18AFF}' // Tangut Components
        | '\u{18B00}'..='\u{18CFF}' // Khitan Small Script
        | '\u{18D00}'..='\u{18DFF}' // Tangut Supplement, Tangut Components Supplement
        | '\u{18E00}'..='\u{191DF}' // Jurchen, Jurchen Radicals
        | '\u{1AFF0}'..='\u{1B16F}' // Kana Extended-B, Kana Supplement, Kana Extended-A, Small Kana Extension
        | '\u{1B170}'..='\u{1B2FF}' // Nushu
        | '\u{1D300}'..='\u{1D35F}' // Tai Xuan Jing symbols
        | '\u{1F200}'..='\u{1F2FF}' // Enclosed Ideographic Supplement
        | '\u{20000}'..='\u{3FFFF}' // CJK unified ideographs extensions B to G
        | '\u{4DC0}'..='\u{4DFF}' // Yijing hexagram symbols
        // Punctuation that is fullwidth in CJK fonts.
        | '\u{00B7}'
        | '\u{2014}'
        | '\u{2015}'
        | '\u{2018}'
        | '\u{2019}'
        | '\u{201C}'
        | '\u{201D}'
        | '\u{2020}'
        | '\u{2021}'
        | '\u{2026}'
        | '\u{2030}'
        | '\u{203B}'
    ) || c.is_whitespace()
}

/// Determines how the character at the given byte index is set in vertical
/// writing mode.
///
/// CJK characters are set upright. Other characters are rotated sideways if
/// they are adjacent to another such character (i.e. if they are part of a
/// word or a number of two or more characters) and set upright otherwise.
/// With `rotate_all`, every non-upright character is rotated sideways, even
/// when isolated; this is what Vietnamese needs, as its words must stay
/// intact.
///
/// `spacing` holds the byte offsets of the spacing items (`h()`, indents and
/// fractional spacing) in `text`, sorted ascending. They stand in for a space
/// in the full paragraph text, but unlike a real space they are a layout
/// adjustment rather than a word boundary, so they are skipped when looking at
/// the neighbours — otherwise an `h()` inside a word splits it into an upright
/// and a sideways run.
pub(super) fn orientation_at(
    text: &str,
    i: usize,
    rotate_all: bool,
    spacing: &[usize],
) -> Orientation {
    let Some(c) = text[i..].chars().next() else { return Orientation::Upright };
    if is_upright(c) || is_default_ignorable(c) {
        return Orientation::Upright;
    }
    if rotate_all || is_rotated_vertical(c) || is_rtl(c) {
        return Orientation::Sideways;
    }

    // Default-ignorable characters (zero-width space, BiDi controls, …) and
    // spacing items do not take part in the decision.
    let relevant = |idx: usize, c: char| {
        !is_default_ignorable(c) && spacing.binary_search(&idx).is_err()
    };
    let before = text[..i]
        .char_indices()
        .rev()
        .find(|&(idx, c)| relevant(idx, c))
        .is_some_and(|(_, c)| !is_upright(c));
    let after = text[i + c.len_utf8()..]
        .char_indices()
        .find(|&(idx, c)| relevant(i + c.len_utf8() + idx, c))
        .is_some_and(|(_, c)| !is_upright(c));

    match before || after {
        true => Orientation::Sideways,
        false => Orientation::Upright,
    }
}

/// The orientation of each character in `text[range]` in vertical writing
/// mode, as pairs of byte offset and orientation.
///
/// With `text.combine-upright`, runs of two to `max` halfwidth characters are
/// combined into a single em box (縦中横) instead of being rotated sideways.
pub(super) fn orientations(
    text: &str,
    range: Range<usize>,
    rotate_all: bool,
    combine: CombineUpright,
    max: usize,
    spacing: &[usize],
) -> Vec<(usize, Orientation)> {
    let chars: Vec<(usize, char)> = text[range.clone()]
        .char_indices()
        .map(|(i, c)| (range.start + i, c))
        .collect();
    let mut orientations: Vec<Orientation> = chars
        .iter()
        .map(|&(i, _)| orientation_at(text, i, rotate_all, spacing))
        .collect();

    if !matches!(combine, CombineUpright::None) && max >= 2 {
        let eligible = |c: char| match combine {
            // The decimal point and the thousands separator belong to the run,
            // so that `3.14` and `1,234` are not split into `3` + `14`.
            CombineUpright::Digits => c.is_ascii_digit() || matches!(c, '.' | ','),
            // Scripts that are always sideways (Mongolian, Phags-pa) are
            // written vertically in their fonts; they are never combined.
            CombineUpright::All => {
                !is_upright(c) && !is_rotated_vertical(c) && !c.is_whitespace()
            }
            CombineUpright::None => false,
        };

        let mut start = 0;
        while start < chars.len() {
            if !eligible(chars[start].1) {
                start += 1;
                continue;
            }
            let mut end = start + 1;
            while end < chars.len() && eligible(chars[end].1) {
                end += 1;
            }

            // A digit run has to start and end with a digit.
            let (mut from, mut to) = (start, end);
            if matches!(combine, CombineUpright::Digits) {
                while from < to && !chars[from].1.is_ascii_digit() {
                    from += 1;
                }
                while to > from && !chars[to - 1].1.is_ascii_digit() {
                    to -= 1;
                }
            }

            if (2..=max).contains(&(to - from)) {
                for o in &mut orientations[from..to] {
                    *o = Orientation::Combined;
                }
            }
            start = end;
        }
    }

    chars
        .iter()
        .map(|&(i, _)| range.start + i)
        .zip(orientations)
        .collect()
}

/// Whether the character belongs to a right-to-left script.
///
/// CSS `text-orientation: mixed` typesets the characters of horizontal
/// scripts sideways, "as if in a horizontal layout, but rotated 90° clockwise".
/// For right-to-left scripts this is not optional: Their glyphs are contextual
/// and mirrored, so even an isolated letter must not be set upright.
pub(super) fn is_rtl(c: char) -> bool {
    matches!(unicode_bidi::bidi_class(c), BidiClass::R | BidiClass::AL)
}

/// Whether a character is always rotated sideways in vertical writing mode.
///
/// These scripts are written vertically in their fonts' native orientation, so
/// in horizontal layout they lie on their side (UCD `VerticalOrientation` = R).
/// The 90° clockwise rotation that a sideways run receives from the page-level
/// rotation restores their native orientation. They must be rotated even when
/// isolated, which is why they do not consult their neighbors.
pub(super) fn is_rotated_vertical(c: char) -> bool {
    matches!(c,
        '\u{1800}'..='\u{18AF}'   // Mongolian (also used for Manchu)
        | '\u{11660}'..='\u{1166C}' // Mongolian Supplement
        | '\u{A840}'..='\u{A87F}'  // Phags-pa
    )
}

/// Whether a character that is set upright by default has a glyph that is rotated by 90° in
/// vertical writing mode (UCD `VerticalOrientation = R` or `Tr`).
///
/// These characters are upright in the sense that they are not part of a sideways run, but their
/// glyphs are rotated in vertical text: brackets, dashes, ellipses, quotation marks, the prolonged
/// sound mark and so on. Fonts provide the rotated glyphs through the `vert` feature; if a font
/// does not, the layout has to rotate them itself (see [`needs_rotation_fallback`]).
///
/// The list is the intersection of `VerticalOrientation = R`/`Tr` with the characters that
/// [`is_upright`] covers, as of Unicode 18 (`tools/vo-intersect.py` regenerates it). The
/// vertical presentation forms (U+FE41..U+FE44, U+FE47, U+FE48) are `U` and stay upright.
pub(super) fn is_rotated_upright(c: char) -> bool {
    matches!(c,
        '\u{00B7}'                  // Middle dot
        | '\u{2014}'..='\u{2015}'   // Em dash, horizontal bar
        | '\u{2018}'..='\u{201D}'   // Curly quotation marks
        | '\u{2026}'                // Horizontal ellipsis
        | '\u{3008}'..='\u{3011}'   // 〈〉《》「」『』【】
        | '\u{3014}'..='\u{301F}'   // 〔〕〖〗〘〙〚〛
        | '\u{3030}'                // Wavy dash
        | '\u{30A0}'                // Katakana-hiragana double hyphen
        | '\u{30FC}'                // Prolonged sound mark
        | '\u{FE49}'..='\u{FE4F}'   // Dashed overline, centreline overline, wavy overline
        | '\u{FE58}'..='\u{FE5E}'   // Small em dash, small parentheses, small brackets
        | '\u{FE63}'..='\u{FE66}'   // Small hyphen-minus, small less-than/greater-than
        | '\u{FF08}'..='\u{FF09}'   // Fullwidth parentheses
        | '\u{FF0D}'                // Fullwidth hyphen-minus
        | '\u{FF1A}'..='\u{FF1E}'   // Fullwidth colon, semicolon, less-than, equals, greater-than
        | '\u{FF3B}'                // Fullwidth left square bracket
        | '\u{FF3D}'                // Fullwidth right square bracket
        | '\u{FF3F}'                // Fullwidth low line
        | '\u{FF5B}'..='\u{FF60}'   // Fullwidth curly brackets, vertical line, tilde, white parens
        | '\u{FF61}'..='\u{FFBE}'   // Halfwidth punctuation and katakana
        | '\u{FFC2}'..='\u{FFC7}'   // Halfwidth Hangul letters
        | '\u{FFCA}'..='\u{FFCF}'   // Halfwidth Hangul letters
        | '\u{FFD2}'..='\u{FFD7}'   // Halfwidth Hangul letters
        | '\u{FFDA}'..='\u{FFDC}'   // Halfwidth Hangul letters
        | '\u{FFE3}'                // Fullwidth macron
        | '\u{FFE8}'..='\u{FFEE}'   // Halfwidth forms
    )
}

/// Whether an upright glyph has to be rotated because the font does not provide a vertical form
/// for it.
///
/// Fonts provide rotated glyphs for characters with `VerticalOrientation = R`/`Tr` through the
/// `vert` feature. If shaping with a top-to-bottom direction produced the font's default glyph
/// for the character, no substitution took place and the layout has to rotate the glyph itself by
/// setting it sideways.
///
/// The fullwidth colon and semicolon are an exception: In Chinese and Korean typography they are
/// upright and centered in vertical text as well (`CLReq` 2.1.2, 教育部《重訂標點符號手冊》), and
/// fonts for Chinese provide that upright form as the *default* glyph, substituting a rotated one
/// only for some languages. Rotating them would turn the Taiwan-style forms into Japanese ones, so
/// they are only rotated for Japanese.
pub(super) fn needs_rotation_fallback(
    font: &FontInstance,
    glyph_id: u16,
    c: char,
    style: CjkPunctStyle,
) -> bool {
    if matches!(c, '\u{FF1A}' | '\u{FF1B}') && style != CjkPunctStyle::Jis {
        return false;
    }
    is_rotated_upright(c)
        && font.ttf().glyph_index(c).is_some_and(|id| id.0 == glyph_id)
}

/// A rotation by 90° counter-clockwise in the y-down coordinate system of
/// frames: `(x, y) -> (y, -x)`.
fn rotate_ccw() -> Transform {
    Transform {
        sx: Ratio::zero(),
        ky: Ratio::new(-1.0),
        kx: Ratio::one(),
        sy: Ratio::zero(),
        tx: Abs::zero(),
        ty: Abs::zero(),
    }
}

/// Measure the cross-axis extent of a run in vertical writing mode.
///
/// Upright glyphs are centered on the column's axis within their em box, so a
/// line is exactly one em thick. Sideways runs do not thicken the line; they
/// are centered on the axis and may protrude.
pub(super) fn measure_vertical(shaped: &ShapedText<'_>) -> (Abs, Abs) {
    let size = shaped
        .glyphs
        .iter()
        .map(|g| g.size)
        .max()
        .unwrap_or_else(|| shaped.styles.resolve(TextElem::size));
    (size / 2.0, size / 2.0)
}

/// Build a run's frame in vertical writing mode.
///
/// The returned frame lives in the transposed coordinate system of the inline
/// layout: Its width is the length of the run along the line and its height is
/// the thickness of the line. Upright glyphs are emitted as text items that
/// advance downwards, wrapped in a group that rotates them by 90°
/// counter-clockwise. Together with the 90° clockwise rotation that is applied
/// to the whole region at the page level, this leaves the glyphs upright while
/// the line runs from top to bottom.
///
/// Sideways runs (Latin words, numbers) are emitted as regular horizontal
/// runs. The page-level rotation turns them by 90° clockwise.
pub(super) fn build_vertical(
    shaped: &ShapedText<'_>,
    engine: &Engine,
    spans: &SpanMapper,
    justification_ratio: f64,
    extra_justification: Abs,
) -> Frame {
    let (top, bottom) = measure_vertical(shaped);
    let thickness = top + bottom;

    let mut offset = Abs::zero();
    let mut frame = Frame::soft(Size::new(shaped.width(), thickness));
    frame.set_baseline(top);

    let size = shaped.styles.resolve(TextElem::size);
    let shift = shaped.styles.resolve(TextElem::baseline);
    let decos = shaped.styles.get_cloned(TextElem::deco);
    let fill = shaped.styles.get_ref(TextElem::fill);
    let stroke = shaped.styles.resolve(TextElem::stroke);
    let span_offset = shaped.styles.get(TextElem::span_offset);

    // The page transform of `vertical-lr` mirrors the transposed frame
    // instead of rotating it, so runs are mirrored instead of rotated.
    let lr = shaped.styles.get(TextElem::writing_mode) == WritingMode::VerticalLr;

    // Sideways runs are centered on the column's axis, so their baseline is
    // offset by half the difference between ascent and descent. Upright runs
    // are rotated, so that the local frame's top-left corner ends up at the
    // bottom-left of the run's box in the transposed frame. A positive shift
    // lowers the text, which is towards the block direction: the left of the
    // page in `vertical-rl` and the right in `vertical-lr`.
    let baseline = if shaped.sideways {
        let (ascent, descent) = shaped.measure_horizontal(engine);
        top + (ascent - descent) / 2.0 + shift
    } else {
        thickness
    };

    let mut i = 0;
    for ((font, y_offset, glyph_size), group) in shaped
        .glyphs
        .all()
        .group_by_key(|g| (g.font.clone(), g.y_offset, g.size))
    {
        let mut range = group[0].range.clone();
        for glyph in group {
            range.start = range.start.min(glyph.range.start);
            range.end = range.end.max(glyph.range.end);
        }

        let glyphs: Vec<Glyph> = group
            .iter()
            .map(|glyph: &ShapedGlyph| {
                // Whether the glyph is _not_ trimmed end-of-line whitespace.
                // Trimmed whitespace has its advance width and offset zeroed
                // out and is not taken into account for justification.
                let kept = shaped.glyphs.is_kept(i);

                let (advance, along) = if kept {
                    let adjustability_left = if justification_ratio < 0.0 {
                        glyph.just_shrinkability().0
                    } else {
                        glyph.just_stretchability().0
                    };
                    let adjustability_right = if justification_ratio < 0.0 {
                        glyph.just_shrinkability().1
                    } else {
                        glyph.just_stretchability().1
                    };

                    let justification_left = adjustability_left * justification_ratio;
                    let mut justification_right =
                        adjustability_right * justification_ratio;
                    if glyph.is_justifiable() {
                        justification_right +=
                            Em::from_abs(extra_justification, glyph_size);
                    }

                    frame.size_mut().x += justification_left.at(glyph_size)
                        + justification_right.at(glyph_size);

                    (
                        glyph.x_advance + justification_left + justification_right,
                        glyph.x_offset + justification_left,
                    )
                } else {
                    (Em::zero(), Em::zero())
                };
                i += 1;

                // We may not be able to reach the offset completely if it
                // exceeds u16, but better to have a roughly correct span offset
                // than nothing.
                let mut span = spans.span_at(glyph.range.start);
                span.1 = span.1.saturating_add(span_offset.saturating_as());

                // In the local frame, upright glyphs advance downwards.
                // `y_advance` and `y_offset` are Y-up, so a downwards advance
                // is negative and the offset along the line is negated. The
                // cross-axis offset goes into `x_offset`. Sideways glyphs are
                // regular horizontal glyphs.
                let (x_advance, x_offset, y_advance, y_offset) =
                    if shaped.sideways || shaped.combined {
                    (advance, along, Em::zero(), glyph.y_offset)
                } else {
                    (Em::zero(), glyph.y_offset, -advance, -along)
                };

                Glyph {
                    id: glyph.glyph_id,
                    x_advance,
                    x_offset,
                    y_advance,
                    y_offset,
                    range: (glyph.range.start - range.start).saturating_as()
                        ..(glyph.range.end - range.start).saturating_as(),
                    span,
                }
            })
            .collect();

        let item = TextItem {
            font,
            size: glyph_size,
            lang: shaped.lang,
            region: shaped.region,
            fill: fill.clone(),
            stroke: stroke.clone().map(|s| s.unwrap_or_default()),
            text: shaped.text[range.start - shaped.base..range.end - shaped.base]
                .into(),
            glyphs,
        };

        if shaped.combined {
            // 縦中横: The run is shaped horizontally and set upright in a
            // single em box. It is scaled down if it is wider than the box.
            let mut item = item;
            let em = item.size;
            let natural = item.width();
            if natural > em {
                item.size = em * (em / natural);
            }
            let width = item.width();
            let height = item.height();
            let mut run = Frame::soft(Size::new(thickness, em));
            let x = (thickness - width) / 2.0 + if lr { shift } else { -shift };
            let y = (em - height) / 2.0;
            if decos.is_empty() {
                run.push(Point::new(x, y), FrameItem::Text(item));
            } else {
                run.push(Point::new(x, y), FrameItem::Text(item.clone()));
                // The composition is treated as a single upright glyph for
                // layout and decoration (CSS Writing Modes 4), so the line
                // decoration spans the whole em box.
                let axis = thickness / 2.0 + shift;
                let half = size / 2.0;
                for deco in &decos {
                    decorate_vertical(
                        &mut frame,
                        deco,
                        &item,
                        em,
                        offset,
                        axis - half,
                        axis + half,
                        Placement::Opaque,
                    );
                }
            }
            let mut group = GroupItem::new(run);
            if lr {
                group.transform = mirror_transform();
                frame.push(Point::new(offset, Abs::zero()), FrameItem::Group(group));
            } else {
                group.transform = rotate_ccw();
                frame.push(Point::new(offset, baseline), FrameItem::Group(group));
            }
            offset += em;
        } else if shaped.sideways {
            let width = item.width();
            let pos = Point::new(offset, baseline - y_offset.at(size));
            if lr {
                // The page transform mirrors the frame, so the run is flipped
                // vertically to end up rotated clockwise on the page.
                let mut run = Frame::soft(Size::new(width, item.height()));
                run.push(Point::zero(), FrameItem::Text(item.clone()));
                let mut group = GroupItem::new(run);
                group.transform = flip_y_transform(item.height());
                frame.push(pos, FrameItem::Group(group));
            } else {
                frame.push(pos, FrameItem::Text(item.clone()));
            }

            if !decos.is_empty() {
                // Decorations are positioned relative to the line's em box,
                // which is centered on the column's axis (plus the shift).
                let axis = thickness / 2.0 + shift;
                let half = item.size / 2.0;
                for deco in &decos {
                    decorate_vertical(
                        &mut frame,
                        deco,
                        &item,
                        width,
                        offset,
                        axis - half,
                        axis + half,
                        Placement::Sideways(pos),
                    );
                }
            }
            offset += width;
        } else {
            // The pen of an upright run sits on the central axis of the
            // column, which is where the font's vertical origin is. In the
            // local frame, `x` is the cross axis; it points towards the right
            // of the page in `vertical-rl` and towards the left in
            // `vertical-lr`, so the sign of the shift is mirrored.
            let length =
                item.glyphs.iter().map(|g| (-g.y_advance).at(item.size)).sum::<Abs>();
            let pen = if lr { thickness / 2.0 + shift } else { thickness / 2.0 - shift };
            let mut run = Frame::soft(Size::new(thickness, length));
            if decos.is_empty() {
                run.push(Point::new(pen, Abs::zero()), FrameItem::Text(item));
            } else {
                run.push(Point::new(pen, Abs::zero()), FrameItem::Text(item.clone()));
                // The em box is centered on the column's axis (plus the shift).
                let axis = thickness / 2.0 + shift;
                let half = item.size / 2.0;
                for deco in &decos {
                    decorate_vertical(
                        &mut frame,
                        deco,
                        &item,
                        length,
                        offset,
                        axis - half,
                        axis + half,
                        Placement::Upright { pen, offset, baseline },
                    );
                }
            }
            let mut group = GroupItem::new(run);
            if lr {
                group.transform = mirror_transform();
                frame.push(Point::new(offset, Abs::zero()), FrameItem::Group(group));
            } else {
                group.transform = rotate_ccw();
                frame.push(Point::new(offset, baseline), FrameItem::Group(group));
            }
            offset += length;
        }
    }

    frame.modify_shaped_text(shaped.styles);
    frame
}

/// Where the ink of a punctuation glyph sits within its em box in vertical
/// writing mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub(super) enum PunctPosition {
    /// The upper right corner of the em box. This is what Japanese and
    /// mainland Chinese vertical text use for the marks.
    Corner,
    /// The center of the em box. This is what Taiwanese vertical text uses for
    /// the marks (`CLReq` 2.1.2, 教育部《重訂標點符號手冊》).
    Center,
}

/// Where the ink of the given character has to sit in vertical writing mode,
/// if its position has to be corrected at all.
///
/// The marks (`、。，：；？！`) and the small kana keep their glyph in vertical
/// text (UCD `VerticalOrientation = U`), but the glyph moves within the em box:
/// from the lower left corner (horizontal) to the upper right corner (vertical).
/// Fonts provide the moved glyph through the `vert` feature. If a font does
/// not, the layout has to move the ink itself.
///
/// Taiwanese style is the exception: There the marks sit in the center of the
/// em box, so they are repositioned even when the font provides a `vert` glyph
/// (which would put them into the corner).
pub(super) fn vertical_punct_position(
    c: char,
    style: CjkPunctStyle,
) -> Option<PunctPosition> {
    let is_mark = matches!(
        c,
        '，' | '。' | '．' | '、' | '：' | '；' | '？' | '！' | '\u{FF61}' | '\u{FF64}'
    );
    let is_small_kana = matches!(
        c,
        '\u{3041}'..='\u{3049}'
            | '\u{3063}'
            | '\u{3083}'
            | '\u{3085}'
            | '\u{3087}'
            | '\u{308E}'
            | '\u{30A1}'..='\u{30A9}'
            | '\u{30C3}'
            | '\u{30E3}'
            | '\u{30E5}'
            | '\u{30E7}'
            | '\u{30EE}'
    );

    if !is_mark && !is_small_kana {
        return None;
    }

    if is_mark && matches!(style, CjkPunctStyle::Cns) {
        Some(PunctPosition::Center)
    } else {
        Some(PunctPosition::Corner)
    }
}

/// The ink bounding box of a glyph in font units, as
/// `(x_min, y_min, x_max, y_max)`.
///
/// Measuring the bounding box means walking the glyph's outline, which is
/// expensive for the complex glyphs of CJK fonts. Vertical layout needs the
/// ink of every punctuation mark, so the result is memoized per font and glyph.
#[comemo::memoize]
pub(super) fn glyph_ink(font: &FontInstance, glyph_id: u16) -> Option<(i16, i16, i16, i16)> {
    let rect = font.ttf().glyph_bounding_box(GlyphId(glyph_id))?;
    Some((rect.x_min, rect.y_min, rect.x_max, rect.y_max))
}

/// By how much the ink of an upright glyph has to be moved so that it sits at
/// the requested position within its vertical em box.
///
/// `along` is the offset of the glyph's origin below the top edge of the em
/// box and `across` its offset to the right of the em box's left edge (both in
/// em, as produced by [`super::vmetrics::metrics`]). The returned shift is `(across,
/// along)`: towards the right of the page and down the line.
///
/// The em box is one em wide and one em long. Its left edge sits half an em to
/// the left of the column's axis, which is why `across` is measured from there.
pub(super) fn punct_ink_shift(
    font: &FontInstance,
    glyph_id: u16,
    position: PunctPosition,
    along: Em,
    across: Em,
) -> Option<(Em, Em)> {
    let upem = font.units_per_em();
    if upem <= 0.0 {
        return None;
    }

    // The glyph's ink in font units (Y-up).
    let (x_min, y_min, x_max, y_max) = glyph_ink(font, glyph_id)?;
    let ink_x = (x_min as f64 + x_max as f64) / 2.0 / upem;
    let ink_y = (y_min as f64 + y_max as f64) / 2.0 / upem;

    // The ink's center within the em box, normalized to `0..=1`: `0` is the
    // left edge and the top edge, `1` the right edge and the bottom edge.
    let cx = 0.5 + across.get() + ink_x;
    let cy = along.get() - ink_y;

    let (target_x, target_y) = match position {
        // The corner position mirrors the horizontal placement through the
        // center of the em box: ink that sits in the lower left corner
        // horizontally belongs into the upper right corner vertically.
        //
        // Some fonts ship a default glyph that is already positioned for
        // vertical text. Moving those would push the ink into the opposite
        // corner, so they are left alone.
        PunctPosition::Corner => {
            if cx >= 0.5 && cy <= 0.5 {
                return None;
            }
            (1.0 - cx, 1.0 - cy)
        }
        PunctPosition::Center => (0.5, 0.5),
    };

    Some((Em::new(target_x - cx), Em::new(target_y - cy)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orientation(text: &str) -> Vec<Orientation> {
        text.char_indices().map(|(i, _)| orientation_at(text, i, false, &[])).collect()
    }

    /// The orientation of `text` with spacing items at the given byte offsets.
    fn orientation_with(text: &str, spacing: &[usize]) -> Vec<Orientation> {
        text.char_indices()
            .map(|(i, _)| orientation_at(text, i, false, spacing))
            .collect()
    }

    #[test]
    fn test_is_upright() {
        // CJK, Hangul, kana, fullwidth forms.
        for c in ['字', 'あ', 'ア', '한', 'ᄀ', 'Ａ', '，', '。'] {
            assert!(is_upright(c), "{c:?} should be upright");
        }
        // Scripts with VerticalOrientation = U that were missing.
        for c in ['\u{1B170}', '\u{18B00}', '\u{18800}', '\u{18E00}', '\u{16FF0}'] {
            assert!(is_upright(c), "{c:?} should be upright");
        }
        // Latin, digits and Mongolian are not upright.
        for c in ['a', '1', '\u{1820}', '\u{A840}'] {
            assert!(!is_upright(c), "{c:?} should not be upright");
        }
    }

    #[test]
    fn test_is_rotated_vertical() {
        for c in ['\u{1820}', '\u{11660}', '\u{A840}'] {
            assert!(is_rotated_vertical(c), "{c:?} should always be sideways");
        }
        for c in ['a', '1', '字', '\u{1B170}'] {
            assert!(!is_rotated_vertical(c), "{c:?} should not be forced sideways");
        }
    }

    #[test]
    fn test_is_rotated_upright() {
        // Brackets, dashes, ellipses and the prolonged sound mark are rotated
        // in vertical text.
        for c in ['「', '」', '（', '）', '—', '…', 'ー', '《', '〈', '【', '〔'] {
            assert!(
                is_rotated_upright(c),
                "{c:?} should be rotated in vertical text"
            );
        }
        // Characters that are only repositioned (or not changed at all) are
        // not rotated.
        for c in ['。', '、', '字', 'あ', '・', 'a', '1', ' '] {
            assert!(!is_rotated_upright(c), "{c:?} should not be rotated");
        }
    }

    #[test]
    fn test_orientation() {
        use Orientation::*;
        // A single Latin letter between CJK characters is upright; a run of
        // two or more is sideways.
        assert_eq!(orientation("a字"), [Upright, Upright]);
        assert_eq!(orientation("字a"), [Upright, Upright]);
        assert_eq!(orientation("ab字"), [Sideways, Sideways, Upright]);
        assert_eq!(orientation("字ab"), [Upright, Sideways, Sideways]);
        assert_eq!(orientation("2026年"), [Sideways; 4].into_iter().chain([Upright]).collect::<Vec<_>>());
        // Default-ignorable characters do not influence the decision and are
        // treated as upright themselves (they produce no glyphs).
        assert_eq!(orientation("a\u{202C}字"), [Upright, Upright, Upright]);
        assert_eq!(orientation("a\u{200B}b"), [Sideways, Upright, Sideways]);
        // Mongolian is sideways even when isolated.
        assert_eq!(orientation("\u{1820}"), [Sideways]);
        assert_eq!(orientation("字\u{1820}字"), [Upright, Sideways, Upright]);
        // Right-to-left scripts are sideways even when isolated, so that their
        // contextual and mirrored glyphs stay intact.
        assert_eq!(orientation("\u{05D0}"), [Sideways]);
        assert_eq!(orientation("字\u{05D0}字"), [Upright, Sideways, Upright]);
        assert_eq!(orientation("\u{0627}"), [Sideways]);
        // With `rotate_all`, isolated Latin letters are sideways too.
        let text = "a字b";
        assert_eq!(
            text.char_indices()
                .map(|(i, _)| orientation_at(text, i, true, &[]))
                .collect::<Vec<_>>(),
            [Sideways, Upright, Sideways],
        );
    }

    #[test]
    fn test_spacing_does_not_split_words() {
        use Orientation::*;
        // A spacing item stands in for a space in the full text, but it is a
        // layout adjustment rather than a word boundary: `M#h(0.5em)iniMax`
        // must stay one sideways run instead of an upright `M` plus a
        // sideways `iniMax`.
        let text = "由M iniMax模型";
        let spacing = [text.find(' ').unwrap()];
        assert_eq!(
            orientation_with(text, &spacing),
            [
                Upright, Sideways, Upright, Sideways, Sideways, Sideways, Sideways,
                Sideways, Sideways, Upright, Upright
            ],
        );
        // A real space in the text still separates words.
        assert_eq!(orientation("a b"), [Upright, Upright, Upright]);
        assert_eq!(orientation_with("a b", &[]), [Upright, Upright, Upright]);
    }
}
