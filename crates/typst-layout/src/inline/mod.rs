#[path = "box.rs"]
mod box_;
mod collect;
mod deco;
mod finalize;
mod korean;
mod line;
mod linebreak;
mod prepare;
mod punct;
mod shaping;
mod vertical;
mod vmetrics;

use std::sync::Arc;

use crate::inline::collect::CollectedData;

pub use self::box_::layout_box;
pub use self::shaping::{SharedShapingContext, create_shape_plan, get_font_and_covers};

use comemo::{Track, Tracked, TrackedMut};
use typst_library::diag::{SourceResult, warning};
use typst_library::engine::{Engine, Route, Sink, Traced};
use typst_library::foundations::{Context, Packed, Smart, StyleChain, Value, dict};
use typst_library::introspection::{Introspector, Locator, LocatorLink, SplitLocator};
use typst_library::layout::{
    Abs, AlignElem, Axes, Dir, FixedAlignment, Fragment, Frame, HideElem, Point,
    Region, Size,
};
use typst_library::model::{
    EnumElem, FirstLineIndent, JustificationLimits, Linebreaks, LinkElem, Linkage,
    ListElem, ParElem, ParLine, ParLineMarker, TermsElem,
};
use typst_library::routines::{Arenas, Pair, RealizationKind};
use typst_library::text::{Costs, Kinsoku, Lang, TextElem, WordBreak, WritingMode};
use typst_library::{Library, World};
use typst_utils::{LazyHash, Numeric, Protected, SliceExt};

use self::collect::{DeferredLayout, Event, Item, Segment, SpanMapper, collect};
use self::deco::decorate;
use self::finalize::finalize;
use self::line::{Line, apply_shift, commit, line};
use self::linebreak::{Breakpoint, linebreak};
use self::prepare::{Preparation, prepare};
use self::shaping::{ShapedGlyph, ShapedText, cjk_punct_style, shape_range};

/// Range of a substring of text.
type Range = std::ops::Range<usize>;

/// Layouts the paragraph.
pub fn layout_par(
    elem: &Packed<ParElem>,
    engine: &mut Engine,
    locator: Locator,
    styles: StyleChain,
    region: Size,
    expand: bool,
    situation: ParSituation,
) -> SourceResult<Fragment> {
    layout_par_impl(
        elem,
        engine.world,
        engine.library,
        engine.introspector.into_raw(),
        engine.traced,
        TrackedMut::reborrow_mut(&mut engine.sink),
        engine.route.track(),
        locator.track(),
        styles,
        region,
        expand,
        situation,
    )
}

/// The internal, memoized implementation of `layout_par`.
#[comemo::memoize]
#[expect(clippy::too_many_arguments)]
fn layout_par_impl(
    elem: &Packed<ParElem>,
    world: Tracked<dyn World + '_>,
    library: &LazyHash<Library>,
    introspector: Tracked<dyn Introspector + '_>,
    traced: Tracked<Traced>,
    sink: TrackedMut<Sink>,
    route: Tracked<Route>,
    locator: Tracked<Locator>,
    styles: StyleChain,
    region: Size,
    expand: bool,
    situation: ParSituation,
) -> SourceResult<Fragment> {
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

    let arenas = Arenas::default();
    let children = (engine.library.routines.realize)(
        RealizationKind::Par,
        &mut engine,
        &mut locator,
        &arenas,
        &elem.body,
        styles,
    )?;

    layout_inline_impl(
        &mut engine,
        &children,
        &mut locator,
        styles,
        region,
        expand,
        Some(situation),
        &ConfigBase {
            justify: elem.justify.get(styles),
            linebreaks: elem.linebreaks.get(styles),
            first_line_indent: elem.first_line_indent.get(styles),
            hanging_indent: elem.hanging_indent.resolve(styles),
        },
    )
}

