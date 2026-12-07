use std::borrow::Cow;
use std::fmt::{self, Debug, Formatter};
use std::ops::Deref;
use std::sync::Arc;

use az::SaturatingAs;
use comemo::Tracked;
use rustybuzz::{BufferFlags, Feature, ShapePlan, UnicodeBuffer};
use ttf_parser::gsub::SubstitutionSubtable;
use ttf_parser::Tag;
use typst_library::World;
use typst_library::engine::Engine;
use typst_library::foundations::{Regex, Smart, StyleChain};
use typst_library::layout::{Abs, Dir, Em, Frame, FrameItem, Point, Rel, Size};
use typst_library::model::{JustificationLimits, ParElem};
use typst_library::text::{
    FontFamily, FontInstance, FontVariant, FontVariations, Glyph, Lang, PunctAdjust,
    Region, ShiftSettings, TextEdgeBounds, TextElem, TextItem, families, features,
    is_default_ignorable, language, variant,
};
use typst_utils::{Numeric, SliceExt};
use unicode_bidi::{BidiInfo, Level as BidiLevel};
use unicode_script::{Script, UnicodeScript};

use super::korean;
use super::punct::{self, Class, Side, Spacing};
use super::vertical::{self, Orientation};
use super::vmetrics;
use super::{Item, Range, SpanMapper, decorate};
use crate::modifiers::FrameModifyText;

const SHY: char = '\u{ad}';
const SHY_STR: &str = "\u{ad}";
const HYPHEN: char = '-';
const HYPHEN_STR: &str = "-";

/// The result of shaping text.
///
/// This type contains owned or borrowed shaped text runs, which can be
/// measured, used to reshape substrings more quickly and converted into a
/// frame.
#[derive(Clone)]
pub struct ShapedText<'a> {
    /// The start of the text in the full text.
    pub base: usize,
    /// The text that was shaped.
    pub text: &'a str,
    /// The text direction.
    pub dir: Dir,
    /// Whether the text is rotated sideways within vertical writing mode.
    ///
    /// Sideways text is shaped horizontally and placed as a regular horizontal
    /// run in the transposed frame. The page-level rotation then turns it by
    /// 90° clockwise, as required for Latin words and numbers in vertical
    /// text.
    pub sideways: bool,
    /// Whether the text is a run of halfwidth characters that is combined into
    /// a single em box (縦中横). It is shaped like sideways text, but set
    /// upright.
    pub combined: bool,
    /// The text language.
    pub lang: Lang,
    /// The text region.
    pub region: Option<Region>,
    /// The text's style properties.
    pub styles: StyleChain<'a>,
    /// The font variant.
    pub variant: FontVariant,
    /// The shaped glyphs.
    pub glyphs: Glyphs<'a>,
}

/// A copy-on-write collection of glyphs.
///
/// At the edges of the collection, there can be _trimmed_ glyphs for end-of-line
/// whitespace that should not affect layout, but should be emitted into the PDF
/// to keep things accessible.
///
/// These glyphs are not visible when deref-ing the `Glyphs` to a slice as they
/// should be ignored in almost all circumstances. They are only visible when
/// explicitly accessing [`all`](Self::all) glyphs.
#[derive(Clone)]
pub struct Glyphs<'a> {
    /// All glyphs, including the trimmed ones.
    inner: Cow<'a, [ShapedGlyph]>,
    /// The range of untrimmed glyphs.
    kept: Range,
}

impl<'a> Glyphs<'a> {
    /// Create a borrowed glyph collection from an existing slice.
    ///
    /// This happens after reshaping.
    pub fn from_slice(glyphs: &'a [ShapedGlyph]) -> Self {
        Self {
            inner: Cow::Borrowed(glyphs),
            kept: 0..glyphs.len(),
        }
    }

    /// Create an owned glyph collection from an vector.
    ///
    /// This happens after initial shaping.
    pub fn from_vec(glyphs: Vec<ShapedGlyph>) -> Self {
        let len = glyphs.len();
        Self { inner: Cow::Owned(glyphs), kept: 0..len }
    }

    /// Clone the internal glyph data to make it modifiable. Should be avoided
    /// if possible on potentially borrowed glyphs as it can be expensive
    /// (benchmarks have shown ~10% slowdown on a text-heavy document if no
    /// borrowing is used).
    pub fn to_mut(&mut self) -> &mut [ShapedGlyph] {
        &mut self.inner.to_mut()[self.kept.clone()]
    }

    /// Trims glyphs that satisfy the given condition from the start and end.
    ///
    /// Those glyphs will not be visible during normal operation anymore, only
    /// through [`all`](Self::all).
    pub fn trim(&mut self, f: impl FnMut(&ShapedGlyph) -> bool + Copy) {
        let (start, end) = self.inner.split_prefix_suffix(f);
        self.kept = start..end;
    }

    /// Accesses all glyphs, not just the untrimmed ones.
    pub fn all(&self) -> &[ShapedGlyph] {
        self.inner.as_ref()
    }

    /// Whether the glyph with the given index in [`all`](Self::all) is kept
    /// (i.e. not trimmed).
    pub(super) fn is_kept(&self, i: usize) -> bool {
        self.kept.contains(&i)
    }

    /// Whether this contains neither kept nor trimmed glyphs.
    pub fn is_fully_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

impl Deref for Glyphs<'_> {
    type Target = [ShapedGlyph];

    /// Returns only the kept (untrimmed) glyphs.
    fn deref(&self) -> &Self::Target {
        &self.inner[self.kept.clone()]
    }
}

/// A single glyph resulting from shaping.
#[derive(Debug, Clone)]
pub struct ShapedGlyph {
    /// The font the glyph is contained in.
    pub font: FontInstance,
    /// The glyph's index in the font.
    pub glyph_id: u16,
    /// Whether tracking was applied to the advance width.
    pub tracking_applied: bool,
    /// The advance width of the glyph.
    pub x_advance: Em,
    /// The horizontal offset of the glyph.
    pub x_offset: Em,
    /// The vertical offset of the glyph.
    pub y_offset: Em,
    /// The font size for the glyph.
    pub size: Abs,
    /// The adjustability of the glyph.
    pub adjustability: Adjustability,
    /// The byte range of this glyph's cluster in the full inline layout. A
    /// cluster is a sequence of one or multiple glyphs that cannot be separated
    /// and must always be treated as a union.
    ///
    /// The range values of the glyphs in a [`ShapedText`] should not overlap
    /// with each other, and they should be monotonically increasing (for
    /// left-to-right or top-to-bottom text) or monotonically decreasing (for
    /// right-to-left or bottom-to-top text).
    pub range: Range,
    /// Whether splitting the shaping result before this glyph would yield the
    /// same results as shaping the parts to both sides of `text_index`
    /// separately.
    pub safe_to_break: bool,
    /// The first char in this glyph's cluster.
    pub c: char,
    /// Whether this glyph is justifiable for CJK scripts.
    pub is_justifiable: bool,
    /// The script of the glyph.
    pub script: Script,
    /// Whether this glyph is excluded from justification-driven compression.
    ///
    /// Fullwidth punctuation can be compressed by the line breaker and by
    /// justification (`text.punct-adjust: auto`). With `grid` or `solid`, it
    /// keeps its full em box there, so that a line never relies on squeezed
    /// punctuation to fit. The rule-based adjustments (consecutive
    /// punctuation and the line-start / line-end rules) do not consult this
    /// flag.
    pub grid_locked: bool,
}

#[derive(Debug, Default, Clone)]
pub struct Adjustability {
    /// The left and right stretchability
    pub stretchability: (Em, Em),
    /// The left and right shrinkability
    pub shrinkability: (Em, Em),
}

impl ShapedGlyph {
    /// Whether the glyph is a space.
    pub fn is_space(&self) -> bool {
        is_space(self.c)
    }

    /// Whether the glyph is justifiable.
    pub fn is_justifiable(&self) -> bool {
        // GB style is not relevant here.
        self.is_justifiable
    }

    /// Whether the glyph is part of Chinese or Japanese script (i.e. CJ, not CJK).
    pub fn is_cj_script(&self) -> bool {
        is_cj_script(self.c, self.script)
    }

    pub fn is_cjk_punctuation(&self) -> bool {
        self.is_cjk_left_aligned_punctuation(CjkPunctStyle::Gb)
            || self.is_cjk_right_aligned_punctuation()
            || self.is_cjk_center_aligned_punctuation(CjkPunctStyle::Gb)
    }

    /// See <https://www.w3.org/TR/clreq/#punctuation_width_adjustment>
    pub fn is_cjk_left_aligned_punctuation(&self, style: CjkPunctStyle) -> bool {
        is_cjk_left_aligned_punctuation(
            self.c,
            self.x_advance,
            self.stretchability(),
            style,
        )
    }

    /// See <https://www.w3.org/TR/clreq/#punctuation_width_adjustment>
    pub fn is_cjk_right_aligned_punctuation(&self) -> bool {
        is_cjk_right_aligned_punctuation(self.c, self.x_advance, self.stretchability())
    }

