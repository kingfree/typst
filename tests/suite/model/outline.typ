--- outline-spacing paged pdftags ---
#set pdf(standard: "ua-1")
#set heading(numbering: "1.a.")
#set outline.entry(fill: none)
#show outline.entry.where(level: 1): set block(above: 1.2em)

#outline()

#show heading: none
= A
== B
== C
= D
== E

--- outline-indent-auto paged ---
#set heading(numbering: "I.i.")
#set page(width: 150pt)
#show heading: none

#context test(outline.indent, auto)
#outline()

= A
== B
== C
== D
=== Title that breaks across lines
= E
== F
=== Aligned

--- outline-indent-auto-mixed-prefix paged ---
#show heading: none
#show outline.entry.where(level: 1): strong

#outline()

#set heading(numbering: "I.i.")
= A
== B
=== Title that breaks
= C
== D
= E
#[
  #set heading(numbering: none)
  = F
  == Numberless title that breaks
  === G
]
= H

--- outline-indent-auto-mixed-prefix-short paged ---
#show heading: none

#outline()

#set heading(numbering: "I.i.")
= A
#set heading(numbering: none)
= B

--- outline-indent-auto-no-prefix paged ---
#show heading: none

#outline()

= A
== B
=== Title that breaks across lines
= C
== D
=== E

--- outline-indent-zero paged ---
#set heading(numbering: "1.a.")
#show heading: none

#outline(indent: 0pt)

= A
== B
=== C
==== Title that breaks across lines
#set heading(numbering: none)
== E
= F

--- outline-indent-fixed paged ---
#set heading(numbering: "1.a.")
#show heading: none

#outline(indent: 1em)

= A
== B
=== C
==== Title that breaks
#set heading(numbering: none)
== E
= F

--- outline-indent-func paged ---
#set heading(numbering: "1.a.")
#show heading: none

#outline(indent: n => (0pt, 1em, 2.5em, 3em).at(n))

= A
== B
=== C
==== Title breaks
#set heading(numbering: none)
== E
= F

--- outline-indent-bad-type paged ---
// Error: 18-34 expected relative length, found dictionary
#outline(indent: n => (a: "dict"))

= Heading

--- outline-indent-function-panic-trace paged trace ---
// Error: 19-26 panicked
#let compute(n) = panic()

// Trace: 22-29 (1) while calling `compute`
#set outline(indent: compute)

// Trace: 2-11 (2) while processing entry element
#outline()

= Heading

--- outline-entry paged ---
#set page(width: 150pt)
#set heading(numbering: "1.")

#show outline.entry.where(level: 1): set block(above: 12pt)
#show outline.entry.where(level: 1): strong

#outline(indent: auto)

#show heading: none
= Introduction
= Background
== History
== State of the Art
= Analysis
== Setup

--- outline-entry-complex paged ---
#set page(width: 150pt, numbering: "I", margin: (bottom: 20pt))
#set heading(numbering: "1.")

#set outline.entry(fill: repeat[--])
#show outline.entry.where(level: 1): it => link(
  it.element.location(),
  it.indented(it.prefix(), {
    emph(it.body())
    [ ]
    text(luma(100), box(width: 1fr, repeat[--·--]))
    [ ]
    it.page()
  })
)

#counter(page).update(3)
#outline()

#show heading: none

= Top heading
== Not top heading
=== Lower heading
=== Lower too
== Also not top

#pagebreak()
#set page(numbering: "1")

= Another top heading
== Middle heading
=== Lower heading

--- outline-entry-inner paged ---
#set heading(numbering: "1.")
#show outline.entry: it => block(it.inner())
#show heading: none

#set outline.entry(fill: repeat[ -- ])
#outline()

= A
= B

--- outline-heading-start-of-page paged ---
#set page(width: 140pt, height: 200pt, margin: (bottom: 20pt), numbering: "1")
#set heading(numbering: "(a/1)")
#show heading.where(level: 1): set text(12pt)
#show heading.where(level: 2): set text(10pt)

#set outline.entry(fill: none)
#outline()

= A
= B
#lines(3)

// This heading is right at the start of the page, so that we can test
// whether the tag migrates properly.
#[
  #set heading(outlined: false)
  == C
]

A

== D
== F
==== G

--- outline-bookmark paged ---
// Ensure that `bookmarked` option doesn't affect the outline
#set heading(numbering: "(I)", bookmarked: false)
#set outline.entry(fill: none)
#show heading: none
#outline()

= A

--- outline-styled-text paged ---
#outline(title: none)

