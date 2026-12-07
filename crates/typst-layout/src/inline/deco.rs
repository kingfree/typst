use kurbo::{BezPath, Line, ParamCurve};
use ttf_parser::{GlyphId, OutlineBuilder, Rect};
use typst_library::layout::{Abs, Em, Frame, FrameItem, Point, Size};
use typst_library::text::{
    BottomEdge, DecoLine, Decoration, TextEdgeBounds, TextItem, TopEdge,
};
use typst_library::visualize::{FixedStroke, Geometry};
use typst_syntax::Span;

use crate::shapes::styled_rect;

/// Where a run's glyphs sit in the transposed frame of vertical writing mode.
///
/// `evade` needs the glyph outlines in the frame the decoration is drawn in.
#[derive(Debug, Copy, Clone)]
pub enum Placement {
    /// The item is placed at this position in the transposed frame; its glyphs
    /// advance along the line.
    Sideways(Point),
    /// The item is placed at `(pen, 0)` in a frame that is rotated by 90°
    /// counter-clockwise and pushed at `(offset, baseline)`. Its glyphs advance
    /// downwards, so the font's x axis runs across the line (towards the start
    /// of the block axis) and its y axis against the line direction.
    Upright { pen: Abs, offset: Abs, baseline: Abs },
    /// The run is not laid out in the transposed frame (a combined 縦中横 run),
    /// so the decoration is drawn continuously.
    Opaque,
}

/// Add line decorations to a run in vertical writing mode.
///
/// In vertical writing mode, decorations are positioned relative to the *line's* em box rather
/// than the run's baseline: The line is drawn in the run's transposed frame along the line
/// direction at a cross-axis position derived from the em box. `x` is the start of the run along
/// the line and `width` its length; `em_top` is the cross-axis position of the em box's side
/// towards the start of the block axis and `em_bottom` the side towards its end. Which side of
/// the page that is depends on the writing mode: `vertical-rl` progresses towards the left of the
/// page, `vertical-lr` towards the right.
///
/// Underlines are drawn on the right of the column and overlines on the left, which is where
/// vertical text puts them (JIS X 4051, `CLReq`). The distance from the em box edge is the same as in
/// horizontal mode: An underline sits `|position| - |descender|` outside the em box's bottom edge,
/// an overline `position - ascender` outside its top edge. A user-provided `offset` is measured
/// from the corresponding em box edge; for a strikethrough it is measured from the column's axis
/// towards the left of the page.
///
/// This is used for both upright and sideways runs, so that the decoration does not jump when a
/// run switches orientation. With `evade`, the line skips the parts where a glyph's ink crosses
/// it, just as in horizontal mode.
pub fn decorate_vertical(
    frame: &mut Frame,
    deco: &Decoration,
    text: &TextItem,
    width: Abs,
    x: Abs,
    em_top: Abs,
    em_bottom: Abs,
    placement: Placement,
) {
    let font_metrics = text.font.metrics();

    if let DecoLine::Highlight { fill, stroke, radius, .. } = &deco.line {
        let size = Size::new(width + 2.0 * deco.extent, em_bottom - em_top);
        let sides = styled_rect(size, radius, fill.clone(), stroke);
        let origin = Point::new(x - deco.extent, em_top);
        frame.prepend_multiple(
            sides
                .into_iter()
                .map(|shape| (origin, FrameItem::Shape(shape, Span::detached()))),
        );
        return;
    }

    let (stroke, metrics, offset, evade, background) = match &deco.line {
        DecoLine::Strikethrough { stroke, offset, background } => {
            (stroke, font_metrics.strikethrough, offset, false, *background)
        }
        DecoLine::Overline { stroke, offset, evade, background } => {
            (stroke, font_metrics.overline, offset, *evade, *background)
        }
        DecoLine::Underline { stroke, offset, evade, background } => {
            (stroke, font_metrics.underline, offset, *evade, *background)
        }
        DecoLine::Highlight { .. } => return,
    };

    let stroke = stroke.clone().unwrap_or(FixedStroke::from_pair(
        text.fill.as_decoration(),
        metrics.thickness.at(text.size),
    ));

    let y = match &deco.line {
        DecoLine::Underline { .. } => {
            let d = offset.unwrap_or_else(|| {
                (-metrics.position.at(text.size)) + font_metrics.descender.at(text.size)
            });
            em_top - d
        }
        DecoLine::Overline { .. } => {
            let d = offset.unwrap_or_else(|| {
                metrics.position.at(text.size) - font_metrics.ascender.at(text.size)
            });
            em_bottom + d
        }
        DecoLine::Strikethrough { .. } => {
            (em_top + em_bottom) / 2.0 + offset.unwrap_or(Abs::zero())
        }
        DecoLine::Highlight { .. } => return,
    };

    let start = x - deco.extent;
    let end = x + width + deco.extent;

    // A run whose glyphs are not laid out in this frame cannot evade.
    let evade = evade && !matches!(placement, Placement::Opaque);
    let gap_padding = 0.08 * text.size;
    let min_width = 0.162 * text.size;

    let mut push_segment = |from: Abs, to: Abs, prepend: bool| {
        let origin = Point::new(from, y);
        let target = Point::new(to - from, Abs::zero());

        if target.x >= min_width || !evade {
            let shape = Geometry::Line(target).stroked(stroke.clone());

            if prepend {
                frame.prepend(origin, FrameItem::Shape(shape, Span::detached()));
            } else {
                frame.push(origin, FrameItem::Shape(shape, Span::detached()));
            }
        }
    };

    if !evade {
        push_segment(start, end, background);
        return;
    }

    let line = Line::new(
        kurbo::Point::new(start.to_raw(), y.to_raw()),
        kurbo::Point::new(end.to_raw(), y.to_raw()),
    );

    let mut intersections = vec![];
    let mut pen = Abs::zero();
    for glyph in &text.glyphs {
        let mapping = match placement {
            Placement::Sideways(pos) => Mapping::Sideways {
                x: (pos.x + pen + glyph.x_offset.at(text.size)).to_raw(),
                y: (pos.y - glyph.y_offset.at(text.size)).to_raw(),
            },
            Placement::Upright { pen: cross, offset, baseline } => Mapping::Upright {
                x: (offset + pen - glyph.y_offset.at(text.size)).to_raw(),
                y: (baseline - cross - glyph.x_offset.at(text.size)).to_raw(),
            },
            Placement::Opaque => unreachable!(),
        };

        let mut builder =
            BezPathBuilder::new(font_metrics.units_per_em, text.size, mapping);
        let bbox = text.font.ttf().outline_glyph(GlyphId(glyph.id), &mut builder);
        let path = builder.finish();

        pen += match placement {
            Placement::Sideways(_) => glyph.x_advance.at(text.size),
            Placement::Upright { .. } => -glyph.y_advance.at(text.size),
            Placement::Opaque => Abs::zero(),
        };

        // Only do the costly segments intersection test if the line intersects
        // the bounding box.
        let intersect = bbox.is_some_and(|bbox| {
            let (lo, hi) =
                mapping.cross_range(bbox, font_metrics.units_per_em, text.size);
            y.to_raw() >= lo && y.to_raw() <= hi
        });

        if intersect {
            // Find all intersections of segments with the line.
            intersections.extend(
                path.segments()
                    .flat_map(|seg| seg.intersect_line(line))
                    .map(|is| Abs::raw(line.eval(is.line_t).x)),
            );
        }
    }

    // Add start and end points, taking padding into account.
    intersections.push(start - gap_padding);
    intersections.push(end + gap_padding);
    intersections.sort();

    for edge in intersections.windows(2) {
        let (l, r) = (edge[0], edge[1]);

        // If we are too close, don't draw the segment.
        if r - l < gap_padding {
            continue;
        }
        push_segment(l + gap_padding, r - gap_padding, background);
    }
}