    /// See <https://www.w3.org/TR/clreq/#punctuation_width_adjustment>
    pub fn is_cjk_center_aligned_punctuation(&self, style: CjkPunctStyle) -> bool {
        is_cjk_center_aligned_punctuation(self.c, style)
    }

    /// Whether the glyph is a western letter or number.
    pub fn is_letter_or_number(&self) -> bool {
        matches!(self.c.script(), Script::Latin | Script::Greek | Script::Cyrillic)
            || matches!(self.c, '#' | '$' | '%' | '&')
            || self.c.is_ascii_digit()
    }

    /// The class of the glyph if it is fullwidth CJK punctuation, by where its
    /// ink sits within the em box.
    pub fn punct_class(&self, style: CjkPunctStyle) -> Option<Class> {
        if self.is_cjk_left_aligned_punctuation(style) {
            Some(Class::Left)
        } else if self.is_cjk_right_aligned_punctuation() {
            Some(Class::Right)
        } else if self.is_cjk_center_aligned_punctuation(style) {
            Some(Class::Center)
        } else {
            None
        }
    }

    /// Applies the spacing of the mark's position in the line: The advance
    /// becomes `desired` and the mark may be shrunk to `min` and stretched to
    /// `max` on the side that is free of ink.
    pub fn apply_spacing(&mut self, spacing: Spacing, side: Side) {
        let delta = spacing.desired - self.x_advance;
        match side {
            Side::Left => self.x_offset += delta,
            Side::Right => {}
            Side::Both => self.x_offset += delta / 2.0,
        }
        self.x_advance = spacing.desired;

        // The other side keeps its adjustability.
        let shrink = spacing.desired - spacing.min;
        let stretch = spacing.max - spacing.desired;
        match side {
            Side::Left => {
                self.adjustability.shrinkability.0 = shrink;
                self.adjustability.stretchability.0 = stretch;
            }
            Side::Right => {
                self.adjustability.shrinkability.1 = shrink;
                self.adjustability.stretchability.1 = stretch;
            }
            Side::Both => {
                self.adjustability.shrinkability = (shrink / 2.0, shrink / 2.0);
                self.adjustability.stretchability = (stretch / 2.0, stretch / 2.0);
            }
        }
    }

    /// The amount by which the glyph's advance width is allowed to be shrunk or
    /// stretched to improve justification.
    pub fn base_adjustability(
        &self,
        style: CjkPunctStyle,
        limits: &JustificationLimits,
        stretchable: bool,
        adjust: PunctAdjust,
    ) -> Adjustability {
        let width = self.x_advance;

        // Do not ever shrink away more than three quarters of the glyph. As the
        // width approaches zero, justification gets increasingly expensive and
        // if negative it may not terminate.
        let limited = |v: Em| v.min(width * 0.75);

        if self.is_space() {
            // To a space, both the spacing and tracking limits apply, just like
            // `text.tracking` and `text.spacing` both apply to spaces.
            let max = limits.spacing().max + limits.tracking().max;
            let min = limits.spacing().min + limits.tracking().min;
            Adjustability {
                stretchability: (
                    Em::zero(),
                    (max - Rel::one())
                        .map(|length| Em::from_length(length, self.size))
                        .relative_to(width)
                        .max(Em::zero()),
                ),
                shrinkability: (
                    Em::zero(),
                    limited(
                        (Rel::one() - min)
                            .map(|length| Em::from_length(length, self.size))
                            .relative_to(width),
                    ),
                ),
            }
        } else if let Some(class) = self.punct_class(style) {
            // Fullwidth punctuation follows the spacing table: In the middle of
            // a line it may be compressed to half an em box.
            punct::mid_spacing(class, width, adjust).adjustability(class.side())
        } else if stretchable {
            Adjustability {
                stretchability: (
                    Em::zero(),
                    Em::from_length(limits.tracking().max, self.size).max(Em::zero()),
                ),
                shrinkability: (
                    Em::zero(),
                    limited(Em::from_length(-limits.tracking().min, self.size)),
                ),
            }
        } else {
            Adjustability::default()
        }
    }

    /// The stretchability of the character.
    pub fn stretchability(&self) -> (Em, Em) {
        self.adjustability.stretchability
    }

    /// The shrinkability of the character.
    pub fn shrinkability(&self) -> (Em, Em) {
        self.adjustability.shrinkability
    }

    /// The stretchability that justification may use.
    pub fn just_stretchability(&self) -> (Em, Em) {
        match self.grid_locked {
            true => (Em::zero(), Em::zero()),
            false => self.stretchability(),
        }
    }

    /// The shrinkability that justification and the line breaker may use.
    pub fn just_shrinkability(&self) -> (Em, Em) {
        match self.grid_locked {
            true => (Em::zero(), Em::zero()),
            false => self.shrinkability(),
        }
    }

    /// Shrink the width of glyph on the left side.
    pub fn shrink_left(&mut self, amount: Em) {
        self.x_offset -= amount;
        self.x_advance -= amount;
        self.adjustability.shrinkability.0 -= amount;
    }

    /// Shrink the width of glyph on the right side.
    pub fn shrink_right(&mut self, amount: Em) {
        self.x_advance -= amount;
        self.adjustability.shrinkability.1 -= amount;
    }
}

impl<'a> ShapedText<'a> {
    /// Build the shaped text's frame.
    ///
    /// The `justification` defines how much extra advance width each
    /// [justifiable glyph](ShapedGlyph::is_justifiable) will get.
    pub fn build(
        &self,
        engine: &Engine,
        spans: &SpanMapper,
        justification_ratio: f64,
        extra_justification: Abs,
    ) -> Frame {
        if self.is_vertical() {
            return vertical::build_vertical(
                self,
                engine,
                spans,
                justification_ratio,
                extra_justification,
            );
        }

        let (top, bottom) = self.measure(engine);
        let size = Size::new(self.width(), top + bottom);

        let mut offset = Abs::zero();
        let mut frame = Frame::soft(size);
        frame.set_baseline(top);

        let size = self.styles.resolve(TextElem::size);
        let shift = self.styles.resolve(TextElem::baseline);
        let decos = self.styles.get_cloned(TextElem::deco);
        let fill = self.styles.get_ref(TextElem::fill);
        let stroke = self.styles.resolve(TextElem::stroke);
        let span_offset = self.styles.get(TextElem::span_offset);

        let mut i = 0;
        for ((font, y_offset, glyph_size), group) in self
            .glyphs
            .all()
            .group_by_key(|g| (g.font.clone(), g.y_offset, g.size))
        {
            let mut range = group[0].range.clone();
            for glyph in group {
                range.start = range.start.min(glyph.range.start);
                range.end = range.end.max(glyph.range.end);
            }

            let pos = Point::new(offset, top + shift - y_offset.at(size));
            let glyphs: Vec<Glyph> = group
                .iter()
                .map(|shaped: &ShapedGlyph| {
                    // Whether the glyph is _not_ trimmed end-of-line
                    // whitespace. Trimmed whitespace has its advance width and
                    // offset zeroed out and is not taken into account for
                    // justification.
                    let kept = self.glyphs.kept.contains(&i);

                    let (x_advance, x_offset) = if kept {
                        let adjustability_left = if justification_ratio < 0.0 {
                            shaped.just_shrinkability().0
                        } else {
                            shaped.just_stretchability().0
                        };
                        let adjustability_right = if justification_ratio < 0.0 {
                            shaped.just_shrinkability().1
                        } else {
                            shaped.just_stretchability().1
                        };

                        let justification_left = adjustability_left * justification_ratio;
                        let mut justification_right =
                            adjustability_right * justification_ratio;
                        if shaped.is_justifiable() {
                            justification_right +=
                                Em::from_abs(extra_justification, glyph_size);
                        }

                        frame.size_mut().x += justification_left.at(glyph_size)
                            + justification_right.at(glyph_size);

                        (
                            shaped.x_advance + justification_left + justification_right,
                            shaped.x_offset + justification_left,
                        )
                    } else {
                        (Em::zero(), Em::zero())
                    };
                    i += 1;

                    // We may not be able to reach the offset completely if
                    // it exceeds u16, but better to have a roughly correct
                    // span offset than nothing.
                    let mut span = spans.span_at(shaped.range.start);
                    span.1 = span.1.saturating_add(span_offset.saturating_as());

                    // |<---- a Glyph ---->|
                    //  -->|ShapedGlyph|<--
                    // +---+-----------+---+
                    // |   |  *********|   |
                    // |   |  *        |   |
                    // |   |  *    ****|   |
                    // |   |  *       *|   |
                    // |   |  *********|   |
                    // +---+--+--------+---+
                    //   A   B     C     D
                    // Note A, B, D could be positive, zero, or negative.
                    // A: justification_left
                    // B: ShapedGlyph's x_offset
                    //    (though a small part of the glyph may go inside B)
                    // B+C: ShapedGlyph's x_advance
                    // D: justification_right
                    // A+B: Glyph's x_offset
                    // A+B+C+D: Glyph's x_advance
                    Glyph {
                        id: shaped.glyph_id,
                        x_advance,
                        x_offset,
                        y_advance: Em::zero(),
                        y_offset: Em::zero(),
                        range: (shaped.range.start - range.start).saturating_as()
                            ..(shaped.range.end - range.start).saturating_as(),
                        span,
                    }
                })
                .collect();

            let item = TextItem {
                font,
                size: glyph_size,
                lang: self.lang,
                region: self.region,
                fill: fill.clone(),
                stroke: stroke.clone().map(|s| s.unwrap_or_default()),
                text: self.text[range.start - self.base..range.end - self.base].into(),
                glyphs,
            };

            let width = item.width();
            if decos.is_empty() {
                frame.push(pos, FrameItem::Text(item));
            } else {
                // Apply line decorations.
                frame.push(pos, FrameItem::Text(item.clone()));
                for deco in &decos {
                    decorate(&mut frame, deco, &item, width, shift, pos);
                }
            }

            offset += width;
        }

        frame.modify_shaped_text(self.styles);
        frame
    }

