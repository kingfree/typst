use std::num::NonZeroUsize;
use std::ops::ControlFlow;
use std::str::FromStr;

use ecow::{EcoString, eco_format};
use typst_syntax::Spanned;
use typst_utils::{NonZeroExt, singleton};

use crate::diag::{At, SourceResult, StrResult, bail};
use crate::engine::Engine;
use crate::foundations::{
    Content, Label, NativeElement, Packed, PlainText, SequenceElem, ShowSet, Smart, Str,
    StyleChain, StyledElem, Styles, Value, cast, elem, scope,
};
use crate::introspection::{
    Count, Counter, CounterUpdate, Location, QueryLabelIntrospection,
};
use crate::layout::{Em, Length, Ratio};
use crate::model::{DirectLinkElem, Numbering, NumberingPattern, ParElem};
use crate::text::{LocalName, SuperElem, TextElem, TextSize};
use crate::visualize::{LineElem, Stroke};

/// A footnote.
///
/// Includes additional remarks and references on the same page with footnotes.
/// A footnote will insert a superscript number that links to the note at the
/// bottom of the page. Notes are numbered sequentially throughout your document
/// and can break across multiple pages.
///
/// To customize the appearance of the entry in the footnote listing, see
/// @footnote.entry. The footnote itself is realized as a normal superscript, so
/// you can use a set rule on the @super function to customize it. You can also
/// apply a show rule to customize only the footnote marker (superscript number)
/// in the running text.
///
/// = Example <example>
/// ```example
/// Check the docs for more details.
/// #footnote[https://typst.app/docs]
/// ```
///
/// The footnote automatically attaches itself to the preceding word, even if
/// there is a space before it in the markup. To force space, you can use the
/// string `[#" "]` or explicit @h[horizontal spacing].
///
/// By giving a label to a footnote, you can have multiple references to it.
///
/// ```example
/// You can edit Typst documents online.
/// #footnote[https://typst.app/app] <fn>
/// Checkout Typst's website. @fn
/// And the online app. #footnote(<fn>)
/// ```
///
/// _Note:_ Set and show rules in the scope where `footnote` is called may not
/// apply to the footnote's content. See
/// #link("https://github.com/typst/typst/issues/1467#issuecomment-1588799440")[here]
/// for more information.
///
/// = Accessibility <accessibility>
/// Footnotes will be read by Assistive Technology (AT) immediately after the
/// spot in the text where they are referenced, just like how they appear in
/// markup.
#[elem(scope, since = "0.4.0", Locatable, Tagged, Count)]
pub struct FootnoteElem {
    /// How to number footnotes. Accepts a
    /// @numbering[numbering pattern or function] taking a single number.
    ///
    /// By default, the footnote numbering continues throughout your document.
    /// If you prefer per-page footnote numbering, you can reset the footnote
    /// @counter[counter] in the page @page.header[header]. In the future, there
    /// might be a simpler way to achieve this.
    ///
    /// ```example
    /// #set footnote(numbering: "*")
    ///
    /// Footnotes:
    /// #footnote[Star],
    /// #footnote[Dagger]
    /// ```
    #[default(Numbering::Pattern(NumberingPattern::from_str("1").unwrap()))]
    pub numbering: Numbering,

    /// When to reset the footnote numbering.
    ///
    /// - `{none}`: The footnote numbering continues throughout the document.
    ///   This is the default.
    /// - `{page}`: The footnote numbering starts over at 1 on every page.
    ///   Both the reference in the text and the entry at the bottom of the
    ///   page are numbered per page.
    #[default(FootnoteReset::None)]
    pub reset: FootnoteReset,

    /// The content to put into the footnote. Can also be the label of another
    /// footnote this one should point to.
    #[required]
    pub body: FootnoteBody,
}

#[scope]
impl FootnoteElem {
    #[elem]
    type FootnoteEntry;
}

impl LocalName for Packed<FootnoteElem> {
    const KEY: &'static str = "footnote";
}

impl FootnoteElem {
    pub fn alt_text(styles: StyleChain, num: &str) -> EcoString {
        let local_name = Packed::<FootnoteElem>::local_name_in(styles);
        eco_format!("{local_name} {num}")
    }

    /// Creates a new footnote that the passed content as its body.
    pub fn with_content(content: Content) -> Self {
        Self::new(FootnoteBody::Content(content))
    }

    /// Creates a new footnote referencing the footnote with the specified label.
    pub fn with_label(label: Label) -> Self {
        Self::new(FootnoteBody::Reference(label))
    }

    /// Creates a new footnote referencing the footnote with the specified label,
    /// with the other fields from the current footnote cloned.
    pub fn into_ref(&self, label: Label) -> Self {
        Self {
            body: FootnoteBody::Reference(label),
            ..self.clone()
        }
    }

    /// Tests if this footnote is a reference to another footnote.
    pub fn is_ref(&self) -> bool {
        matches!(self.body, FootnoteBody::Reference(_))
    }

    /// Returns the content of the body of this footnote if it is not a ref.
    pub fn body_content(&self) -> Option<&Content> {
        match &self.body {
            FootnoteBody::Content(content) => Some(content),
            FootnoteBody::Reference(_) => None,
        }
    }
}

