use std::num::NonZeroUsize;

use comemo::{Track, Tracked, TrackedMut};
use typst_library::diag::SourceResult;
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{
    Content, NativeElement, Resolve, Smart, StyleChain, Styles,
};
use typst_library::introspection::{
    Counter, CounterDisplayElem, CounterKey, Introspector, Locator, LocatorLink,
    SplitLocator,
};
use typst_library::layout::{
    Abs, AlignElem, Alignment, Axes, Binding, ColumnAxis, ColumnsElem, Dir, Fragment, Frame,
    FrameItem, GroupItem, HAlignment, Length, OuterVAlignment, PageElem, Paper, Point, Ratio,
    Region, Regions, Rel, Sides, Size, Transform, VAlignment,
};
use typst_library::model::{ArtifactKind, Numbering};
use typst_library::routines::Pair;
use typst_library::text::{LocalName, TextDir, TextElem};
use typst_library::visualize::Paint;
use typst_library::{Library, World};
use typst_utils::{LazyHash, NonZeroExt, Numeric, Protected};

use crate::flow::{ColumnOptions, FlowMode, layout_flow};

/// A mostly finished layout for one page. Needs only knowledge of its exact
/// page number to be finalized into a `Page`. (Because the margins can depend
/// on the page number.)
#[derive(Clone)]
pub struct LayoutedPage {
    pub inner: Frame,
    pub margin: Sides<Abs>,
    pub margin_two_sided: bool,
    pub bleed: Sides<Abs>,
    pub bleed_two_sided: bool,
    pub binding: Binding,
    pub header: Option<Frame>,
    pub footer: Option<Frame>,
    pub background: Option<Frame>,
    pub foreground: Option<Frame>,
    pub fill: Smart<Option<Paint>>,
    pub numbering: Option<Numbering>,
    pub supplement: Content,
}

/// Layout a single page suitable  for parity adjustment.
pub fn layout_blank_page(
    engine: &mut Engine,
    locator: Locator,
    initial: StyleChain,
) -> SourceResult<LayoutedPage> {
    let layouted = layout_page_run(engine, &[], locator, initial)?;
    Ok(layouted.into_iter().next().unwrap())
}

/// Layout a page run with uniform properties.
#[typst_macros::time(name = "page run")]
pub fn layout_page_run(
    engine: &mut Engine,
    children: &[Pair],
    locator: Locator,
    initial: StyleChain,
) -> SourceResult<Vec<LayoutedPage>> {
    layout_page_run_impl(
        engine.world,
        engine.library,
        engine.introspector.into_raw(),
        engine.traced,
        TrackedMut::reborrow_mut(&mut engine.sink),
        engine.route.track(),
        children,
        locator.track(),
        initial,
    )
}