    /// Computes the width of a run of glyphs relative to the font size,
    /// accounting for their individual scaling factors and other font metrics.
    pub fn width(&self) -> Abs {
        self.glyphs.iter().map(|g| g.x_advance.at(g.size)).sum()
    }

    /// Whether the text is laid out in vertical writing mode.
    ///
    /// In vertical writing mode, the inline layout still works in a transposed
    /// coordinate system in which `x` runs along the line (downwards on the
    /// page) and `y` is the cross axis (positive towards the left of the
    /// page). Only when the frame is built is the result rotated into place.
    pub fn is_vertical(&self) -> bool {
        self.styles.get(TextElem::writing_mode).is_vertical()
    }

    /// Measure the top and bottom extent of this text.
    pub fn measure(&self, engine: &Engine) -> (Abs, Abs) {
        if self.is_vertical() {
            vertical::measure_vertical(self)
        } else {
            self.measure_horizontal(engine)
        }
    }

    /// Measure the top and bottom extent of this text in horizontal writing
    /// mode.
    pub(super) fn measure_horizontal(&self, engine: &Engine) -> (Abs, Abs) {
        let mut top = Abs::zero();
        let mut bottom = Abs::zero();

        let size = self.styles.resolve(TextElem::size);
        let top_edge = self.styles.get(TextElem::top_edge);
        let bottom_edge = self.styles.get(TextElem::bottom_edge);

        // Expand top and bottom by reading the font's vertical metrics.
        let mut expand = |font: &FontInstance, bounds: TextEdgeBounds| {
            let (t, b) = font.edges(top_edge, bottom_edge, size, bounds);
            top.set_max(t);
            bottom.set_max(b);
        };

        if self.glyphs.is_fully_empty() {
            // When there are no glyphs, we just use the vertical metrics of the
            // first available font.
            let world = engine.world;
            let variations = self.styles.get_cloned(TextElem::variations);
            if let Some(font) = families(self.styles).find_map(|family| {
                world
                    .book()
                    .select(family.as_str(), self.variant)
                    .and_then(|id| world.font(id))
                    .map(|font| font.instantiate(self.variant, size, &variations))
            }) {
                expand(&font, TextEdgeBounds::Zero);
            }
        } else {
            for g in self.glyphs.iter() {
                expand(&g.font, TextEdgeBounds::Glyph(g.glyph_id));
            }
        }

        (top, bottom)
    }

    /// How many glyphs are in the text where we can insert additional
    /// space when encountering underfull lines.
    pub fn justifiables(&self) -> usize {
        self.glyphs.iter().filter(|g| g.is_justifiable()).count()
    }

    /// Whether the last glyph is a CJK character which should not be justified
    /// on line end.
    pub fn cjk_justifiable_at_last(&self) -> bool {
        self.glyphs
            .last()
            .map(|g| g.is_cj_script() || g.is_cjk_punctuation())
            .unwrap_or(false)
    }

    /// Whether the last glyph is counted by [`Self::justifiables`].
    ///
    /// With `text.punct-adjust: grid` / `half` and under the Korean vertical
    /// rules CJK glyphs are locked against justification, so a trailing CJK
    /// glyph is not necessarily part of that count.
    pub fn last_glyph_is_justifiable(&self) -> bool {
        self.glyphs.last().is_some_and(|g| g.is_justifiable())
    }

    /// The stretchability of the text.
    pub fn stretchability(&self) -> Abs {
        self.glyphs
            .iter()
            .map(|g| (g.just_stretchability().0 + g.just_stretchability().1).at(g.size))
            .sum()
    }

    /// The shrinkability of the text
    pub fn shrinkability(&self) -> Abs {
        self.glyphs
            .iter()
            .map(|g| (g.just_shrinkability().0 + g.just_shrinkability().1).at(g.size))
            .sum()
    }

    /// Reshape a range of the shaped text, reusing information from this
    /// shaping process if possible.
    ///
    /// The text `range` is relative to the whole inline layout.
    pub fn reshape(&'a self, engine: &Engine, text_range: Range) -> ShapedText<'a> {
        let text = &self.text[text_range.start - self.base..text_range.end - self.base];
        if let Some(glyphs) = self.slice_safe_to_break(text_range.clone()) {
            #[cfg(debug_assertions)]
            assert_all_glyphs_in_range(glyphs, text, text_range.clone());
            Self {
                base: text_range.start,
                text,
                dir: self.dir,
                sideways: self.sideways,
                combined: self.combined,
                lang: self.lang,
                region: self.region,
                styles: self.styles,
                variant: self.variant,
                glyphs: Glyphs::from_slice(glyphs),
            }
        } else {
            shape(
                engine,
                text_range.start,
                text,
                self.styles,
                self.dir,
                self.sideways,
                self.combined,
            )
        }
    }

    /// Derive an empty text run with the same properties as this one.
    pub fn empty(&self) -> Self {
        Self { text: "", glyphs: Glyphs::from_slice(&[]), ..*self }
    }

    /// A sub-run that owns the glyphs `glyphs`, spanning the text range
    /// `start..end` of the whole inline layout.
    ///
    /// This splits a run without shaping its parts again.
    pub(super) fn sub_glyphs(&self, glyphs: Range, start: usize, end: usize) -> Self {
        Self {
            base: start,
            text: &self.text[start - self.base..end - self.base],
            glyphs: Glyphs::from_vec(self.glyphs.all()[glyphs].to_vec()),
            ..*self
        }
    }

    /// Creates shaped text containing a hyphen.
    ///
    /// If `soft` is true, the item will map to plain text as a soft hyphen.
    /// Otherwise, it will map to a normal hyphen.
    pub fn hyphen(
        engine: &Engine,
        fallback: bool,
        base: &ShapedText<'a>,
        pos: usize,
        soft: bool,
    ) -> Option<Self> {
        let world = engine.world;
        let book = world.book();
        let fallback_func = if fallback {
            Some(|| book.select_fallback(None, base.variant, "-"))
        } else {
            None
        };
        let mut chain = families(base.styles)
            .filter(|family| family.covers().is_none_or(|c| c.is_match("-")))
            .map(|family| book.select(family.as_str(), base.variant))
            .chain(fallback_func.iter().map(|f| f()))
            .flatten();

        chain.find_map(|id| {
            let size = base.styles.resolve(TextElem::size);
            let variations = base.styles.get_cloned(TextElem::variations);
            let font = world
                .font(id)
                .map(|font| font.instantiate(base.variant, size, &variations))?;
            let ttf = font.ttf();
            let glyph_id = ttf.glyph_index('-')?;
            let x_advance = font.to_em(ttf.glyph_hor_advance(glyph_id)?);
            let (c, text) = if soft { (SHY, SHY_STR) } else { (HYPHEN, HYPHEN_STR) };

            Some(ShapedText {
                base: pos,
                text,
                dir: base.dir,
                sideways: base.sideways,
                combined: base.combined,
                lang: base.lang,
                region: base.region,
                styles: base.styles,
                variant: base.variant,
                glyphs: Glyphs::from_vec(vec![ShapedGlyph {
                    font,
                    glyph_id: glyph_id.0,
                    tracking_applied: false,
                    grid_locked: false,
                    x_advance,
                    x_offset: Em::zero(),
                    y_offset: Em::zero(),
                    size,
                    adjustability: Adjustability::default(),
                    range: pos..pos + text.len(),
                    safe_to_break: true,
                    c,
                    is_justifiable: false,
                    script: Script::Common,
                }]),
            })
        })
    }

    /// Find the subslice of glyphs that represent the given text range if both
    /// sides are safe to break.
    fn slice_safe_to_break(&self, text_range: Range) -> Option<&[ShapedGlyph]> {
        let Range { mut start, mut end } = text_range;
        if !self.dir.is_positive() {
            std::mem::swap(&mut start, &mut end);
        }

        let left = self.find_safe_to_break(start)?;
        let right = self.find_safe_to_break(end)?;
        Some(&self.glyphs[left..right])
    }

    /// Find the glyph offset matching the text index that is most towards the
    /// start of the text and safe-to-break.
    fn find_safe_to_break(&self, text_index: usize) -> Option<usize> {
        let ltr = self.dir.is_positive();

        // Handle edge cases.
        let len = self.glyphs.len();
        if text_index == self.base {
            return Some(if ltr { 0 } else { len });
        } else if text_index == self.base + self.text.len() {
            return Some(if ltr { len } else { 0 });
        }

        // Find any glyph with the text index.
        let found = self.glyphs.binary_search_by(|g: &ShapedGlyph| {
            let ordering = g.range.start.cmp(&text_index);
            if ltr { ordering } else { ordering.reverse() }
        });

        let mut idx = match found {
            Ok(idx) => idx,
            Err(idx) => {
                // Handle the special case where we break before a '\n'
                //
                // For example: (assume `a` is a CJK character with three bytes)
                // text:  " a     \n b  "
                // index:   0 1 2 3  4 5
                // text_index:    ^
                // glyphs:  0     .  1
                //
                // We will get found = Err(1), because '\n' does not have a
                // glyph. But it's safe to break here. Thus the following
                // condition:
                // - glyphs[0].end == text_index == 3
                // - text[3] == '\n'
                return (idx > 0
                    && self.glyphs[idx - 1].range.end == text_index
                    && self.text[text_index - self.base..].starts_with('\n'))
                .then_some(idx);
            }
        };

        // Search for the start-most glyph with the text index. This means
        // we take empty range glyphs at the start and leave those at the end
        // for the next line.
        let dec = if ltr { usize::checked_sub } else { usize::checked_add };
        while let Some(next) = dec(idx, 1) {
            if self.glyphs.get(next).is_none_or(|g| g.range.start != text_index) {
                break;
            }
            idx = next;
        }

        // RTL needs offset one because the left side of the range should be
        // exclusive and the right side inclusive, contrary to the normal
        // behaviour of ranges.
        self.glyphs[idx].safe_to_break.then_some(idx + usize::from(!ltr))
    }
}

impl Debug for ShapedText<'_> {
    fn fmt(&self, f: &mut Formatter) -> fmt::Result {
        self.text.fmt(f)
    }
}