/// Add line decorations to a single run of shaped text.
pub fn decorate(
    frame: &mut Frame,
    deco: &Decoration,
    text: &TextItem,
    width: Abs,
    shift: Abs,
    pos: Point,
) {
    let font_metrics = text.font.metrics();

    if let DecoLine::Highlight { fill, stroke, top_edge, bottom_edge, radius } =
        &deco.line
    {
        let (top, bottom) = determine_edges(text, *top_edge, *bottom_edge);
        let size = Size::new(width + 2.0 * deco.extent, top + bottom);
        let sides = styled_rect(size, radius, fill.clone(), stroke);
        let origin = Point::new(pos.x - deco.extent, pos.y - top - shift);
        frame.prepend_multiple(
            sides
                .into_iter()
                .map(|shape| (origin, FrameItem::Shape(shape, Span::detached()))),
        );
        return;
    }

    let (stroke, metrics, offset, evade, background) = match &deco.line {
        DecoLine::Strikethrough { stroke, offset, background } => {
            (stroke, font_metrics.strikethrough, offset, false, *background)
        }
        DecoLine::Overline { stroke, offset, evade, background } => {
            (stroke, font_metrics.overline, offset, *evade, *background)
        }
        DecoLine::Underline { stroke, offset, evade, background } => {
            (stroke, font_metrics.underline, offset, *evade, *background)
        }
        DecoLine::Highlight { .. } => return,
    };

    let offset = offset.unwrap_or(-metrics.position.at(text.size)) - shift;
    let stroke = stroke.clone().unwrap_or(FixedStroke::from_pair(
        text.fill.as_decoration(),
        metrics.thickness.at(text.size),
    ));

    let gap_padding = 0.08 * text.size;
    let min_width = 0.162 * text.size;

    let start = pos.x - deco.extent;
    let end = pos.x + width + deco.extent;

    let mut push_segment = |from: Abs, to: Abs, prepend: bool| {
        let origin = Point::new(from, pos.y + offset);
        let target = Point::new(to - from, Abs::zero());

        if target.x >= min_width || !evade {
            let shape = Geometry::Line(target).stroked(stroke.clone());

            if prepend {
                frame.prepend(origin, FrameItem::Shape(shape, Span::detached()));
            } else {
                frame.push(origin, FrameItem::Shape(shape, Span::detached()));
            }
        }
    };

    if !evade {
        push_segment(start, end, background);
        return;
    }

    let line = Line::new(
        kurbo::Point::new(pos.x.to_raw(), offset.to_raw()),
        kurbo::Point::new((pos.x + width).to_raw(), offset.to_raw()),
    );

    let mut x = pos.x;
    let mut intersections = vec![];

    for glyph in &text.glyphs {
        let dx = glyph.x_offset.at(text.size) + x;
        let mapping = Mapping::Horizontal { dx: dx.to_raw() };
        let mut builder =
            BezPathBuilder::new(font_metrics.units_per_em, text.size, mapping);

        let bbox = text.font.ttf().outline_glyph(GlyphId(glyph.id), &mut builder);
        let path = builder.finish();

        x += glyph.x_advance.at(text.size);

        // Only do the costly segments intersection test if the line
        // intersects the bounding box.
        let intersect = bbox.is_some_and(|bbox| {
            let (lo, hi) =
                mapping.cross_range(bbox, font_metrics.units_per_em, text.size);
            offset.to_raw() >= lo && offset.to_raw() <= hi
        });

        if intersect {
            // Find all intersections of segments with the line.
            intersections.extend(
                path.segments()
                    .flat_map(|seg| seg.intersect_line(line))
                    .map(|is| Abs::raw(line.eval(is.line_t).x)),
            );
        }
    }

    // Add start and end points, taking padding into account.
    intersections.push(start - gap_padding);
    intersections.push(end + gap_padding);
    // When emitting the decorative line segments, we move from left to
    // right. The intersections are not necessarily in this order, yet.
    intersections.sort();

    for edge in intersections.windows(2) {
        let l = edge[0];
        let r = edge[1];

        // If we are too close, don't draw the segment
        if r - l < gap_padding {
            continue;
        }
        push_segment(l + gap_padding, r - gap_padding, background);
    }
}