impl Packed<FootnoteElem> {
    /// Returns the content that holds the number and links to the
    /// footnote entry.
    pub fn realize(
        &self,
        engine: &mut Engine,
        styles: StyleChain,
    ) -> SourceResult<Content> {
        let span = self.span();
        let loc = self.declaration_location(engine).at(span)?;
        let numbering = self.numbering.get_ref(styles);
        let counter = Counter::of(FootnoteElem::ELEM);
        let num = counter.display_at(engine, loc, styles, numbering, span)?;
        let alt = FootnoteElem::alt_text(styles, &num.plain_text());
        let dest = loc.variant(1);
        Ok(DirectLinkElem::new(dest, num, Some(alt)).pack().spanned(span))
    }

    /// Returns the location of the definition of this footnote.
    pub fn declaration_location(&self, engine: &mut Engine) -> StrResult<Location> {
        match self.body {
            FootnoteBody::Reference(label) => {
                let element =
                    engine.introspect(QueryLabelIntrospection(label, self.span()))?;
                let footnote = element
                    .to_packed::<FootnoteElem>()
                    .ok_or("referenced element should be a footnote")?;
                if self.location() == footnote.location() {
                    bail!("footnote cannot reference itself");
                }
                footnote.declaration_location(engine)
            }
            FootnoteBody::Content(_) => Ok(self.location().unwrap()),
        }
    }
}

impl Count for Packed<FootnoteElem> {
    fn update(&self) -> Option<Spanned<CounterUpdate>> {
        (!self.is_ref())
            .then(|| Spanned::new(CounterUpdate::Step(NonZeroUsize::ONE), self.span()))
    }
}

/// The body of a footnote can be either some content or a label referencing
/// another footnote.
#[derive(Debug, Clone, PartialEq, Hash)]
pub enum FootnoteBody {
    Content(Content),
    Reference(Label),
}

cast! {
    FootnoteBody,
    self => match self {
        Self::Content(v) => v.into_value(),
        Self::Reference(v) => v.into_value(),
    },
    v: Content => Self::Content(v),
    v: Label => Self::Reference(v),
}

/// An entry in a footnote list.
///
/// This function is not intended to be called directly. Instead, it is used in
/// set and show rules to customize footnote listings.
///
/// ```example
/// #show footnote.entry: set text(red)
///
/// My footnote listing
/// #footnote[It's down here]
/// has red text!
/// ```
///
/// _Note:_ Footnote entry properties must be uniform across each page run (a
/// page run is a sequence of pages without an explicit pagebreak in between).
/// For this reason, set and show rules for footnote entries should be defined
/// before any page content, typically at the very start of the document.
#[elem(
    name = "entry",
    title = "Footnote Entry",
    since = "0.4.0",
    Locatable,
    Tagged,
    ShowSet
)]
pub struct FootnoteEntry {
    /// The footnote for this entry. Its location can be used to determine the
    /// footnote counter state.
    ///
    /// ```example
    /// #show footnote.entry: it => {
    ///   let loc = it.note.location()
    ///   counter(footnote).display(at: loc, "1: ")
    ///   it.note.body
    /// }
    ///
    /// Customized #footnote[Hello]
    /// listing #footnote[World! 🌏]
    /// ```
    #[required]
    pub note: Packed<FootnoteElem>,

    /// The separator between the document body and the footnote listing.
    ///
    /// ```example
    /// #set footnote.entry(
    ///   separator: repeat[.]
    /// )
    ///
    /// Testing a different separator.
    /// #footnote[
    ///   Unconventional, but maybe
    ///   not that bad?
    /// ]
    /// ```
    #[default(
        LineElem::new()
            .with_length(Ratio::new(0.3).into())
            .with_stroke(Stroke {
                thickness: Smart::Custom(Em::new(0.05).into()),
                ..Default::default()
            })
            .pack()
    )]
    pub separator: Content,

    /// The amount of clearance between the document body and the separator.
    ///
    /// ```example
    /// #set footnote.entry(clearance: 3em)
    ///
    /// Footnotes also need ...
    /// #footnote[
    ///   ... some space to breathe.
    /// ]
    /// ```
    #[default(Em::new(1.0).into())]
    pub clearance: Length,

    /// The gap between footnote entries.
    ///
    /// ```example
    /// #set footnote.entry(gap: 0.8em)
    ///
    /// Footnotes:
    /// #footnote[Spaced],
    /// #footnote[Apart]
    /// ```
    #[default(Em::new(0.5).into())]
    pub gap: Length,

    /// The indent of each footnote entry.
    ///
    /// ```example
    /// #set footnote.entry(indent: 0em)
    ///
    /// Footnotes:
    /// #footnote[No],
    /// #footnote[Indent]
    /// ```
    #[default(Em::new(1.0).into())]
    pub indent: Length,
}