/// The internal implementation of `layout_page_run`.
#[comemo::memoize]
#[expect(clippy::too_many_arguments)]
fn layout_page_run_impl(
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    children: &[Pair],
    locator: Tracked<Locator>,
    initial: StyleChain,
) -> SourceResult<Vec<LayoutedPage>> {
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

    // Determine the page-wide styles.
    let styles = Styles::root(children, initial);
    let styles = StyleChain::new(&styles);

    // When one of the lengths is infinite the page fits its content along
    // that axis.
    let width = styles.resolve(PageElem::width).unwrap_or(Abs::inf());
    let height = styles.resolve(PageElem::height).unwrap_or(Abs::inf());
    let mut size = Size::new(width, height);
    if styles.get(PageElem::flipped) {
        std::mem::swap(&mut size.x, &mut size.y);
    }

    let mut min = width.min(height);
    if !min.is_finite() {
        min = Paper::A4.width();
    }

    // Determine the margins.
    let default = Rel::<Length>::from((2.5 / 21.0) * min);
    let margin = styles.get(PageElem::margin).unwrap_or_default();
    let margin_two_sided = margin.two_sided.unwrap_or(false);
    let margin = margin
        .sides
        .map(|side| side.and_then(Smart::custom).unwrap_or(default))
        .resolve(styles)
        .relative_to(size);

    let bleed = styles.get(PageElem::bleed);
    let bleed_two_sided = bleed.two_sided.unwrap_or(false);
    let bleed = bleed
        .sides
        .map(|side| side.unwrap_or(Rel::zero()))
        .resolve(styles)
        .relative_to(size);

    let fill = styles.get_cloned(PageElem::fill);
    let foreground = styles.get_ref(PageElem::foreground);
    let background = styles.get_ref(PageElem::background);
    let header_ascent = styles.resolve(PageElem::header_ascent).relative_to(margin.top);
    let footer_descent =
        styles.resolve(PageElem::footer_descent).relative_to(margin.bottom);
    let numbering = styles.get_ref(PageElem::numbering);
    let supplement = match styles.get_cloned(PageElem::supplement) {
        Smart::Auto => TextElem::packed(PageElem::local_name_in(styles)),
        Smart::Custom(content) => content.unwrap_or_default(),
    };
    let number_align = styles.get(PageElem::number_align);
    let binding = styles.get(PageElem::binding).unwrap_or_else(|| {
        match styles.resolve(TextElem::dir) {
            Dir::LTR => Binding::Left,
            _ => Binding::Right,
        }
    });

    // Construct the numbering (for header or footer).
    let numbering_marginal = numbering.as_ref().map(|numbering| {
        let both = match numbering {
            Numbering::Pattern(pattern) => pattern.pieces() >= 2,
            Numbering::Func(_) => true,
        };

        let mut counter = CounterDisplayElem::new(
            Counter::new(CounterKey::Page),
            Smart::Custom(numbering.clone()),
            both,
        )
        .pack();

        // We interpret the Y alignment as selecting header or footer
        // and then ignore it for aligning the actual number.
        if let Some(x) = number_align.x() {
            counter = counter.aligned(x.into());
        }

        counter
    });

    let header = styles.get_ref(PageElem::header);
    let footer = styles.get_ref(PageElem::footer);
    let (header, footer) = if matches!(number_align.y(), Some(OuterVAlignment::Top)) {
        (header.as_ref().unwrap_or(&numbering_marginal), footer.as_ref().unwrap_or(&None))
    } else {
        (header.as_ref().unwrap_or(&None), footer.as_ref().unwrap_or(&numbering_marginal))
    };

    // Layout the children.
    //
    // In vertical writing mode, the flow is laid out in a transposed coordinate
    // system in which the inline axis runs along `x` and the block axis along
    // `y`. The resulting frames are rotated by 90° clockwise below.
    let vertical = matches!(styles.resolve(TextElem::dir), Dir::TTB | Dir::BTT);
    let area = size - margin.sum_by_axis();
    let flow_area = if vertical { Size::new(area.y, area.x) } else { area };
    let columns = styles.get(PageElem::columns);
    let gutter = styles.get(ColumnsElem::gutter).resolve(styles);
    let fragment = if vertical && columns.get() > 1 {
        layout_vertical_columns(
            &mut engine,
            children,
            &mut locator,
            styles,
            flow_area,
            columns,
            gutter.relative_to(flow_area.y),
        )?
    } else {
        layout_flow(
            &mut engine,
            children,
            &mut locator,
            styles,
            Regions::repeat(flow_area, flow_area.map(Abs::is_finite)),
            ColumnOptions {
                count: columns,
                balanced: styles.get(ColumnsElem::balanced),
                gutter,
                separator: styles.get_cloned(ColumnsElem::separator),
                axis: ColumnAxis::Auto,
            },
            FlowMode::Root,
        )?
    };

    // Layouts a single marginal.
    let mut layout_marginal = |content: &Option<Content>, area, align| {
        let Some(content) = content else { return Ok(None) };
        let mut aligned = content.clone().set(AlignElem::alignment, align);
        if vertical {
            // Marginals are laid out horizontally, even in vertical writing
            // mode. This matches the usual placement of running heads and
            // page numbers in vertical books.
            aligned = aligned.set(TextElem::dir, TextDir(Smart::Custom(Dir::LTR)));
        }
        crate::layout_frame(
            &mut engine,
            &aligned,
            locator.next(&content.span()),
            styles,
            Region::new(area, Axes::splat(true)),
        )
        .map(Some)
    };

    // Layout marginals.
    let mut layouted = Vec::with_capacity(fragment.len());

    let header = header.clone().map(|h| h.artifact(ArtifactKind::Header));
    let footer = footer.clone().map(|f| f.artifact(ArtifactKind::Footer));
    let background = background.clone().map(|b| b.artifact(ArtifactKind::Background));

    for inner in fragment {
        let inner = if vertical { rotate_cw(inner) } else { inner };
        let header_size = Size::new(inner.width(), margin.top - header_ascent);
        let footer_size = Size::new(inner.width(), margin.bottom - footer_descent);
        let full_size = inner.size() + margin.sum_by_axis() + bleed.sum_by_axis();
        let mid = HAlignment::Center + VAlignment::Horizon;
        layouted.push(LayoutedPage {
            inner,
            fill: fill.clone(),
            numbering: numbering.clone(),
            supplement: supplement.clone(),
            header: layout_marginal(&header, header_size, Alignment::BOTTOM)?,
            footer: layout_marginal(&footer, footer_size, Alignment::TOP)?,
            background: layout_marginal(&background, full_size, mid)?,
            foreground: layout_marginal(foreground, full_size, mid)?,
            margin,
            margin_two_sided,
            bleed,
            bleed_two_sided,
            binding,
        });
    }

    Ok(layouted)
}