= #text(blue)[He]llo

--- outline-first-line-indent paged ---
#set par(first-line-indent: 1.5em)
#set heading(numbering: "1.1.a.")
#show outline.entry.where(level: 1): strong

#outline()

#show heading: none
= Introduction
= Background
== History
== State of the Art
= Analysis
== Setup

--- outline-bad-element paged ---
// Error: 2-27 cannot outline metadata
#outline(target: metadata)
#metadata("hello")

--- outline-par paged ---
// Ensure that an outline does not produce paragraphs.
#show par: highlight

#outline()

= A
= B
= C

--- outline-html html ---
#set heading(numbering: "1.1.")

#outline()

= A <a>
= B <b>
= C <c>
= D <d>
== E <e>
== F <f>
#heading(outlined: false, [G])
=== H // Should not be nested under F
===== I
#heading(level: 4, bookmarked: false)[J] // `bookmarked` has no effect
= K

--- outline-figure-html html ---
#outline(target: figure, title: [List of Figures])
#figure([A], caption: [The A])
#set text(lang: "fr")
#figure([B], caption: [Le B])
#set text(lang: "de")
#figure([C], caption: figure.caption(separator: " ~ ")[Das C])

--- issue-2048-outline-multiline paged ---
// Without the word joiner between the dots and the page number,
// the page number would be alone in its line.
#set page(width: 125pt)
#set heading(numbering: "1.a.")
#show heading: none

#outline()

= A
== This just fits here

--- issue-2530-outline-entry-panic-text paged ---
// Outline entry (pre-emptive)
// Error: 2-27 cannot outline text
#outline.entry(1, [Hello])

--- issue-2530-outline-entry-panic-heading paged ---
// Outline entry (pre-emptive, improved error)
// Error: 2-34 heading must have a location
// Hint: 2-34 try using a show rule to customize the outline.entry instead
#outline.entry(1, heading[Hello])

--- issue-4476-outline-rtl-title-ending-in-ltr-text paged ---
#set text(lang: "he")
#outline()

#show heading: none
= הוקוס Pocus
= זוהי כותרת שתורגמה על ידי מחשב

--- issue-4859-outline-entry-show-set paged ---
#set heading(numbering: "1.a.")
#show outline.entry.where(level: 1): set outline.entry(fill: none)
#show heading: none

#outline()

= A
== B

--- issue-5176-outline-cjk-title paged ---
#set text(font: "Noto Serif CJK SC")
#show heading: none

#outline(title: none)

= 测
= 很

--- issue-5615-outline-skip-level html pdftags ---
#set heading(numbering: "1.")

#outline(indent: 2em)

= A.1
#heading("B.1", level: 2, outlined: false, bookmarked: false)
=== C.1
=== C.2
=== C.3

#heading("A.2", level: 1, outlined: false, bookmarked: false)
== B.2
=== C.4
=== C.5

--- issue-5615-outline-skip-multiple-levels html pdftags ---
#set heading(numbering: "1.")

#outline(indent: 2em)

= A
#heading("B", level: 2, outlined: false, bookmarked: false)
#heading("C", level: 3, outlined: false, bookmarked: false)
==== D
#heading("A", level: 1, outlined: false, bookmarked: false)
#heading("B", level: 2, outlined: false, bookmarked: false)
#heading("C", level: 3, outlined: false, bookmarked: false)
=== C

--- outline-columns paged ---
// The title spans all columns, the entries flow into two columns and the
// page numbers are aligned at the end of each line.
#set page(width: 240pt, height: 120pt)
#set heading(numbering: "1.")
#set columns(gutter: 12pt)

#outline(columns: 2, title: [Contents])

#show heading: none
= Alpha
== Alpha one
== Alpha two
= Beta
== Beta one
= Gamma
== Gamma one

--- outline-columns-one paged ---
// With `columns: 1`, no column container is inserted and the layout is
// identical to a plain outline.
#set page(width: 240pt, height: 120pt)
#set heading(numbering: "1.")

#outline(columns: 1, title: [Contents])

#show heading: none
= Alpha
== Alpha one
== Alpha two
= Beta
== Beta one
= Gamma
== Gamma one

--- outline-columns-vertical-inline paged ---
// In vertical writing mode, `set columns(axis: "inline")` splits the entries
// into two bands that lie above each other; within a band, the columns still
// run from right to left.
#set page(width: 120pt, height: 120pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set columns(gutter: 6pt, axis: "inline")

#outline(columns: 2, title: none)

#show heading: none
= 巻一
== 篇一
== 篇二
= 巻二
== 篇三
= 巻三
== 篇四