/// Group a range of text by BiDi level and script, shape the runs and generate
/// items for them.
pub fn shape_range<'a>(
    items: &mut Vec<(Range, Item<'a>)>,
    engine: &Engine,
    text: &'a str,
    bidi: &BidiInfo<'a>,
    range: Range,
    styles: StyleChain<'a>,
    spacing: &[usize],
) {
    let script = styles.get(TextElem::script);
    let lang = styles.get(TextElem::lang);
    let region = styles.get(TextElem::region);
    let vertical = styles.get(TextElem::writing_mode).is_vertical();
    let punct_style = cjk_punct_style(lang, region);
    let mut process = |range: Range, level: BidiLevel, orientation: Orientation| {
        let sideways = orientation == Orientation::Sideways;
        let combined = orientation == Orientation::Combined;
        // Upright runs in vertical writing mode are laid out from top to
        // bottom in logical order. Sideways runs are typeset as if in a
        // horizontal layout (CSS `text-orientation: mixed`), so they keep
        // their bidi direction.
        let dir = if (vertical && !sideways && !combined) || level.is_ltr() {
            Dir::LTR
        } else {
            Dir::RTL
        };
        let shaped = shape(
            engine,
            range.start,
            &text[range.clone()],
            styles,
            dir,
            sideways,
            combined,
        );

        // Characters that are rotated by 90° in vertical text (brackets,
        // dashes, ellipses, the prolonged sound mark, …) rely on the font's
        // `vert` feature. If the font does not provide a rotated glyph, we set
        // the characters sideways instead: The page-level rotation then turns
        // them by 90° clockwise, which is exactly what vertical text needs.
        if vertical && !sideways && !combined {
            // The glyph index ranges that have to be rotated, with the upright
            // ones in between.
            let glyphs = shaped.glyphs.all();
            let mut segments = vec![];
            let mut start = 0;
            let mut rotated = false;
            for (i, glyph) in glyphs.iter().enumerate() {
                let needs = vertical::needs_rotation_fallback(
                    &glyph.font,
                    glyph.glyph_id,
                    glyph.c,
                    punct_style,
                );
                if needs != rotated {
                    if i > start {
                        segments.push((start, i, rotated));
                    }
                    start = i;
                    rotated = needs;
                }
            }
            if start < glyphs.len() {
                segments.push((start, glyphs.len(), rotated));
            }

            // Only split the run if there is something to rotate. The upright
            // segments keep the glyphs of the first shaping; only the rotated
            // ones are shaped again.
            if segments.iter().any(|&(_, _, rotated)| rotated) {
                for (i, j, rotated) in segments {
                    let start = glyphs[i].range.start;
                    let end = glyphs.get(j).map_or(range.end, |g| g.range.start);
                    let item = if rotated {
                        shape(
                            engine,
                            start,
                            &text[start..end],
                            styles,
                            dir,
                            true,
                            false,
                        )
                    } else {
                        shaped.sub_glyphs(i..j, start, end)
                    };
                    items.push((start..end, Item::Text(item)));
                }
                return;
            }
        }

        items.push((range, Item::Text(shaped)));
    };

    let mut prev_level = BidiLevel::ltr();
    let mut prev_script = Script::Unknown;
    let mut prev_orientation = Orientation::Horizontal;
    let mut cursor = range.start;

    // The orientation of each character, with the runs that
    // `text.combine-upright` combines into one em box.
    let orientations = if vertical {
        vertical::orientations(
            text,
            range.clone(),
            lang == Lang::VIETNAMESE,
            styles.get(TextElem::combine_upright),
            styles.get(TextElem::combine_upright_max),
            spacing,
        )
    } else {
        Vec::new()
    };
    let mut oi = 0;

    // Group by embedding level, script and orientation.  If the text's script
    // is explicitly set (rather than inferred from the glyphs), we keep the
    // script at an unchanging `Script::Unknown` so that only level changes
    // cause breaks.
    for i in range.clone() {
        if !text.is_char_boundary(i) {
            continue;
        }

        let level = bidi.levels[i];
        let curr_script = match script {
            Smart::Auto => {
                text[i..].chars().next().map_or(Script::Unknown, |c| c.script())
            }
            Smart::Custom(_) => Script::Unknown,
        };
        // Vietnamese words must stay intact when rotated, so even isolated
        // letters are set sideways.
        let orientation = if vertical {
            while orientations[oi].0 < i {
                oi += 1;
            }
            orientations[oi].1
        } else {
            Orientation::Horizontal
        };

        if level != prev_level
            || !is_compatible(curr_script, prev_script)
            || orientation != prev_orientation
        {
            if cursor < i {
                process(cursor..i, prev_level, prev_orientation);
            }
            cursor = i;
            prev_level = level;
            prev_script = curr_script;
            prev_orientation = orientation;
        } else if is_generic_script(prev_script) {
            prev_script = curr_script;
        }
    }

    process(cursor..range.end, prev_level, prev_orientation);
}

/// Whether this is not a specific script.
fn is_generic_script(script: Script) -> bool {
    matches!(script, Script::Unknown | Script::Common | Script::Inherited)
}

/// Whether these script can be part of the same shape run.
fn is_compatible(a: Script, b: Script) -> bool {
    is_generic_script(a) || is_generic_script(b) || a == b
}

/// Shape text into [`ShapedText`].
fn shape<'a>(
    engine: &Engine,
    base: usize,
    text: &'a str,
    styles: StyleChain<'a>,
    dir: Dir,
    sideways: bool,
    combined: bool,
) -> ShapedText<'a> {
    let size = styles.resolve(TextElem::size);
    let shift_settings = styles.get(TextElem::shift_settings);
    let lang = styles.get(TextElem::lang);
    let region = styles.get(TextElem::region);
    let mut ctx = ShapingContext {
        world: engine.world,
        size,
        glyphs: vec![],
        used: vec![],
        styles,
        variant: variant(styles),
        features: features(styles),
        variations: styles.get_cloned(TextElem::variations),
        fallback: styles.get(TextElem::fallback),
        dir,
        sideways: sideways || combined,
        combined,
        lang,
        punct_style: cjk_punct_style(lang, region),
        shift_settings,
    };

    if !text.is_empty() {
        shape_segment(&mut ctx, base, text, families(styles));
    }

    apply_spacing(&mut ctx);
    calculate_adjustability(&mut ctx);
    apply_tracking(&mut ctx);

    #[cfg(debug_assertions)]
    assert_all_glyphs_in_range(&ctx.glyphs, text, base..(base + text.len()));
    #[cfg(debug_assertions)]
    assert_glyph_ranges_in_order(&ctx.glyphs, dir);

    ShapedText {
        base,
        text,
        dir,
        sideways,
        combined,
        lang,
        region,
        styles,
        variant: ctx.variant,
        glyphs: Glyphs::from_vec(ctx.glyphs),
    }
}