/// Lays out realized content with inline layout.
pub fn layout_inline<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    shared: StyleChain<'a>,
    region: Size,
    expand: bool,
) -> SourceResult<Fragment> {
    layout_inline_impl(
        engine,
        children,
        locator,
        shared,
        region,
        expand,
        None,
        &ConfigBase {
            justify: shared.get(ParElem::justify),
            linebreaks: shared.get(ParElem::linebreaks),
            first_line_indent: shared.get(ParElem::first_line_indent),
            hanging_indent: shared.resolve(ParElem::hanging_indent),
        },
    )
}

/// The internal implementation of [`layout_inline`].
#[expect(clippy::too_many_arguments)]
fn layout_inline_impl<'a>(
    engine: &mut Engine,
    children: &[Pair<'a>],
    locator: &mut SplitLocator<'a>,
    shared: StyleChain<'a>,
    region: Size,
    expand: bool,
    par: Option<ParSituation>,
    base: &ConfigBase,
) -> SourceResult<Fragment> {
    // Prepare configuration that is shared across the whole inline layout.
    let config = configuration(base, children, shared, par);

    // Collect all text into one string for BiDi analysis.
    let CollectedData { text, initial_events, segments, spans, deferred } =
        collect(children, engine, locator, &config, region)?;

    // Perform BiDi analysis and performs some preparation steps before we
    // proceed to line breaking.
    let mut p = prepare(engine, &config, &text, initial_events, segments, spans)?;

    let width = region.x - config.hanging_indent;

    // Break the text into lines.
    let lines = if deferred == 0 {
        linebreak(engine, &p, width)
    } else {
        // A `layout()` element that is used inline depends on the width that is
        // still available in its line, which is only known after line breaking.
        // We thus break the lines with zero-width placeholders, derive the width
        // that is left at each item's position, and lay the items out with it.
        // This is repeated until the hints stabilize. Starting from zero ensures
        // that an item is never pushed to the next line just because we guessed
        // too much.
        const MAX_ITERATIONS: usize = 8;
        let mut hints = vec![Abs::zero(); deferred];
        let mut lines;
        let mut i = 0;
        loop {
            lines = linebreak(engine, &p, width);
            let new_hints = deferred_hints(&lines, width, &hints);
            if new_hints == hints {
                break;
            }

            if i >= MAX_ITERATIONS {
                // The items keep the frames of the previous iteration, which
                // do not match their final positions.
                if let Some((_, Item::Deferred(d))) = p.items.iter().find(|(_, item)| {
                    matches!(item, Item::Deferred(d) if new_hints[d.index] != hints[d.index])
                }) {
                    engine.sink.warn(warning!(
                        d.elem.span(),
                        "inline layout did not stabilize within {} iterations",
                        MAX_ITERATIONS;
                        hint: "the items are laid out with the width of the previous iteration";
                    ));
                }
                break;
            }

            // Only the items whose hint changed have to be laid out again.
            for (_, item) in p.items.iter_mut() {
                if let Item::Deferred(d) = item {
                    let hint = new_hints[d.index];
                    if hint != hints[d.index] {
                        d.frame = layout_deferred(engine, d, hint, region)?;
                    }
                }
            }
            hints = new_hints;
            i += 1;
        }
        lines
    };

    // Turn the selected lines into frames.
    finalize(engine, &p, &lines, region, expand, locator)
}