--- outline-columns-vertical-block paged ---
// In vertical writing mode, `set columns(axis: "block")` splits the entries
// into two columns that lie next to each other, the first one on the right.
#set page(width: 120pt, height: 120pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set columns(gutter: 6pt, axis: "block")

#outline(columns: 2, title: none)

#show heading: none
= 巻一
== 篇一
== 篇二
= 巻二
== 篇三
= 巻三
== 篇四

--- outline-indent-vertical paged ---
// In vertical writing mode, the level indent sinks the entry along the line
// direction, just like a first-line indent does in horizontal writing mode. It
// must not add any space before the entry's column.
#set page(width: 120pt, height: 120pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#show heading: none
#show outline.entry: it => it.indented(it.prefix(), {
  [#metadata(it.level) <e>]
  it.body()
})

#outline(title: none, indent: 1em)

= 巻一
== 篇一
= 巻二

#context {
  let (a, b, c) = query(<e>).map(m => m.location().position())
  // The second-level entry starts one em lower along the line, while the
  // first-level entries start at the same height.
  test(b.y - a.y, 10pt)
  test(c.y - a.y, 0pt)
  // All columns advance by the same amount, so the indent does not push the
  // entry's column along the block axis.
  test(a.x - b.x, (a.x - c.x) / 2)
}

--- outline-indent-horizontal paged ---
// In horizontal writing mode, the level indent is applied at the line start and
// the entries stack along the block axis.
#set page(width: 150pt, height: 100pt, margin: 10pt)
#set text(size: 10pt)
#set par(leading: 5pt)
#show heading: none
#show outline.entry: it => it.indented(it.prefix(), {
  [#metadata(it.level) <e>]
  it.body()
})

#outline(title: none, indent: 1em)

= A
== B
= C

#context {
  let (a, b, c) = query(<e>).map(m => m.location().position())
  test(b.x - a.x, 10pt)
  test(c.x - a.x, 0pt)
  test(b.y - a.y, (c.y - a.y) / 2)
}

--- outline-entry-leading-horizontal paged ---
// `entry-leading` sets the leading between the entries. With `auto`, the
// entries are spaced with the paragraph leading.
#set page(width: 200pt, height: 300pt, margin: 10pt)
#set text(size: 10pt)
#set par(leading: 5pt)
#show heading: none
#show outline.entry: it => it.indented(it.prefix(), {
  [#metadata(it.level) <e>]
  it.body()
})

#outline(title: none)
#outline(title: none, entry-leading: 25pt)

= A
= B
= C

#context {
  let plain = query(<e>).slice(0, 3).map(m => m.location().position())
  let custom = query(<e>).slice(3, 6).map(m => m.location().position())
  let plain-pitch = plain.at(1).y - plain.at(0).y
  let custom-pitch = custom.at(1).y - custom.at(0).y
  // Both outlines advance by a constant pitch per entry.
  test(calc.abs(plain.at(2).y - plain.at(1).y - plain-pitch) < 0.01pt, true)
  test(calc.abs(custom.at(2).y - custom.at(1).y - custom-pitch) < 0.01pt, true)
  // The explicit leading is 20pt larger than the paragraph leading.
  test(calc.abs(custom-pitch - plain-pitch - 20pt) < 0.01pt, true)
}

--- outline-entry-leading-vertical paged ---
// In vertical writing mode, `entry-leading` spaces the entries along the
// block axis, i.e. the columns advance by one line pitch per entry.
#set page(width: 260pt, height: 200pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#show heading: none
#show outline.entry: it => it.indented(it.prefix(), {
  [#metadata(it.level) <e>]
  it.body()
})

#outline(title: none)
#outline(title: none, entry-leading: 25pt)

= 巻一
= 巻二
= 巻三

#context {
  let plain = query(<e>).slice(0, 3).map(m => m.location().position())
  let custom = query(<e>).slice(3, 6).map(m => m.location().position())
  let plain-pitch = plain.at(0).x - plain.at(1).x
  let custom-pitch = custom.at(0).x - custom.at(1).x
  // Both outlines advance by a constant pitch per entry.
  test(calc.abs(plain.at(1).x - plain.at(2).x - plain-pitch) < 0.01pt, true)
  test(calc.abs(custom.at(1).x - custom.at(2).x - custom-pitch) < 0.01pt, true)
  // The explicit leading is 20pt larger than the paragraph leading.
  test(calc.abs(custom-pitch - plain-pitch - 20pt) < 0.01pt, true)
}
