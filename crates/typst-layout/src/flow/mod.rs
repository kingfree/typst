//! Layout of content into a [`Frame`] or [`Fragment`].

mod block;
mod collect;
mod compose;
mod distribute;

pub(crate) use self::block::unbreakable_pod;

use std::num::NonZeroUsize;
use std::rc::Rc;

use bumpalo::Bump;
use comemo::{Track, Tracked, TrackedMut};
use ecow::EcoVec;
use rustc_hash::FxHashSet;
use typst_library::diag::{At, SourceResult, bail};
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{Content, Packed, Resolve, StyleChain};
use typst_library::introspection::{
    Introspector, Location, Locator, LocatorLink, SplitLocator, Tag,
};
use typst_library::layout::{
    Abs, Angle, Axes, Axis, ColumnAxis, ColumnsElem, Dir, Em, Fragment, Frame, FrameItem,
    GroupItem, HAlignment, PageElem, Point, Ratio, Region, Regions, Rel, Size, Transform,
    VAlignment,
};
use typst_library::model::{
    ArtifactKind, FootnoteElem, FootnoteEntry, FootnoteReset, LineNumberingScope, ParLine,
};
use typst_library::routines::{Arenas, FragmentKind, Pair, RealizationKind};
use typst_library::text::{TextElem, WritingMode};
use typst_library::visualize::LineElem;
use typst_library::{Library, World};
use typst_utils::{LazyHash, NonZeroExt, Numeric, Protected};

use self::block::{layout_multi_block, layout_single_block};
use self::collect::{
    Child, LineChild, MultiChild, MultiSpill, PlacedChild, SingleChild, collect,
};
use self::compose::compose;

thread_local! {
    /// The writing mode of the layout that the regions handed to layout
    /// functions belong to.
    ///
    /// [`layout_flow`] sets this to the writing mode of the flow it lays out
    /// and restores the previous value afterwards. `None` means that there is
    /// no surrounding flow, in which case [`layout_flow`] takes the coordinate
    /// system from the surrounding styles.
    static SURROUNDING: std::cell::Cell<Option<WritingMode>> =
        const { std::cell::Cell::new(None) };
}

/// The writing mode of the surrounding layout.
pub(crate) fn surrounding_mode() -> Option<WritingMode> {
    SURROUNDING.with(std::cell::Cell::get)
}

/// Sets the writing mode of the surrounding layout.
pub(crate) fn set_surrounding_mode(value: Option<WritingMode>) {
    SURROUNDING.with(|cell| cell.set(value));
}

/// The coordinate system that content has to be laid out in.
///
/// Vertical writing mode lays out in a transposed coordinate system in which
/// the inline axis runs along `x` and the block axis along `y`. Content whose
/// writing mode differs from the surrounding layout's is laid out in its own
/// coordinate system and transformed back afterwards.
pub(crate) struct Coordinates {
    /// The content's own writing mode.
    mode: WritingMode,
    /// The writing mode of the surrounding layout.
    surrounding: WritingMode,
    /// The marker of the surrounding layout.
    outer: Option<WritingMode>,
    /// Whether the coordinate system differs from the surrounding one.
    switched: bool,
}

impl Coordinates {
    /// Determines the coordinate system for content in `mode` writing mode.
    ///
    /// `surrounding` is the writing mode of the surrounding styles, which is
    /// used when there is no surrounding flow.
    pub fn new(mode: WritingMode, surrounding: WritingMode) -> Self {
        let outer = surrounding_mode();
        Self { mode, surrounding, outer, switched: outer.unwrap_or(surrounding) != mode }
    }

    /// Determines the coordinate system for content with the given styles,
    /// which is only switched within a surrounding flow.
    pub fn of(styles: StyleChain) -> Self {
        let mode = styles.get(TextElem::writing_mode);
        Self::new(mode, mode)
    }

    /// Whether the content has to be laid out in its own coordinate system.
    pub fn switched(&self) -> bool {
        self.switched
    }

    /// Marks the start of a layout in the content's own coordinate system.
    pub fn enter(&self) {
        set_surrounding_mode(Some(self.mode));
    }

    /// Marks the end of a layout in the content's own coordinate system.
    pub fn exit(&self) {
        set_surrounding_mode(self.outer);
    }