/// Lays out a `layout()` element that is used inline in vertical writing mode.
///
/// The callback receives the width that is still available in the line, so that
/// it can size its content accordingly. Its result is realized as a paragraph
/// and laid out inline, so that it becomes part of the surrounding line.
fn layout_deferred(
    engine: &mut Engine,
    deferred: &DeferredLayout,
    width: Abs,
    region: Size,
) -> SourceResult<Frame> {
    let elem = deferred.elem;
    let context = Context::new(elem.location(), Some(deferred.styles));
    let size = dict! { "width" => width, "height" => region.y };
    let result = elem
        .func
        .call::<Value>(engine, context.track(), [size], elem.span())?
        .display();

    // The result is laid out as a fragment, so that it may contain block-level
    // content as well.
    let pod = Region::new(Size::new(width, region.y), Axes::new(false, false));
    let fragment = crate::layout_fragment(
        engine,
        &result,
        deferred.locator.relayout(),
        deferred.styles,
        pod.into(),
    )?;

    // Stack the lines of the result along the cross axis.
    let mut frames = fragment.into_frames().into_iter();
    let Some(mut frame) = frames.next() else {
        return Ok(Frame::soft(Size::zero()));
    };
    for next in frames {
        let mut size = frame.size();
        let y = size.y;
        size.x.set_max(next.width());
        size.y += next.height();
        frame.push_frame(Point::with_y(y), next);
        frame.set_size(size);
    }

    apply_shift(&engine.world, &mut frame, deferred.styles);
    Ok(frame)
}

/// Determines the width that is still available in the line for each deferred
/// `layout()` item.
fn deferred_hints(lines: &[Line], width: Abs, prev: &[Abs]) -> Vec<Abs> {
    let mut hints = prev.to_vec();
    for line in lines {
        let mut offset = Abs::zero();
        for (_, item) in line.items.iter_indexed() {
            if let Item::Deferred(d) = &**item {
                hints[d.index] = (width - offset).max(Abs::zero());
            }
            offset += item.natural_width();
        }
    }
    hints
}

/// Determine the inline layout's configuration.
fn configuration(
    base: &ConfigBase,
    children: &[Pair],
    shared: StyleChain,
    situation: Option<ParSituation>,
) -> Config {
    let justify = base.justify;
    let font_size = shared.resolve(TextElem::size);
    let writing_mode = shared.get(TextElem::writing_mode);
    let vertical = writing_mode.is_vertical();
    let lr = writing_mode == WritingMode::VerticalLr;
    // In vertical writing mode, the inline layout runs in a transposed
    // coordinate system in which `x` runs along the line. The dominant
    // direction for BiDi purposes is always left-to-right.
    let dir = if vertical { Dir::LTR } else { shared.resolve(TextElem::dir) };
    let link = shared.get_cloned(LinkElem::current);
    let hidden = shared.get(HideElem::hidden);

    Config {
        justify,
        justification_limits: shared.get(ParElem::justification_limits),
        linebreaks: base.linebreaks.unwrap_or_else(|| {
            if justify { Linebreaks::Optimized } else { Linebreaks::Simple }
        }),
        first_line_indent: {
            let amount = base.first_line_indent.amount();
            let all = base.first_line_indent.all();
            if !amount.is_zero()
                && match situation {
                    // First-line indent for the first paragraph after a list
                    // bullet just looks bad.
                    Some(ParSituation::First) => all && !in_list(shared),
                    Some(ParSituation::Consecutive) => true,
                    Some(ParSituation::Other) => all,
                    None => false,
                }
                && shared.resolve(AlignElem::alignment).x == dir.start().into()
            {
                amount.at(font_size)
            } else {
                Abs::zero()
            }
        },
        hanging_indent: if situation.is_some() {
            base.hanging_indent
        } else {
            Abs::zero()
        },
        numbering_marker: shared.get_cloned(ParLine::numbering).map(|numbering| {
            Packed::new(ParLineMarker::new(
                numbering,
                shared.get(ParLine::number_align),
                shared.get(ParLine::number_margin),
                // Delay resolving the number clearance until line numbers are
                // laid out to avoid inconsistent spacing depending on varying
                // font size.
                shared.get(ParLine::number_clearance),
            ))
        }),
        align: shared.get(AlignElem::alignment).fix(dir).x,
        font_size,
        dir,
        vertical,
        lr,
        kinsoku: shared.get(TextElem::kinsoku),
        hyphenate: shared_get(children, shared, |s| s.get(TextElem::hyphenate))
            .map(|uniform| uniform.unwrap_or(justify)),
        word_break: shared_get(children, shared, |s| s.get(TextElem::word_break)),
        lang: shared_get(children, shared, |s| s.get(TextElem::lang)),
        fallback: shared.get(TextElem::fallback),
        cjk_latin_spacing: shared.get(TextElem::cjk_latin_spacing).is_auto(),
        costs: shared.get(TextElem::costs),
        link,
        hidden,
    }
}

