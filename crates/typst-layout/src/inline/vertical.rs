//! Vertical writing mode.
//!
//! In vertical writing mode, the inline layout keeps working in a transposed
//! coordinate system: `x` runs along the line (downwards on the page) and `y`
//! is the cross axis (positive towards the right of the page). Line breaking,
//! justification and punctuation adjustment are reused unchanged. Only when a
//! run's frame is built is the result rotated into place: Upright glyphs are
//! emitted as text items that advance downwards, wrapped in a group that is
//! rotated by 90° counter-clockwise. The page-level layout rotates the whole
//! region by 90° clockwise (see `pages/run.rs`), so the glyphs end up upright
//! while lines run from top to bottom and progress from right to left.

use az::SaturatingAs;
use ttf_parser::GlyphId;
use typst_library::engine::Engine;
use typst_library::layout::{
    Abs, Em, Frame, FrameItem, GroupItem, Point, Ratio, Size, Transform,
};
use typst_library::text::{FontInstance, Glyph, TextElem, TextItem};
use typst_utils::SliceExt;

use super::shaping::{ShapedGlyph, ShapedText};
use super::SpanMapper;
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
        | '\u{17000}'..='\u{187FF}' // Tangut
        | '\u{20000}'..='\u{3FFFF}' // CJK unified ideographs extensions B to G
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
pub(super) fn orientation_at(text: &str, i: usize) -> Orientation {
    let Some(c) = text[i..].chars().next() else { return Orientation::Upright };
    if is_upright(c) {
        return Orientation::Upright;
    }

    let before = text[..i].chars().next_back().is_some_and(|c| !is_upright(c));
    let after =
        text[i + c.len_utf8()..].chars().next().is_some_and(|c| !is_upright(c));

    match before || after {
        true => Orientation::Sideways,
        false => Orientation::Upright,
    }
}

/// The metrics of a glyph in vertical writing mode, in the transposed
/// coordinate system of the inline layout: The advance along the line, the
/// offset of the glyph origin along the line and the offset of the glyph
/// origin across the line (positive towards the right of the page).
///
/// If `pos` is given, it must stem from shaping with a top-to-bottom
/// direction.
pub(super) fn vertical_metrics(
    font: &FontInstance,
    glyph_id: u16,
    c: char,
    pos: Option<&rustybuzz::GlyphPosition>,
) -> (Em, Em, Em) {
    let ttf = font.ttf();
    let x_origin = font.x_advance(glyph_id).unwrap_or(Em::one()) / 2.0;

    if ttf.tables().vmtx.is_some() {
        if let Some(pos) = pos {
            // rustybuzz applied the vertical advance and the vertical origin.
            return (
                -font.to_em(pos.y_advance),
                -font.to_em(pos.y_offset),
                font.to_em(pos.x_offset),
            );
        }

        let advance = font.y_advance(glyph_id).unwrap_or(Em::one());
        let y_origin = ttf
            .glyph_y_origin(GlyphId(glyph_id))
            .map_or(Em::new(0.88), |y| font.to_em(y));
        (advance, y_origin, -x_origin)
    } else {
        // Without vertical metrics, we assume the ideographic em box for CJK
        // glyphs and the font's line height for others.
        let upright = is_upright(c);
        let advance = match upright {
            true => Em::one(),
            false => font.to_em(ttf.ascender() as i32 - ttf.descender() as i32),
        };
        let y_origin = match upright {
            true => Em::new(0.88),
            false => font.to_em(ttf.ascender()),
        };
        (advance, y_origin, -x_origin)
    }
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
    let fill = shaped.styles.get_ref(TextElem::fill);
    let stroke = shaped.styles.resolve(TextElem::stroke);
    let span_offset = shaped.styles.get(TextElem::span_offset);

    // Sideways runs are centered on the column's axis, so their baseline is
    // offset by half the difference between ascent and descent. Upright runs
    // are rotated, so that the local frame's top-left corner ends up at the
    // bottom-left of the run's box in the transposed frame.
    let baseline = if shaped.sideways {
        let (ascent, descent) = shaped.measure_horizontal(engine);
        top + (ascent - descent) / 2.0 + shift
    } else {
        thickness + shift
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
                        glyph.shrinkability().0
                    } else {
                        glyph.stretchability().0
                    };
                    let adjustability_right = if justification_ratio < 0.0 {
                        glyph.shrinkability().1
                    } else {
                        glyph.stretchability().1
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
                let (x_advance, x_offset, y_advance, y_offset) = if shaped.sideways {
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

        if shaped.sideways {
            let width = item.width();
            frame.push(
                Point::new(offset, baseline - y_offset.at(size)),
                FrameItem::Text(item),
            );
            offset += width;
        } else {
            // The pen of an upright run sits on the central axis of the
            // column, which is where the font's vertical origin is.
            let length =
                item.glyphs.iter().map(|g| (-g.y_advance).at(item.size)).sum::<Abs>();
            let mut run = Frame::soft(Size::new(thickness, length));
            run.push(
                Point::new(thickness / 2.0 + shift, Abs::zero()),
                FrameItem::Text(item),
            );
            let mut group = GroupItem::new(run);
            group.transform = rotate_ccw();
            frame.push(Point::new(offset, baseline), FrameItem::Group(group));
            offset += length;
        }
    }

    frame.modify_shaped_text(shaped.styles);
    frame
}