    /// Transposes regions into the content's own coordinate system.
    ///
    /// Switched content gets a single region: The surrounding regions all
    /// share their inline extent, which would become the block extent here.
    pub fn regions<'a>(&self, regions: Regions<'a>) -> Regions<'a> {
        if !self.switched {
            return regions;
        }
        Regions {
            size: Size::new(regions.size.y, regions.size.x),
            expand: Axes::new(regions.expand.y, regions.expand.x),
            full: regions.size.x,
            backlog: &[],
            last: None,
        }
    }

    /// Transforms a frame back into the surrounding coordinate system: Vertical
    /// content in a horizontal flow is turned into page coordinates, horizontal
    /// content in a vertical flow into the transposed frame of the surrounding
    /// writing mode.
    pub fn frame(&self, frame: Frame) -> Frame {
        if !self.switched {
            frame
        } else if self.mode.is_vertical() {
            to_page(frame, self.mode)
        } else {
            from_page(frame, self.surrounding)
        }
    }
}

/// Lays out content into a single region, producing a single frame.
pub fn layout_frame(
    engine: &mut Engine,
    content: &Content,
    locator: Locator,
    styles: StyleChain,
    region: Region,
) -> SourceResult<Frame> {
    layout_fragment(engine, content, locator, styles, region.into())
        .map(Fragment::into_frame)
}

/// Lays out content into multiple regions.
///
/// When laying out into just one region, prefer [`layout_frame`].
pub fn layout_fragment(
    engine: &mut Engine,
    content: &Content,
    locator: Locator,
    styles: StyleChain,
    regions: Regions,
) -> SourceResult<Fragment> {
    layout_fragment_impl(
        engine.world,
        engine.library,
        engine.introspector.into_raw(),
        engine.traced,
        TrackedMut::reborrow_mut(&mut engine.sink),
        engine.route.track(),
        content,
        locator.track(),
        styles,
        regions,
        ColumnOptions {
            count: NonZeroUsize::ONE,
            balanced: false,
            gutter: Rel::zero(),
            separator: None,
            axis: ColumnAxis::Auto,
        },
    )
}

/// Layout the columns.
///
/// This is different from just laying out into column-sized regions as the
/// columns can interact due to parent-scoped placed elements.
#[typst_macros::time(span = elem.span())]
pub fn layout_columns(
    elem: &Packed<ColumnsElem>,
    engine: &mut Engine,
    locator: Locator,
    styles: StyleChain,
    regions: Regions,
) -> SourceResult<Fragment> {
    layout_fragment_impl(
        engine.world,
        engine.library,
        engine.introspector.into_raw(),
        engine.traced,
        TrackedMut::reborrow_mut(&mut engine.sink),
        engine.route.track(),
        &elem.body,
        locator.track(),
        styles,
        regions,
        ColumnOptions {
            count: elem.count.get(styles),
            balanced: elem.balanced.get(styles),
            gutter: elem.gutter.resolve(styles),
            separator: elem.separator.get_cloned(styles),
            axis: elem.axis.get(styles),
        },
    )
}

/// Rotates a frame by 90° clockwise, swapping its width and height.
///
/// This is what turns the transposed frame of a vertical flow into page
/// coordinates: Lines run from top to bottom and progress from right to left.
pub(crate) fn rotate_cw(frame: Frame) -> Frame {
    let size = frame.size();
    let mut output = Frame::hard(Size::new(size.y, size.x));
    let mut group = GroupItem::new(frame);
    group.transform = Transform {
        sx: Ratio::zero(),
        ky: Ratio::one(),
        kx: Ratio::new(-1.0),
        sy: Ratio::zero(),
        tx: size.y,
        ty: Abs::zero(),
    };
    output.push(Point::zero(), FrameItem::Group(group));
    output
}

/// Rotates a frame by 90° counter-clockwise, swapping its width and height.
///
/// This turns horizontal content inside a vertical flow back into the
/// transposed frame, where the page-level clockwise rotation undoes it.
pub(crate) fn rotate_ccw(frame: Frame) -> Frame {
    let size = frame.size();
    let mut output = Frame::hard(Size::new(size.y, size.x));
    let mut group = GroupItem::new(frame);
    group.transform = Transform {
        sx: Ratio::zero(),
        ky: Ratio::new(-1.0),
        kx: Ratio::one(),
        sy: Ratio::zero(),
        tx: Abs::zero(),
        ty: size.x,
    };
    output.push(Point::zero(), FrameItem::Group(group));
    output
}