/// Distinguishes between a few different kinds of paragraphs.
///
/// In the form `Option<ParSituation>`, `None` implies that we are creating an
/// inline layout that isn't a semantic paragraph.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ParSituation {
    /// The paragraph is the first child in the flow (i.e. in the container or
    /// page run) or right after a column break. For such paragraphs, we may
    /// want to avoid applying first line indent (depending on configuration).
    First,
    /// The paragraph follows another paragraph.
    Consecutive,
    /// Any other kind of paragraph.
    Other,
}

/// Raw values from a `ParElem` or style chain. Used to initialize a [`Config`].
struct ConfigBase {
    justify: bool,
    linebreaks: Smart<Linebreaks>,
    first_line_indent: FirstLineIndent,
    hanging_indent: Abs,
}

/// Shared configuration for the whole inline layout.
struct Config {
    /// Whether to justify text.
    justify: bool,
    /// Settings for justification.
    justification_limits: JustificationLimits,
    /// How to determine line breaks.
    linebreaks: Linebreaks,
    /// The indent the first line of a paragraph should have.
    first_line_indent: Abs,
    /// The indent that all but the first line of a paragraph should have.
    hanging_indent: Abs,
    /// Configuration for line numbering.
    numbering_marker: Option<Packed<ParLineMarker>>,
    /// The resolved horizontal alignment.
    align: FixedAlignment,
    /// The text size.
    font_size: Abs,
    /// The dominant direction.
    dir: Dir,
    /// Whether the text is laid out in vertical writing mode.
    vertical: bool,
    /// Whether lines progress from left to right (`vertical-lr`).
    lr: bool,
    /// How a line break that would violate the kinsoku rules is resolved.
    kinsoku: Kinsoku,
    /// A uniform hyphenation setting (only `Some(_)` if it's the same for all
    /// children, otherwise `None`).
    hyphenate: Option<bool>,
    /// A uniform `word-break` setting (only `Some(_)` if it's the same for all
    /// children, otherwise `None`).
    word_break: Option<WordBreak>,
    /// The text language (only `Some(_)` if it's the same for all
    /// children, otherwise `None`).
    lang: Option<Lang>,
    /// Whether font fallback is enabled.
    fallback: bool,
    /// Whether to add spacing between CJK and Latin characters.
    cjk_latin_spacing: bool,
    /// Costs for various layout decisions.
    costs: Costs,
    /// A link that is active throughout the whole paragraph, if any.
    link: Option<Arc<Linkage>>,
    /// Whether `#hide` is active for the whole paragraph.
    ///
    /// This is needed to decide whether links should be rendered, regardless of
    /// the paragraph's visual contents.
    hidden: bool,
}

/// Get a style property, but only if it is the same for all of the children.
fn shared_get<T: PartialEq>(
    children: &[Pair],
    styles: StyleChain<'_>,
    getter: fn(StyleChain) -> T,
) -> Option<T> {
    let value = getter(styles);
    children
        .group_by_key(|&(_, s)| s)
        .all(|(s, _)| getter(s) == value)
        .then_some(value)
}

/// Whether we have a list ancestor.
///
/// When we support some kind of more general ancestry mechanism, this can
/// become more elegant.
fn in_list(styles: StyleChain) -> bool {
    styles.get(ListElem::depth).0 > 0
        || !styles.get_cloned(EnumElem::parents).is_empty()
        || styles.get(TermsElem::within)
}