/// Holds shaping results and metadata common to all shaped segments.
struct ShapingContext<'a> {
    world: Tracked<'a, dyn World + 'a>,
    glyphs: Vec<ShapedGlyph>,
    used: Vec<FontInstance>,
    styles: StyleChain<'a>,
    size: Abs,
    variant: FontVariant,
    features: Vec<rustybuzz::Feature>,
    variations: FontVariations,
    fallback: bool,
    dir: Dir,
    /// Whether the text is rotated sideways within vertical writing mode.
    sideways: bool,
    /// Whether the text is combined into a single em box (縦中横).
    combined: bool,
    /// The text language.
    lang: Lang,
    /// The CJK punctuation style of the text's language and region.
    punct_style: CjkPunctStyle,
    shift_settings: Option<ShiftSettings>,
}

pub trait SharedShapingContext<'a> {
    fn world(&self) -> Tracked<'a, dyn World + 'a>;

    /// Font families that have been used with unlimited coverage.
    ///
    /// These font families are considered exhausted and will not be used again,
    /// even if they are declared again (e.g., during fallback after normal selection).
    fn used(&mut self) -> &mut Vec<FontInstance>;

    fn first(&self) -> Option<&FontInstance>;

    fn variant(&self) -> FontVariant;

    fn fallback(&self) -> bool;

    /// The text size (for optical size axis in variable fonts).
    fn size(&self) -> Abs;

    /// Custom font variations from the style chain.
    fn variations(&self) -> &FontVariations;
}

impl<'a> SharedShapingContext<'a> for ShapingContext<'a> {
    fn world(&self) -> Tracked<'a, dyn World + 'a> {
        self.world
    }

    fn used(&mut self) -> &mut Vec<FontInstance> {
        &mut self.used
    }

    fn first(&self) -> Option<&FontInstance> {
        self.used.first()
    }

    fn variant(&self) -> FontVariant {
        self.variant
    }

    fn fallback(&self) -> bool {
        self.fallback
    }

    fn size(&self) -> Abs {
        self.size
    }

    fn variations(&self) -> &FontVariations {
        &self.variations
    }
}

pub fn get_font_and_covers<'a, C, F>(
    ctx: &mut C,
    text: &str,
    mut families: impl Iterator<Item = &'a FontFamily>,
    mut shape_tofus: F,
) -> Option<(FontInstance, Option<&'a Regex>)>
where
    C: SharedShapingContext<'a>,
    F: FnMut(&mut C, &str, FontInstance),
{
    // Find the next available family.
    let world = ctx.world();
    let book = world.book();
    let mut selection = None;
    let mut covers = None;
    for family in families.by_ref() {
        selection = book
            .select(family.as_str(), ctx.variant())
            .and_then(|id| world.font(id))
            .map(|font| font.instantiate(ctx.variant(), ctx.size(), ctx.variations()))
            .filter(|font| !ctx.used().contains(font));
        if selection.is_some() {
            covers = family.covers();
            break;
        }
    }

    // Do font fallback if the families are exhausted and fallback is enabled.
    if selection.is_none() && ctx.fallback() {
        let first = ctx.first().map(|font| font.info());
        selection = book
            .select_fallback(first, ctx.variant(), text)
            .and_then(|id| world.font(id))
            .map(|font| font.instantiate(ctx.variant(), ctx.size(), ctx.variations()))
            .filter(|font| !ctx.used().contains(font));
    }

    // Extract the font id or shape notdef glyphs if we couldn't find any font.
    let Some(font) = selection else {
        if let Some(font) = ctx.used().first().cloned() {
            shape_tofus(ctx, text, font);
        }
        return None;
    };

    // This font has been exhausted and will not be used again.
    if covers.is_none() {
        ctx.used().push(font.clone());
    }

    Some((font, covers))
}

/// Shape text with font fallback using the `families` iterator.
fn shape_segment<'a>(
    ctx: &mut ShapingContext<'a>,
    base: usize,
    text: &str,
    mut families: impl Iterator<Item = &'a FontFamily> + Clone,
) {
    // Don't try shaping newlines, tabs, or default ignorables.
    if text
        .chars()
        .all(|c| c == '\n' || c == '\t' || is_default_ignorable(c))
    {
        return;
    }

    let Some((font, covers)) =
        get_font_and_covers(ctx, text, families.by_ref(), |ctx, text, font| {
            shape_tofus(ctx, base, text, &font);
        })
    else {
        return;
    };

    // Whether the glyphs are set upright in vertical writing mode.
    let upright = ctx.styles.get(TextElem::writing_mode).is_vertical()
        && !ctx.sideways;

    // Korean vertical writing uses other punctuation marks than horizontal
    // writing (klreq 6.1.2, 6.1.3). They are substituted before shaping, so
    // that the font's vertical alternates apply to them. The text itself keeps
    // the original characters, which the glyphs' ranges refer to.
    let substituted = if ctx.lang == Lang::KOREAN
        && ctx.styles.get(TextElem::writing_mode).is_vertical()
        && !ctx.combined
    {
        korean::substitute(text, &font, ctx.sideways)
    } else {
        None
    };
    let shaped_text = substituted.as_ref().map_or(text, |s| s.text());
    let source = |offset: usize| match &substituted {
        Some(substituted) => substituted.map(offset),
        None => offset,
    };

    // Fill the buffer with our text.
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(shaped_text);
    buffer.set_language(language(ctx.styles));
    if let Some(script) = ctx.styles.get(TextElem::script).custom().and_then(|script| {
        rustybuzz::Script::from_iso15924_tag(Tag::from_bytes(script.as_bytes()))
    }) {
        buffer.set_script(script);
    }

    buffer.set_direction(if upright {
        rustybuzz::Direction::TopToBottom
    } else {
        match ctx.dir {
            Dir::LTR => rustybuzz::Direction::LeftToRight,
            Dir::RTL => rustybuzz::Direction::RightToLeft,
            _ => unimplemented!("vertical text layout"),
        }
    });
    buffer.guess_segment_properties();

    // By default, Harfbuzz will create zero-width space glyphs for default
    // ignorables. This is probably useful for GUI apps that want noticeable
    // effects on the cursor for those, but for us it's not useful and hurts
    // text extraction.
    buffer.set_flags(BufferFlags::REMOVE_DEFAULT_IGNORABLES);

    let (script_shift, script_compensation, scale, shift_feature) = ctx
        .shift_settings
        .map_or((Em::zero(), Em::zero(), Em::one(), None), |settings| {
            determine_shift(text, &font, settings)
        });

    let has_shift_feature = shift_feature.is_some();
    if let Some(feat) = shift_feature {
        // Temporarily push the feature.
        ctx.features.push(feat);
    }

    // Prepare the shape plan. This plan depends on direction, script, language,
    // and features, but is independent from the text and can thus be memoized.
    let plan = create_shape_plan(
        &font,
        buffer.direction(),
        buffer.script(),
        buffer.language().as_ref(),
        &ctx.features,
    );

    if has_shift_feature {
        ctx.features.pop();
    }

    // Shape!
    let buffer = rustybuzz::shape_with_plan(font.rusty(), &plan, buffer);
    let infos = buffer.glyph_infos();
    let pos = buffer.glyph_positions();
    let ltr = ctx.dir.is_positive();

    // Whether the character at the given offset is covered by the coverage.
    let is_covered = |offset| {
        let end = text[offset..]
            .char_indices()
            .nth(1)
            .map(|(i, _)| offset + i)
            .unwrap_or(text.len());
        covers.is_none_or(|cov| cov.is_match(&text[offset..end]))
    };

    // Collect the shaped glyphs, doing fallback and shaping parts again with
    // the next font if necessary.
    let mut i = 0;
    while i < infos.len() {
        let info = &infos[i];
        let cluster = info.cluster as usize;

        // The offset of the cluster in the original text.
        let offset = source(cluster);

        // Add the glyph to the shaped output.
        if info.glyph_id != 0 && is_covered(offset) {
            // Assume we have the following sequence of (glyph_id, cluster):
            // [(120, 0), (80, 0), (3, 3), (755, 4), (69, 4), (424, 13),
            //  (63, 13), (193, 25), (80, 25), (3, 31)
            //
            // We then want the sequence of (glyph_id, text_range) to look as follows:
            // [(120, 0..3), (80, 0..3), (3, 3..4), (755, 4..13), (69, 4..13),
            //  (424, 13..25), (63, 13..25), (193, 25..31), (80, 25..31), (3, 31..x)]
            //
            // Each glyph in the same cluster should be assigned the full text
            // range. This is necessary because only this way krilla can
            // properly assign `ActualText` attributes in complex shaping
            // scenarios.

            // The start of the glyph's text range.
            let start = base + offset;

            // Determine the end of the glyph's text range.
            let mut k = i;
            let step: isize = if ltr { 1 } else { -1 };
            let end = loop {
                // If we've reached the end of the glyphs, the `end` of the
                // range should be the end of the full text.
                let Some((next, next_info)) = k
                    .checked_add_signed(step)
                    .and_then(|n| infos.get(n).map(|info| (n, info)))
                else {
                    break base + text.len();
                };

                // If the cluster doesn't match anymore, we've reached the end.
                if next_info.cluster != info.cluster {
                    break base + source(next_info.cluster as usize);
                }

                k = next;
            };

            let c = shaped_text[cluster..].chars().next().unwrap();
            let script = c.script();
            let (x_advance, mut x_offset, mut y_offset) = if upright {
                let metrics =
                    vmetrics::metrics(&font, info.glyph_id as u16, c, Some(&pos[i]));
                (metrics.advance, metrics.origin_along, metrics.origin_across)
            } else {
                (
                    font.to_em(pos[i].x_advance),
                    font.to_em(pos[i].x_offset) + script_compensation,
                    font.to_em(pos[i].y_offset) + script_shift,
                )
            };

            // In vertical writing mode, the marks and the small kana do not
            // change their glyph, but they move within the em box. Fonts do
            // this through the `vert` feature; if the font did not substitute
            // a vertical glyph, we move the ink ourselves. Taiwanese style
            // additionally centers the marks, which overrides the font's
            // corner-positioned `vert` glyph.
            if upright
                && let Some(position) =
                    vertical::vertical_punct_position(c, ctx.punct_style)
            {
                // Whether the font substituted a vertical glyph. If the
                // glyph id is still the one of the character itself, no
                // substitution took place.
                let substituted = !font
                    .ttf()
                    .glyph_index(c)
                    .is_some_and(|id| id.0 == info.glyph_id as u16);
                let reposition = match position {
                    // The font already placed the ink in the corner.
                    vertical::PunctPosition::Corner => !substituted,
                    // Taiwanese style centers the marks, which overrides
                    // the font's corner-positioned glyph.
                    vertical::PunctPosition::Center => true,
                };
                if reposition {
                    // `x_offset` runs down the line and `y_offset` across
                    // it, towards the right of the page.
                    if let Some((across, along)) = vertical::punct_ink_shift(
                        &font,
                        info.glyph_id as u16,
                        position,
                        x_offset,
                        y_offset,
                    ) {
                        y_offset += across;
                        x_offset += along;
                    }
                }
            }

            ctx.glyphs.push(ShapedGlyph {
                font: font.clone(),
                glyph_id: info.glyph_id as u16,
                tracking_applied: false,
                x_advance,
                x_offset,
                y_offset,
                size: scale.at(ctx.size),
                adjustability: Adjustability::default(),
                range: start..end,
                safe_to_break: !info.unsafe_to_break(),
                c,
                is_justifiable: is_justifiable(
                    c,
                    script,
                    x_advance,
                    Adjustability::default().stretchability,
                ),
                script,
                grid_locked: false,
            });
        } else {
            // First, search for the end of the tofu sequence.
            let k = i;
            while infos.get(i + 1).is_some_and(|info| {
                info.glyph_id == 0 || !is_covered(source(info.cluster as usize))
            }) {
                i += 1;
            }

            // Then, determine the start and end text index for the tofu
            // sequence.
            //
            // Examples:
            // Everything is shown in visual order. Tofus are written as "_".
            // We want to find out that the tofus span the text `2..6`.
            // Note that the clusters are longer than 1 char.
            //
            // Left-to-right:
            // Text:     h a l i h a l l o
            // Glyphs:   A   _   _   C   E
            // Clusters: 0   2   4   6   8
            //              k=1 i=2
            //
            // Right-to-left:
            // Text:     O L L A H I L A H
            // Glyphs:   E   C   _   _   A
            // Clusters: 8   6   4   2   0
            //                  k=2 i=3
            let start = source(infos[if ltr { k } else { i }].cluster as usize);
            let end = if ltr { i.checked_add(1) } else { k.checked_sub(1) }
                .and_then(|last| infos.get(last))
                .map_or(text.len(), |info| source(info.cluster as usize));

            // Trim half-baked cluster.
            let remove = base + start..base + end;
            while ctx.glyphs.last().is_some_and(|g| remove.contains(&g.range.start)) {
                ctx.glyphs.pop();
            }

            // Recursively shape the tofu sequence with the next family.
            shape_segment(ctx, base + start, &text[start..end], families.clone());
        }

        i += 1;
    }

    ctx.used.pop();
}