/// Mirrors a frame across its main diagonal: `(x, y) -> (y, x)`, swapping its
/// width and height.
///
/// This is what turns the transposed frame of a `vertical-lr` flow into page
/// coordinates: Lines run from top to bottom and progress from left to right.
/// It is its own inverse.
pub(crate) fn mirror(frame: Frame) -> Frame {
    let size = frame.size();
    let mut output = Frame::hard(Size::new(size.y, size.x));
    let mut group = GroupItem::new(frame);
    group.transform = mirror_transform();
    output.push(Point::zero(), FrameItem::Group(group));
    output
}

/// The transform of [`mirror`].
pub(crate) fn mirror_transform() -> Transform {
    Transform {
        sx: Ratio::zero(),
        ky: Ratio::one(),
        kx: Ratio::one(),
        sy: Ratio::zero(),
        tx: Abs::zero(),
        ty: Abs::zero(),
    }
}

/// Mirrors a frame vertically within its own box: `(x, y) -> (x, h - y)`.
pub(crate) fn flip_y(frame: Frame) -> Frame {
    let size = frame.size();
    let baseline = frame.baseline();
    let mut output = Frame::soft(size);
    let mut group = GroupItem::new(frame);
    group.transform = flip_y_transform(size.y);
    output.push(Point::zero(), FrameItem::Group(group));
    output.set_baseline(size.y - baseline);
    output
}

/// The transform of [`flip_y`] for a box of the given height.
pub(crate) fn flip_y_transform(height: Abs) -> Transform {
    Transform {
        sx: Ratio::one(),
        ky: Ratio::zero(),
        kx: Ratio::zero(),
        sy: Ratio::new(-1.0),
        tx: Abs::zero(),
        ty: height,
    }
}

/// Transforms a frame from the transposed coordinate system of `mode` into
/// page coordinates.
pub(crate) fn to_page(frame: Frame, mode: WritingMode) -> Frame {
    match mode {
        WritingMode::HorizontalTb => frame,
        WritingMode::VerticalRl => rotate_cw(frame),
        WritingMode::VerticalLr => mirror(frame),
    }
}

/// The inverse of [`to_page`].
pub(crate) fn from_page(frame: Frame, mode: WritingMode) -> Frame {
    match mode {
        WritingMode::HorizontalTb => frame,
        WritingMode::VerticalRl => rotate_ccw(frame),
        WritingMode::VerticalLr => mirror(frame),
    }
}

/// The cached, internal implementation of [`layout_fragment`].
#[comemo::memoize]
#[expect(clippy::too_many_arguments)]
fn layout_fragment_impl(
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    content: &Content,
    locator: Tracked<Locator>,
    styles: StyleChain,
    regions: Regions,
    column: ColumnOptions,
) -> SourceResult<Fragment> {
    if !regions.size.x.is_finite() && regions.expand.x {
        bail!(content.span(), "cannot expand into infinite width");
    }
    if !regions.size.y.is_finite() && regions.expand.y {
        bail!(content.span(), "cannot expand into infinite height");
    }

    let introspector = Protected::from_raw(introspector);
    let link = LocatorLink::new(locator);
    let mut locator = Locator::link(&link).split();
    let mut engine = Engine {
        library,
        world,
        introspector,
        traced,
        sink,
        route: Route::extend(route),
    };

    engine.route.check_layout_depth().at(content.span())?;

    let mut kind = FragmentKind::Block;
    let arenas = Arenas::default();
    let children = (engine.library.routines.realize)(
        RealizationKind::Fragment { kind: &mut kind },
        &mut engine,
        &mut locator,
        &arenas,
        content,
        styles,
    )?;

    layout_flow(
        &mut engine,
        &children,
        &mut locator,
        styles,
        regions,
        column,
        kind.into(),
    )
}