// Return the top/bottom edge of the text given the metric of the font.
fn determine_edges(
    text: &TextItem,
    top_edge: TopEdge,
    bottom_edge: BottomEdge,
) -> (Abs, Abs) {
    let mut top = Abs::zero();
    let mut bottom = Abs::zero();

    for g in &text.glyphs {
        let (t, b) = text.font.edges(
            top_edge,
            bottom_edge,
            text.size,
            TextEdgeBounds::Glyph(g.id),
        );
        top.set_max(t);
        bottom.set_max(b);
    }

    (top, bottom)
}

/// How a glyph's font coordinates map onto the frame its decoration is
/// drawn in.
#[derive(Debug, Copy, Clone)]
enum Mapping {
    /// Horizontal layout: the glyph's origin is at `dx` along the line and the
    /// baseline at zero.
    Horizontal { dx: f64 },
    /// A sideways run in vertical writing mode: the glyph's origin in the
    /// transposed frame.
    Sideways { x: f64, y: f64 },
    /// An upright run in vertical writing mode: the glyph's origin in the
    /// transposed frame. The glyph is rotated by 90°, so the font's x axis runs
    /// across the line and its y axis against the line direction.
    Upright { x: f64, y: f64 },
}

impl Mapping {
    /// The extent of the glyph's bounding box across the line, given the font's
    /// bounding box.
    fn cross_range(self, bbox: Rect, units_per_em: f64, font_size: Abs) -> (f64, f64) {
        let s = |v: i16| Em::from_units(v, units_per_em).at(font_size).to_raw();
        match self {
            Self::Horizontal { .. } => (-s(bbox.y_max), -s(bbox.y_min)),
            Self::Sideways { y, .. } => (y - s(bbox.y_max), y - s(bbox.y_min)),
            Self::Upright { y, .. } => (y - s(bbox.x_max), y - s(bbox.x_min)),
        }
    }
}

/// Builds a kurbo [`BezPath`] for a glyph in the frame of its decoration.
struct BezPathBuilder {
    path: BezPath,
    units_per_em: f64,
    font_size: Abs,
    mapping: Mapping,
}

impl BezPathBuilder {
    fn new(units_per_em: f64, font_size: Abs, mapping: Mapping) -> Self {
        Self { path: BezPath::new(), units_per_em, font_size, mapping }
    }

    fn finish(self) -> BezPath {
        self.path
    }

    fn p(&self, x: f32, y: f32) -> kurbo::Point {
        let (sx, sy) = (self.s(x), self.s(y));
        match self.mapping {
            Mapping::Horizontal { dx } => kurbo::Point::new(dx + sx, -sy),
            Mapping::Sideways { x, y } => kurbo::Point::new(x + sx, y - sy),
            Mapping::Upright { x, y } => kurbo::Point::new(x - sy, y - sx),
        }
    }

    fn s(&self, v: f32) -> f64 {
        Em::from_units(v, self.units_per_em).at(self.font_size).to_raw()
    }
}

impl OutlineBuilder for BezPathBuilder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.p(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.p(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.path.quad_to(self.p(x1, y1), self.p(x, y));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path.curve_to(self.p(x1, y1), self.p(x2, y2), self.p(x, y));
    }

    fn close(&mut self) {
        self.path.close_path();
    }
}
