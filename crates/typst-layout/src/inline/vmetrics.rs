//! Vertical metrics.
//!
//! Vertical writing needs metrics of its own: how far a glyph advances along
//! the line, where its origin sits along the line and where it sits across it.
//! Fonts provide them in the vertical metrics table (`vmtx`: the advance
//! height and the top side bearing) and, for CFF fonts, in the vertical origin
//! table (`VORG`).
//!
//! CSS Writing Modes requires user agents to synthesize vertical metrics for
//! fonts that do not provide them and deliberately leaves the heuristics to the
//! implementation. This module is the single place that answers "what are the
//! vertical metrics of this glyph": It prefers the font's own metrics and
//! synthesizes a character frame (字框) where they are missing or unusable.

use icu_properties::props::LineBreak;
use ttf_parser::GlyphId;
use typst_library::layout::Em;
use typst_library::text::FontInstance;

use super::linebreak::LINEBREAK_DATA;
use super::vertical::is_upright;

/// The metrics of a glyph in vertical writing mode, in the transposed
/// coordinate system of the inline layout.
#[derive(Debug, Copy, Clone)]
pub(super) struct VerticalMetrics {
    /// The advance along the line.
    pub advance: Em,
    /// The offset of the glyph origin along the line, below the top edge of
    /// the character frame.
    pub origin_along: Em,
    /// The offset of the glyph origin across the line, positive towards the
    /// right of the page.
    pub origin_across: Em,
}

/// The vertical metrics of a glyph.
///
/// If `pos` is given, it must stem from shaping with a top-to-bottom
/// direction.
///
/// Fonts that ship unusable vertical metrics (e.g. an advance height of zero
/// for every glyph without an explicit entry) fall back to the synthesized
/// frame as well. A combining mark legitimately has no advance of its own: It
/// overlays the base character.
pub(super) fn metrics(
    font: &FontInstance,
    glyph_id: u16,
    c: char,
    pos: Option<&rustybuzz::GlyphPosition>,
) -> VerticalMetrics {
    let ttf = font.ttf();
    let x_origin = font.x_advance(glyph_id).unwrap_or(Em::one()) / 2.0;

    if ttf.tables().vmtx.is_some() {
        let from_font = match pos {
            // rustybuzz applied the vertical advance and the vertical origin.
            Some(pos) => VerticalMetrics {
                advance: -font.to_em(pos.y_advance),
                origin_along: -font.to_em(pos.y_offset),
                origin_across: font.to_em(pos.x_offset),
            },
            None => {
                let advance = font.y_advance(glyph_id).unwrap_or(Em::one());
                let y_origin = ttf
                    .glyph_y_origin(GlyphId(glyph_id))
                    .map_or(Em::new(0.88), |y| font.to_em(y));
                VerticalMetrics {
                    advance,
                    origin_along: y_origin,
                    origin_across: -x_origin,
                }
            }
        };

        if from_font.advance > Em::zero() || !is_upright(c) || is_combining(c) {
            return from_font;
        }
    }

    synthesize(font, glyph_id)
}

/// Synthesizes the vertical metrics of a glyph: a character frame of one em
/// along the line, with the glyph's origin at the top of the ideographic em
/// box and centered across the line.
///
/// The frame is one em for every upright glyph, no matter the script. CJK
/// fonts provide exactly that in `vmtx`, and mixed text keeps its character
/// grid when a font without vertical metrics is used for a single upright
/// letter. The origin sits at the top of the ideographic em box, which the
/// font's typographic ascender and descender describe when they span one em
/// (880 / −120 in a 1000-unit em) and which is the conventional 0.88 em
/// otherwise.
fn synthesize(font: &FontInstance, glyph_id: u16) -> VerticalMetrics {
    let x_origin = font.x_advance(glyph_id).unwrap_or(Em::one()) / 2.0;
    VerticalMetrics {
        advance: Em::one(),
        origin_along: ideographic_origin(font).unwrap_or(Em::new(0.88)),
        origin_across: -x_origin,
    }
}

/// The top of the font's ideographic em box, if its typographic ascender and
/// descender describe one.
fn ideographic_origin(font: &FontInstance) -> Option<Em> {
    let ttf = font.ttf();
    let upem = font.units_per_em();
    if upem <= 0.0 {
        return None;
    }

    let ascender = ttf.typographic_ascender()? as f64;
    let descender = ttf.typographic_descender()? as f64;
    ((ascender - descender) / upem - 1.0)
        .abs()
        .lt(&0.02)
        .then(|| Em::new(ascender / upem))
}

/// Whether the character is a combining mark.
fn is_combining(c: char) -> bool {
    matches!(LINEBREAK_DATA.get(c), LineBreak::CombiningMark)
}