/// Returns a `(script_shift, script_compensation, scale, feature)` quadruplet
/// describing how to produce scripts.
///
/// Those values determine how the rendered text should be transformed to
/// display sub-/super-scripts. If the OpenType feature can be used, the
/// rendered text should not be transformed in any way, and so those values are
/// neutral (`(0, 0, 1, None)`). If scripts should be synthesized, those values
/// determine how to transform the rendered text to display scripts as expected.
fn determine_shift(
    text: &str,
    font: &FontInstance,
    settings: ShiftSettings,
) -> (Em, Em, Em, Option<Feature>) {
    settings
        .typographic
        .then(|| {
            // If typographic scripts are enabled (i.e., we want to use the
            // OpenType feature instead of synthesizing if possible), we add
            // "subs"/"sups" to the feature list if supported by the font.
            // In case of a problem, we just early exit
            let gsub = font.rusty().tables().gsub?;
            let lookups = gsub.features.find(settings.kind.feature())?.lookup_indices;
            text.chars()
                .all(|c| {
                    let Some(i) = font.rusty().glyph_index(c) else { return false };
                    lookups
                        .into_iter()
                        .filter_map(|i| gsub.lookups.get(i))
                        .flat_map(|lookup| {
                            lookup.subtables.into_iter::<SubstitutionSubtable>()
                        })
                        .any(|subtable| subtable.coverage().contains(i))
                })
                .then(|| {
                    // If we can use the OpenType feature, we can keep the text
                    // as is.
                    (
                        Em::zero(),
                        Em::zero(),
                        Em::one(),
                        Some(Feature::new(settings.kind.feature(), 1, ..)),
                    )
                })
        })
        // Reunite the cases where `typographic` is `false` or where using the
        // OpenType feature would not work.
        .flatten()
        .unwrap_or_else(|| {
            let script_metrics = settings.kind.read_metrics(font.metrics());
            (
                settings.shift.unwrap_or(script_metrics.vertical_offset),
                script_metrics.horizontal_offset,
                settings.size.unwrap_or(script_metrics.height),
                None,
            )
        })
}

/// Create a shape plan.
#[comemo::memoize]
pub fn create_shape_plan(
    font: &FontInstance,
    direction: rustybuzz::Direction,
    script: rustybuzz::Script,
    language: Option<&rustybuzz::Language>,
    features: &[rustybuzz::Feature],
) -> Arc<ShapePlan> {
    Arc::new(rustybuzz::ShapePlan::new(
        font.rusty(),
        direction,
        Some(script),
        language,
        features,
    ))
}

/// Shape the text with tofus from the given font.
fn shape_tofus(ctx: &mut ShapingContext, base: usize, text: &str, font: &FontInstance) {
    let upright = ctx.styles.get(TextElem::writing_mode).is_vertical()
        && !ctx.sideways;
    let add_glyph = |(cluster, c): (usize, char)| {
        let start = base + cluster;
        let end = start + c.len_utf8();
        let script = c.script();
        let (x_advance, x_offset, y_offset) = if upright {
            let metrics = vmetrics::metrics(font, 0, c, None);
            (metrics.advance, metrics.origin_along, metrics.origin_across)
        } else {
            (font.x_advance(0).unwrap_or_default(), Em::zero(), Em::zero())
        };
        ctx.glyphs.push(ShapedGlyph {
            font: font.clone(),
            glyph_id: 0,
            tracking_applied: false,
            x_advance,
            x_offset,
            y_offset,
            size: ctx.size,
            grid_locked: false,
            adjustability: Adjustability::default(),
            range: start..end,
            safe_to_break: true,
            c,
            is_justifiable: is_justifiable(
                c,
                script,
                x_advance,
                Adjustability::default().stretchability,
            ),
            script,
        });
    };
    if ctx.dir.is_positive() {
        text.char_indices().for_each(add_glyph);
    } else {
        text.char_indices().rev().for_each(add_glyph);
    }
}

/// Apply text spacing to the shaped glyphs.
fn apply_spacing(ctx: &mut ShapingContext) {
    let spacing = ctx.styles.get(TextElem::spacing);

    for glyph in &mut ctx.glyphs {
        if glyph.is_space() {
            // Make non-breaking space same width as normal space.
            if glyph.c == '\u{00A0}' {
                glyph.x_advance -= nbsp_delta(&glyph.font).unwrap_or_default();
            }
            glyph.x_advance = spacing
                .map(|length| Em::from_length(length, glyph.size))
                .relative_to(glyph.x_advance);
        }
    }
}