/// Lays out the page's contents in vertical writing mode with multiple
/// columns.
///
/// The page's block extent is split into `count` columns of equal extent which
/// are filled one after another. In the transposed coordinate system, the
/// columns are the regions of the flow, stacked along `y`. The first column
/// ends up at the right of the page.
fn layout_vertical_columns<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    styles: StyleChain<'a>,
    area: Size,
    count: NonZeroUsize,
    gutter: Abs,
) -> SourceResult<Fragment> {
    let n = count.get();
    let extent = (area.y - gutter * (n - 1) as f64) / n as f64;
    let backlog = vec![extent; n - 1];
    let regions = Regions {
        size: Size::new(area.x, extent),
        expand: Axes::new(area.x.is_finite(), true),
        full: extent,
        backlog: &backlog,
        last: Some(extent),
    };

    let fragment = layout_flow(
        engine,
        children,
        locator,
        styles,
        regions,
        ColumnOptions {
            count: NonZeroUsize::ONE,
            balanced: false,
            gutter: Rel::zero(),
            separator: None,
            axis: ColumnAxis::Auto,
        },
        FlowMode::Root,
    )?;

    // Stack the columns into pages.
    let mut pages = vec![];
    let mut columns = fragment.into_frames().into_iter();
    while let Some(first) = columns.next() {
        let mut page = Frame::hard(area);
        let mut offset = Abs::zero();
        page.push_frame(Point::with_y(offset), first);
        offset += extent;
        for _ in 1..n {
            let Some(column) = columns.next() else { break };
            offset += gutter;
            page.push_frame(Point::with_y(offset), column);
            offset += extent;
        }
        pages.push(page);
    }

    Ok(Fragment::frames(pages))
}

/// Rotates a frame by 90° clockwise, swapping its width and height.
///
/// This is used in vertical writing mode: The flow is laid out in a transposed
/// coordinate system in which the inline axis runs along `x` and the block
/// axis along `y`. Rotating the resulting frame makes the lines run from top
/// to bottom and progress from right to left.
fn rotate_cw(frame: Frame) -> Frame {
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