/// The mode a flow can be laid out in.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FlowMode {
    /// A root flow with block-level elements. Like `FlowMode::Block`, but can
    /// additionally host footnotes and line numbers.
    Root,
    /// A flow whose children are block-level elements.
    Block,
    /// A flow whose children are inline-level elements.
    Inline,
}

impl From<FragmentKind> for FlowMode {
    fn from(value: FragmentKind) -> Self {
        match value {
            FragmentKind::Inline => Self::Inline,
            FragmentKind::Block => Self::Block,
        }
    }
}

/// Lays out realized content into regions, potentially with columns.
///
/// The flow is laid out in the coordinate system of its own writing mode: In
/// vertical writing mode, the inline axis runs along `x` and the block axis
/// along `y`. If the surrounding layout works in the other coordinate system
/// (a vertical block in a horizontal flow or the other way around), the
/// regions are transposed and the resulting frames rotated back.
pub fn layout_flow<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    shared: StyleChain<'a>,
    regions: Regions,
    column: ColumnOptions,
    mode: FlowMode,
) -> SourceResult<Fragment> {
    // The writing mode of the flow's content.
    let writing_mode = StyleChain::trunk_from_pairs(children)
        .map(|trunk| trunk.get(TextElem::writing_mode))
        .unwrap_or_else(|| shared.get(TextElem::writing_mode));

    // The flow is laid out in the coordinate system of its own writing mode.
    // Within a flow, the coordinate system of the surrounding layout is
    // tracked by the thread-local marker. Outside of a flow, the writing mode
    // of the surrounding styles is used, so that e.g. `measure` in a top-level
    // `context` block (which is evaluated during document-level realization)
    // measures in the coordinate system of the surrounding page.
    let coords = Coordinates::new(writing_mode, shared.get(TextElem::writing_mode));

    coords.enter();
    let result = layout_flow_impl(
        engine,
        children,
        locator,
        shared,
        coords.regions(regions),
        column,
        mode,
        writing_mode.is_vertical(),
    );
    coords.exit();

    let fragment = result?;
    if !coords.switched() {
        return Ok(fragment);
    }

    let frames =
        fragment.into_frames().into_iter().map(|frame| coords.frame(frame)).collect();
    Ok(Fragment::frames(frames))
}

/// The implementation of [`layout_flow`] in the flow's own coordinate system.
fn layout_flow_impl<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    shared: StyleChain<'a>,
    mut regions: Regions,
    column: ColumnOptions,
    mode: FlowMode,
    vertical: bool,
) -> SourceResult<Fragment> {
    // Prepare configuration that is shared across the whole flow.
    let config = configuration(shared, regions, column, mode, vertical);

    // Collect the elements into pre-processed children. These are much easier
    // to handle than the raw elements.
    let bump = Bump::new();
    let children = collect(
        engine,
        &bump,
        children,
        locator.next(&()),
        Size::new(config.columns.width, regions.full),
        regions.expand.x,
        mode,
    )?;

    let mut work = Work::new(&children);
    let mut finished = vec![];

    // This loop runs once per region produced by the flow layout.
    loop {
        let frame = compose(engine, &mut work, &config, locator.next(&()), regions)?;
        finished.push(frame);

        // Terminate the loop when everything is processed, though draining the
        // backlog if necessary.
        if work.done() && (!regions.expand.y || regions.backlog.is_empty()) {
            break;
        }

        regions.next();
    }

    Ok(Fragment::frames(finished))
}