/// Apply tracking to the shaped glyphs.
fn apply_tracking(ctx: &mut ShapingContext) {
    let tracking = ctx.styles.get(TextElem::tracking);
    if tracking.is_zero() {
        return;
    }

    let mut glyphs = ctx.glyphs.iter_mut().peekable();
    while let Some(glyph) = glyphs.next() {
        if glyphs
            .peek()
            .is_some_and(|next| glyph.range.start != next.range.start)
        {
            glyph.x_advance += Em::from_length(tracking, glyph.size);
            glyph.tracking_applied = true;
        }
    }
}

/// Calculate stretchability and shrinkability of each glyph,
/// and CJK punctuation adjustments according to Chinese Layout Requirements.
/// Whether `text.punct-adjust: "half"` compresses this punctuation mark to
/// half an em box.
///
/// The reading marks (`，、；：`) and the paired punctuation (brackets and
/// quotation marks) take half a box. The sentence-final marks (`。？！．`) keep
/// a full box: their ink sits in its first half, so the second half is the
/// 句末二分アキ that 中华书局-style typesetting leaves after a full stop.
fn is_half_width_punct(c: char) -> bool {
    matches!(
        c,
        '，' | '、' | '；' | '：'
            | '「' | '」' | '『' | '』'
            | '《' | '》' | '〈' | '〉'
            | '（' | '）' | '【' | '】'
            | '〔' | '〕' | '〖' | '〗'
            // The vertical presentation forms of the corner and square
            // brackets.
            | '\u{FE41}' | '\u{FE42}' | '\u{FE43}' | '\u{FE44}'
            | '\u{201C}' | '\u{201D}' | '\u{2018}' | '\u{2019}'
    )
}

/// Whether `text.punct-adjust: "half"` keeps this punctuation mark at a full
/// em box.
///
/// The sentence-final marks stay a whole cell wide: their ink already sits in
/// the first half of the box, so the second half is the 句末二分アキ that
/// 中华书局-style typesetting leaves after a full stop.
fn is_sentence_final_punct(c: char) -> bool {
    matches!(c, '。' | '．' | '？' | '！' | '\u{FF61}')
}

/// The minimum advance of a fullwidth character, in em.
///
/// Punctuation is only compressed to half an em box if it is (nearly)
/// fullwidth to begin with.
const FULL_WIDTH_ADVANCE: f64 = 0.9;

/// Moves the ink of a glyph into its (halved) box.
///
/// The glyph's ink is measured along the advance direction. If it reaches
/// beyond the end of the box, it is moved back so that it does not cover the
/// next character. If it fits into the box, but does not start at its
/// beginning, it is moved to the start, which is where the ink of a
/// compressed mark belongs (中华书局 style).
fn compensate_ink(glyph: &mut ShapedGlyph) {
    let Some((lo, hi)) = ink_extent(glyph) else { return };
    let advance = glyph.x_advance;

    // The ink's extent relative to the start of the box.
    let start = glyph.x_offset + lo;
    let end = glyph.x_offset + hi;

    let shift = if end > advance {
        // The ink reaches into the next box: Move it back.
        advance - end
    } else if start > Em::zero() && end - start <= advance {
        // The ink fits, but does not start at the beginning of the box.
        -start
    } else {
        Em::zero()
    };

    glyph.x_offset += shift;
}

/// The extent of a glyph's ink along the advance direction, relative to the
/// glyph's origin, in em.
///
/// This is only used for upright glyphs in vertical writing mode, which advance
/// along the line, i.e. along the font's `y` axis (inverted, since the font's
/// `y` axis points up).
fn ink_extent(glyph: &ShapedGlyph) -> Option<(Em, Em)> {
    if glyph.glyph_id == 0 {
        return None;
    }

    let font = &glyph.font;
    let (_, y_min, _, y_max) = vertical::glyph_ink(font, glyph.glyph_id)?;

    // The glyph is set upright in vertical writing mode, so it advances along
    // the line, which is the font's `y` axis (inverted, since the font's `y`
    // axis points up).
    Some((-font.to_em(y_max), -font.to_em(y_min)))
}

/// Applies the Korean rules for vertical writing to the shaped glyphs.
///
/// Fullwidth punctuation keeps its full em box: Its letter face sits at a
/// standardized position within the character frame and the rest of the frame
/// is a user-controlled area, so it is not compressed automatically (klreq
/// 4.1.2). When a line is adjusted, the inter-character width is not widened
/// at the contexts that klreq 7.2.2 lists, so that characters and symbols that
/// belong together stay grouped.
fn apply_korean_vertical_rules(ctx: &mut ShapingContext, adjust: PunctAdjust) {
    // With `punct-adjust: half`, the user explicitly asks for half-width
    // punctuation.
    if !matches!(adjust, PunctAdjust::Half) {
        for glyph in &mut ctx.glyphs {
            if glyph.is_cjk_punctuation() {
                glyph.adjustability = Adjustability::default();
                glyph.grid_locked = true;
            }
        }
    }

    // klreq 7.1.4: Within a string of footnote numbers (a super- or subscript
    // run), the inter-character width is not widened either.
    let script = ctx.shift_settings.is_some();

    // The boundaries at which the inter-character width may not be widened.
    // Glyphs of the same cluster always stay together. Justification widens the
    // gap after a glyph (and, through the adjustability, before the next one).
    for i in (1..ctx.glyphs.len()).rev() {
        let (before, after) = ctx.glyphs.split_at_mut(i);
        let (before, after) = (&mut before[i - 1], &mut after[0]);
        if before.range.start == after.range.start
            || !(script || korean::no_widen_between(before.c, after.c))
        {
            continue;
        }

        before.is_justifiable = false;
        before.adjustability.stretchability.1 = Em::zero();
        after.adjustability.stretchability.0 = Em::zero();
    }
}

fn calculate_adjustability(ctx: &mut ShapingContext) {
    let style = ctx.punct_style;
    let limits = ctx.styles.get(ParElem::justification_limits);
    let adjust = ctx.styles.get_cloned(TextElem::punct_adjust);

    let mut glyphs = ctx.glyphs.iter_mut().peekable();
    while let Some(glyph) = glyphs.next() {
        // Do not apply adjustability to a glyph if there is another one in the
        // same cluster.
        let stretchable =
            glyphs.peek().is_none_or(|next| glyph.range.start != next.range.start);

        glyph.adjustability =
            glyph.base_adjustability(style, &limits, stretchable, adjust);
    }

    // Korean vertical writing: Fullwidth punctuation keeps its em box and the
    // inter-character width is not widened where characters and symbols belong
    // together (klreq 4.1.2, 7.2.2).
    if ctx.lang == Lang::KOREAN && ctx.styles.get(TextElem::writing_mode).is_vertical()
    {
        apply_korean_vertical_rules(ctx, adjust);
    }

    // With `text.punct-adjust: solid`, fullwidth punctuation is never
    // compressed: neither by the consecutive-punctuation rules nor by
    // justification.
    let punct_adjust = ctx.styles.get_cloned(TextElem::punct_adjust);
    if matches!(punct_adjust, PunctAdjust::Solid) {
        for glyph in &mut ctx.glyphs {
            if glyph.is_cjk_punctuation() {
                glyph.adjustability = Adjustability::default();
                glyph.grid_locked = true;
            }
        }
        return;
    }

    // With `text.punct-adjust: half`, the reading marks and the paired
    // punctuation take half an em box, with the ink at the start of the box,
    // while the sentence-final marks keep a full em box (their ink already
    // sits in its first half). This is the 中华书局 point-edition style.
    //
    // Halving the advance is enough: the glyph's ink is not moved, so it
    // stays where the font (or `punct_ink_shift`) put it, which is the start
    // of the box in both writing modes. The glyph is locked against
    // justification and against the consecutive-punctuation rules, so the
    // half box survives line breaking and justification.
    if matches!(punct_adjust, PunctAdjust::Half) {
        // Whether the glyphs are set upright in vertical writing mode. In that
        // case, the advance runs along the line, which is the font's `y` axis.
        let upright = ctx.styles.get(TextElem::writing_mode).is_vertical()
            && !ctx.sideways;

        for glyph in &mut ctx.glyphs {
            if is_half_width_punct(glyph.c) {
                glyph.adjustability = Adjustability::default();
                glyph.grid_locked = true;
                // The half box must not grow back through `extra_justification`.
                glyph.is_justifiable = false;

                // Only fullwidth punctuation is compressed. A mark that is
                // already half an em wide (e.g. the western quotation marks in
                // a proportional font) would be squeezed to a quarter of an em
                // otherwise.
                if glyph.x_advance.get() >= FULL_WIDTH_ADVANCE {
                    glyph.x_advance = Em::new(glyph.x_advance.get() / 2.0);
                    // The ink has to stay inside the halved box. Otherwise it
                    // would reach into the box of the next character.
                    if upright {
                        compensate_ink(glyph);
                    }
                }
            } else if is_sentence_final_punct(glyph.c) {
                glyph.adjustability = Adjustability::default();
                glyph.grid_locked = true;
            }
        }
        return;
    }

    // Languages without CJK punctuation rules keep the natural width of their
    // punctuation; no consecutive punctuation adjustment.
    if matches!(style, CjkPunctStyle::None) {
        return;
    }

    let mut glyphs = ctx.glyphs.iter_mut().peekable();
    while let Some(glyph) = glyphs.next() {
        // CNS style needs not further adjustment.
        if glyph.is_cjk_punctuation() && matches!(style, CjkPunctStyle::Cns) {
            continue;
        }

        // Now we apply consecutive punctuation adjustment, specified in Chinese Layout.
        // Requirements, section 3.1.6.1 Punctuation Adjustment Space, and Japanese Layout
        // Requirements, section 3.1 Line Composition Rules for Punctuation Marks
        let Some(next) = glyphs.peek_mut() else { continue };
        let width = glyph.x_advance;
        let delta = width / 2.0;
        if glyph.is_cjk_punctuation()
            && next.is_cjk_punctuation()
            && (glyph.shrinkability().1 + next.shrinkability().0) >= delta
        {
            let left_delta = glyph.shrinkability().1.min(delta);
            glyph.shrink_right(left_delta);
            next.shrink_left(delta - left_delta);
        }
    }

    // With `text.punct-adjust: grid`, every CJK character occupies exactly one
    // cell of the character grid when a line is broken or justified: Punctuation
    // keeps its full em box and the other CJK characters are neither stretched
    // nor shrunk, so that a line never depends on squeezed characters to fit.
    // The rule-based adjustments above (consecutive punctuation, line start and
    // line end) stay in effect.
    if matches!(punct_adjust, PunctAdjust::Grid) {
        for glyph in &mut ctx.glyphs {
            if glyph.is_cjk_punctuation() || glyph.is_cj_script() {
                glyph.grid_locked = true;
                glyph.is_justifiable = false;
            }
        }
    }
}