impl Packed<FootnoteEntry> {
    /// Returns the content of the superscript that holds the number and links
    /// back to the footnote, and the entry body.
    pub fn realize(
        &self,
        engine: &mut Engine,
        styles: StyleChain,
    ) -> SourceResult<(Content, Content)> {
        let span = self.span();
        let default = StyleChain::default();
        let numbering = self.note.numbering.get_ref(default);
        let counter = Counter::of(FootnoteElem::ELEM);
        let Some(dest) = self.note.location() else {
            bail!(
                self.span(), "footnote entry must have a location";
                hint: "try using a query or a show rule to customize the footnote instead";
            );
        };

        let num = counter.display_at(engine, dest, styles, numbering, span)?;
        let alt = num.plain_text();
        let link = DirectLinkElem::new(dest, num, Some(alt)).pack().spanned(span);
        let sup = SuperElem::new(link).pack().spanned(span);
        let body = self.note.body_content().unwrap().clone();

        Ok((sup, body))
    }
}

impl ShowSet for Packed<FootnoteEntry> {
    fn show_set(&self, _: StyleChain) -> Styles {
        let mut out = Styles::new();
        out.set(ParElem::leading, Em::new(0.5).into());
        out.set(TextElem::size, TextSize(Em::new(0.85).into()));
        out
    }
}

cast! {
    FootnoteElem,
    v: Content => v.unpack::<Self>().unwrap_or_else(Self::with_content)
}

/// In HTML export, this is inserted at the end of the body to display
/// footnotes. In the future, we can expose this to allow customizing where the
/// footnotes appear. It could also be exposed for paged export.
#[elem(Locatable)]
pub struct FootnoteContainer {}

impl FootnoteContainer {
    /// Get the globally shared footnote container element.
    pub fn shared() -> &'static Content {
        singleton!(Content, FootnoteContainer::new().pack())
    }
}

/// This is an empty element inserted by the HTML footnote rule to indicate the
/// presence of the default footnote rule. It's only used by the error in
/// `FootnoteContainer::unsupported_with_custom_dom` and could be removed if
/// that's not needed anymore.
#[elem(Locatable)]
pub struct FootnoteMarker {}

/// Internal style marker for regions in which footnotes are dropped.
///
/// This is used where the body of an element is reproduced for reference
/// purposes (currently: the body of a heading in an outline entry), where
/// neither the footnote's marker nor its entry at the bottom of the page
/// should show up again.
#[elem]
pub struct FootnoteSuppress {
    /// Whether footnotes within the styled content are dropped.
    #[internal]
    #[ghost]
    pub enabled: bool,
}

/// Whether the content contains a footnote at any depth.
pub fn contains_footnote(content: &Content) -> bool {
    content
        .traverse(&mut |element| {
            if element.is::<FootnoteElem>() {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_break()
}

/// The plain text of the content, without the text of footnotes.
///
/// This is like [`Content::plain_text`], except that footnotes (and thus
/// their bodies) are skipped entirely.
pub fn plain_text_without_footnotes(content: &Content) -> EcoString {
    fn walk(content: &Content, text: &mut EcoString) {
        if content.is::<FootnoteElem>() {
            return;
        }

        if let Some(textable) = content.with::<dyn PlainText>() {
            textable.plain_text(text);
        }

        for (_, value) in content.fields() {
            walk_value(value, text);
        }
    }

    fn walk_value(value: Value, text: &mut EcoString) {
        match value {
            Value::Content(content) => walk(&content, text),
            Value::Array(array) => {
                for value in array {
                    walk_value(value, text);
                }
            }
            _ => {}
        }
    }

    let mut text = EcoString::new();
    walk(content, &mut text);
    text
}

/// Prepares content that reproduces an element's body (e.g. an outline entry)
/// so that footnotes within it don't show up a second time.
///
/// Footnotes that can be reached structurally are removed outright, so that
/// they also don't contribute to the content's plain text. Any remaining ones
/// (e.g. nested in an element whose fields we cannot rewrite generically) are
/// dropped during realization through the [`FootnoteSuppress`] style.
pub fn suppress_footnotes(content: Content) -> Content {
    if !contains_footnote(&content) {
        return content;
    }

    let mut content = content;
    strip_footnotes(&mut content);

    let mut styles = Styles::new();
    styles.set(FootnoteSuppress::enabled, true);
    content.styled_with_map(styles)
}

/// Removes all footnotes that are reachable through sequences and styled
/// elements.
fn strip_footnotes(content: &mut Content) {
    if content.is::<FootnoteElem>() {
        *content = Content::empty();
    } else if let Some(sequence) = content.to_packed_mut::<SequenceElem>() {
        for child in sequence.children.iter_mut() {
            strip_footnotes(child);
        }
    } else if let Some(styled) = content.to_packed_mut::<StyledElem>() {
        strip_footnotes(&mut styled.child);
    }
}

/// When to reset the footnote numbering.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FootnoteReset {
    /// Never reset the numbering.
    #[default]
    None,
    /// Reset the numbering at the start of every page.
    Page,
}

cast! {
    FootnoteReset,
    self => match self {
        Self::None => "none".into_value(),
        Self::Page => "page".into_value(),
    },
    v: Str => match v.as_str() {
        "none" => Self::None,
        "page" => Self::Page,
        _ => bail!("footnote reset must be \"none\" or \"page\""),
    },
}