/// Determine the flow's configuration.
fn configuration<'x>(
    shared: StyleChain<'x>,
    regions: Regions,
    column: ColumnOptions,
    mode: FlowMode,
    vertical: bool,
) -> Config<'x> {
    Config {
        mode,
        shared,
        columns: {
            let mut count = column.count.get();

            // The axis along which the region is split into columns. In the transposed
            // coordinate system of vertical writing mode, `x` runs along the line and `y` is
            // the block axis. By default, the columns are split along the inline axis in
            // horizontal writing mode and along the block axis in vertical writing mode, but
            // the user can request either axis explicitly.
            let split_axis = match column.axis {
                ColumnAxis::Auto => {
                    if vertical {
                        Axis::Y
                    } else {
                        Axis::X
                    }
                }
                ColumnAxis::Block => Axis::Y,
                ColumnAxis::Inline => Axis::X,
            };

            // The extent that has to be finite is the one that is split.
            let (axis, base) = match split_axis {
                Axis::X => (regions.size.x, regions.base().x),
                _ => (regions.size.y, regions.base().y),
            };
            if !axis.is_finite() {
                count = 1;
            }

            let gutter = column.gutter.relative_to(base);
            let split = (axis - gutter * (count - 1) as f64) / count as f64;
            // In vertical writing mode, the inline layout always runs left-to-right in
            // the transposed frame (see `inline/mod.rs`).
            let dir = if vertical { Dir::LTR } else { shared.resolve(TextElem::dir) };
            ColumnConfig {
                count,
                split_axis,
                // The width of a column along the inline axis. If the columns are split along
                // the block axis, a column spans the whole line length.
                width: if split_axis == Axis::X { split } else { regions.size.x },
                // The extent of a column along the block axis. Only used if the columns are
                // split along the block axis.
                extent: if split_axis == Axis::Y { split } else { regions.size.y },
                gutter,
                dir,
                balanced: column.balanced,
                separator: column.separator.map(|separator| {
                    separator
                        .set(LineElem::length, Rel::one())
                        // The separator runs perpendicular to the axis along which the
                        // columns are split.
                        .set(
                            LineElem::angle,
                            Angle::deg(if split_axis == Axis::X { 90.0 } else { 0.0 }),
                        )
                        .aligned(HAlignment::Center + VAlignment::Horizon)
                }),
            }
        },
        footnote: FootnoteConfig {
            separator: shared
                .get_cloned(FootnoteEntry::separator)
                .artifact(ArtifactKind::Other),
            clearance: shared.resolve(FootnoteEntry::clearance),
            gap: shared.resolve(FootnoteEntry::gap),
            expand: regions.expand.x,
            reset: shared.get(FootnoteElem::reset),
        },
        line_numbers: (mode == FlowMode::Root).then(|| LineNumberConfig {
            scope: shared.get(ParLine::numbering_scope),
            default_clearance: {
                let (w, h) = PageElem::logical_size(shared);
                let width = if shared.get(PageElem::flipped) {
                    h.resolve(shared)
                } else {
                    w.resolve(shared)
                };

                // Clamp below is safe (min <= max): if the font size is
                // negative, we set min = max = 0; otherwise,
                // `0.75 * size <= 2.5 * size` for zero and positive sizes.
                (0.026 * width.unwrap_or_default()).clamp(
                    Em::new(0.75).resolve(shared).max(Abs::zero()),
                    Em::new(2.5).resolve(shared).max(Abs::zero()),
                )
            },
        }),
    }
}

/// The work that is left to do by flow layout.
///
/// The lifetimes 'a and 'b are used across flow layout:
/// - 'a is that of the content coming out of realization
/// - 'b is that of the collected/prepared children
#[derive(Clone)]
struct Work<'a, 'b> {
    /// Children that we haven't processed yet. This slice shrinks over time.
    children: &'b [Child<'a>],
    /// Leftovers from a breakable block.
    spill: Option<MultiSpill<'a, 'b>>,
    /// Queued floats that didn't fit in previous regions.
    floats: EcoVec<&'b PlacedChild<'a>>,
    /// Queued footnotes that didn't fit in previous regions.
    footnotes: EcoVec<Packed<FootnoteElem>>,
    /// Spilled frames of a footnote that didn't fully fit. Similar to `spill`.
    footnote_spill: Option<std::vec::IntoIter<Frame>>,
    /// Queued tags that will be attached to the next frame.
    tags: EcoVec<&'a Tag>,
    /// Identifies floats and footnotes that can be skipped if visited because
    /// they were already handled and incorporated as column or page level
    /// insertions.
    skips: Rc<FxHashSet<Location>>,
}