/// Difference between non-breaking and normal space.
fn nbsp_delta(font: &FontInstance) -> Option<Em> {
    let space = font.ttf().glyph_index(' ')?.0;
    let nbsp = font.ttf().glyph_index('\u{00A0}')?.0;
    Some(font.x_advance(nbsp)? - font.x_advance(space)?)
}

/// Returns true if all glyphs in `glyphs` have ranges within the range `range`.
#[cfg(debug_assertions)]
fn assert_all_glyphs_in_range(glyphs: &[ShapedGlyph], text: &str, range: Range) {
    if glyphs
        .iter()
        .any(|g| g.range.start < range.start || g.range.end > range.end)
    {
        panic!("one or more glyphs in {text:?} fell out of range");
    }
}

/// Asserts that the ranges of `glyphs` is in the proper order according to
/// `dir`.
///
/// This asserts instead of returning a bool in order to provide a more
/// informative message when the invariant is violated.
#[cfg(debug_assertions)]
fn assert_glyph_ranges_in_order(glyphs: &[ShapedGlyph], dir: Dir) {
    if glyphs.is_empty() {
        return;
    }

    // Iterator::is_sorted and friends are unstable as of Rust 1.70.0
    for i in 0..(glyphs.len() - 1) {
        let a = &glyphs[i];
        let b = &glyphs[i + 1];
        let ord = a.range.start.cmp(&b.range.start);
        let ord = if dir.is_positive() { ord } else { ord.reverse() };
        if ord == std::cmp::Ordering::Greater {
            panic!(
                "glyph ranges should be monotonically {}, \
                 but found glyphs out of order:\n\n\
                 first: {a:#?}\nsecond: {b:#?}",
                if dir.is_positive() { "increasing" } else { "decreasing" },
            );
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum CjkPunctStyle {
    /// Standard GB/T 15834-2011, used mostly in mainland China.
    Gb,
    /// Standard by Taiwan Ministry of Education, used in Taiwan and Hong Kong.
    Cns,
    /// Standard JIS X 4051, used in Japan.
    Jis,
    /// No CJK punctuation adjustment. Korean and Vietnamese use Western
    /// punctuation by default and have no compression rules of their own, so
    /// their fullwidth punctuation keeps its natural width. Brackets still
    /// behave as opening/closing punctuation.
    None,
}

pub fn cjk_punct_style(lang: Lang, region: Option<Region>) -> CjkPunctStyle {
    match (lang, region.as_ref().map(Region::as_str)) {
        (Lang::CHINESE, Some("TW" | "HK")) => CjkPunctStyle::Cns,
        (Lang::JAPANESE, _) => CjkPunctStyle::Jis,
        (Lang::KOREAN | Lang::VIETNAMESE, _) => CjkPunctStyle::None,
        // zh-CN, zh-SG, zh-MY use GB-style punctuation,
        _ => CjkPunctStyle::Gb,
    }
}

/// Whether the glyph is a space.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\u{00A0}' | '　')
}

/// Whether the glyph is part of Chinese or Japanese script (i.e. CJ, not CJK).
/// The function is dedicated to typesetting Chinese or Japanese, which do not
/// have spaces between words, so K is not checked here.
fn is_cj_script(c: char, script: Script) -> bool {
    use Script::*;
    // U+30FC: Katakana-Hiragana Prolonged Sound Mark
    matches!(script, Hiragana | Katakana | Han) || c == '\u{30FC}'
}

/// See <https://www.w3.org/TR/clreq/#punctuation_width_adjustment>
fn is_cjk_left_aligned_punctuation(
    c: char,
    x_advance: Em,
    stretchability: (Em, Em),
    style: CjkPunctStyle,
) -> bool {
    use CjkPunctStyle::*;

    // CJK quotation marks shares codepoints with latin quotation marks.
    // But only the CJK ones have full width.
    if matches!(c, '”' | '’') && x_advance + stretchability.1 == Em::one() {
        return true;
    }

    if matches!(style, Gb | Jis) && matches!(c, '，' | '。' | '．' | '、' | '：' | '；')
    {
        return true;
    }

    if matches!(style, Gb) && matches!(c, '？' | '！') {
        // In GB style, exclamations and question marks are also left aligned
        // and can be adjusted. Note that they are not adjustable in other
        // styles.
        return true;
    }

    // See CLReq appendix A.3 https://www.w3.org/TR/clreq/#table_of_bracket_indication_punctuation_marks
    // and JLReq appendix A.2 https://www.w3.org/TR/jlreq/?lang=ja#cl-02
    matches!(
        c,
        '》' | '）'
            | '』'
            | '」'
            | '】'
            | '〗'
            | '〕'
            | '〉'
            | '］'
            | '｝'
            | '｠'
            | '〙'
            | '〟'
            // The vertical presentation forms of the closing brackets.
            | '\u{FE42}' | '\u{FE44}'
    )
}

/// See <https://www.w3.org/TR/clreq/#punctuation_width_adjustment>
fn is_cjk_right_aligned_punctuation(
    c: char,
    x_advance: Em,
    stretchability: (Em, Em),
) -> bool {
    // CJK quotation marks shares codepoints with latin quotation marks.
    // But only the CJK ones have full width.
    if matches!(c, '“' | '‘') && x_advance + stretchability.0 == Em::one() {
        return true;
    }
    // See CLReq appendix A.3 https://www.w3.org/TR/clreq/#table_of_bracket_indication_punctuation_marks
    // and JLReq appendix A.1 https://www.w3.org/TR/jlreq/?lang=ja#cl-01
    matches!(
        c,
        '《' | '（'
            | '『'
            | '「'
            | '【'
            | '〖'
            | '〔'
            | '〈'
            | '［'
            | '｛'
            | '｟'
            | '〘'
            | '〝'
            // The vertical presentation forms of the opening brackets.
            | '\u{FE41}' | '\u{FE43}'
    )
}

/// See <https://www.w3.org/TR/clreq/#punctuation_width_adjustment>
fn is_cjk_center_aligned_punctuation(c: char, style: CjkPunctStyle) -> bool {
    if matches!(style, CjkPunctStyle::Cns)
        && matches!(c, '，' | '。' | '．' | '、' | '：' | '；')
    {
        return true;
    }

    // U+30FB: Katakana Middle Dot
    // U+00B7: Middle Dot
    matches!(c, '\u{30FB}' | '\u{00B7}')
}

/// Whether the glyph is justifiable.
///
/// Quotations in latin script and CJK are unfortunately the same codepoint
/// (U+2018, U+2019, U+201C, U+201D), but quotations in Chinese must be
/// fullwidth. This heuristics can therefore fail for monospace latin fonts.
/// However, since monospace fonts are usually not justified this edge case
/// should be rare enough.
fn is_justifiable(
    c: char,
    script: Script,
    x_advance: Em,
    stretchability: (Em, Em),
) -> bool {
    // punctuation style is not relevant here.
    let style = CjkPunctStyle::Gb;
    is_space(c)
        || is_cj_script(c, script)
        || is_cjk_left_aligned_punctuation(c, x_advance, stretchability, style)
        || is_cjk_right_aligned_punctuation(c, x_advance, stretchability)
        || is_cjk_center_aligned_punctuation(c, style)
}