impl<'a, 'b> Work<'a, 'b> {
    /// Create the initial work state from a list of children.
    fn new(children: &'b [Child<'a>]) -> Self {
        Self {
            children,
            spill: None,
            floats: EcoVec::new(),
            footnotes: EcoVec::new(),
            footnote_spill: None,
            tags: EcoVec::new(),
            skips: Rc::new(FxHashSet::default()),
        }
    }

    /// Get the first unprocessed child, from the start of the slice.
    fn head(&self) -> Option<&'b Child<'a>> {
        self.children.first()
    }

    /// Mark the `head()` child as processed, advancing the slice by one.
    fn advance(&mut self) {
        self.children = &self.children[1..];
    }

    /// Whether all work is done. This means we can terminate flow layout.
    fn done(&self) -> bool {
        self.children.is_empty()
            && self.spill.is_none()
            && self.floats.is_empty()
            && self.footnote_spill.is_none()
            && self.footnotes.is_empty()
    }

    /// Add skipped floats and footnotes from the insertion areas to the skip
    /// set.
    fn extend_skips(&mut self, skips: &[Location]) {
        if !skips.is_empty() {
            Rc::make_mut(&mut self.skips).extend(skips.iter().copied());
        }
    }
}

/// Options defining the column layout.
#[derive(Hash)]
pub struct ColumnOptions {
    /// The number of columns.
    pub count: NonZeroUsize,
    /// Whether column heights are to be equalized.
    pub balanced: bool,
    /// The spacing between columns.
    pub gutter: Rel<Abs>,
    /// The separator between columns.
    pub separator: Option<Content>,
    /// The axis along which the region is split into columns.
    pub axis: ColumnAxis,
}

/// Shared configuration for the whole flow.
struct Config<'x> {
    /// Whether this is the root flow, which can host footnotes and line
    /// numbers.
    mode: FlowMode,
    /// The styles shared by the whole flow. This is used for footnotes and line
    /// numbers.
    shared: StyleChain<'x>,
    /// Settings for columns.
    columns: ColumnConfig,
    /// Settings for footnotes.
    footnote: FootnoteConfig,
    /// Settings for line numbers.
    line_numbers: Option<LineNumberConfig>,
}

/// Configuration of footnotes.
struct FootnoteConfig {
    /// The separator between flow content and footnotes. Typically a line.
    separator: Content,
    /// The amount of space left above the separator.
    clearance: Abs,
    /// The gap between footnote entries.
    gap: Abs,
    /// Whether horizontal expansion is enabled for footnotes.
    expand: bool,
    /// When to reset the footnote numbering.
    reset: FootnoteReset,
}

/// Configuration of columns.
struct ColumnConfig {
    /// The number of columns.
    count: usize,
    /// The axis along which the region is split into columns. `Axis::X` splits the region
    /// along the inline axis (the direction in which the lines of text run), `Axis::Y` along
    /// the block axis (the direction in which the lines of text stack).
    split_axis: Axis,
    /// The width of each column. In vertical writing mode, this is the length of a column along
    /// the line, which spans the whole region.
    width: Abs,
    /// The extent of each column along the block axis. Only used in vertical writing mode, where
    /// the columns are stacked along the block axis.
    extent: Abs,
    /// The amount of space between columns.
    gutter: Abs,
    /// The horizontal direction in which columns progress. Defined by
    /// `text.dir`.
    dir: Dir,
    /// Whether to equalize the height of columns by breaking columns early.
    balanced: bool,
    /// The separator between columns.
    separator: Option<Content>,
}

impl ColumnConfig {
    /// Whether the columns progress in the positive `x` direction of the flow.
    ///
    /// In horizontal writing mode, this is the case for left-to-right text. In vertical
    /// writing mode, the inline axis of the flow runs along the page's `y` axis, so the
    /// columns progress downwards on the page.
    fn x_forward(&self) -> bool {
        matches!(self.dir, Dir::LTR)
    }
}

/// Configuration of line numbers.
struct LineNumberConfig {
    /// Where line numbers are reset.
    scope: LineNumberingScope,
    /// The default clearance for `auto`.
    ///
    /// This value should be relative to the page's width, such that the
    /// clearance between line numbers and text is small when the page is,
    /// itself, small. However, that could cause the clearance to be too small
    /// or too large when considering the current text size; in particular, a
    /// larger text size would require more clearance to be able to tell line
    /// numbers apart from text, whereas a smaller text size requires less
    /// clearance so they aren't way too far apart. Therefore, the default
    /// value is a percentage of the page width clamped between `0.75em` and
    /// `2.5em`.
    default_clearance: Abs,
}
