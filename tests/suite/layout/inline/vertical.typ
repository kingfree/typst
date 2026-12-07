--- vertical-basic paged ---
// Basic vertical text: Lines run from top to bottom and progress from right
// to left. Glyphs are set upright with the font's vertical alternates.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true, first-line-indent: 1em)
吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。

--- vertical-punctuation paged ---
// Punctuation is set with vertical forms; consecutive punctuation and
// line-final punctuation are compressed along the line.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
「そうか、」と彼は言った。「では、……。」

--- vertical-punct-fallback-consecutive paged ---
// Consecutive punctuation is compressed even if one of the marks has to be set
// sideways because the font lacks a vertical form for it (`vert`). The result is
// the same as in horizontal writing mode.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#context {
  assert.eq(measure[田。」田].width, 35pt)
  assert.eq(measure[田。「田].width, 35pt)
  assert.eq(measure[田。田].width, 30pt)
}

--- vertical-sideways paged ---
// Latin words and numbers of two or more characters are rotated sideways.
// Single characters and fullwidth letters are set upright.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
ＡＢＣやPDF、TeX 2026年版。1月。

--- vertical-page-columns paged ---
// Page-level columns are stacked along the block axis: The first column is on
// the right.
#set page(width: 100pt, height: 100pt, margin: 10pt, columns: 2)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。

--- vertical-columns paged ---
// The `columns` element stacks columns along the block axis: The first column
// is on the right. A separator runs along the line direction.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
#columns(2, gutter: 4pt)[
  吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。
]

--- vertical-columns-separator paged ---
// A column separator runs along the line direction between the columns.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
#columns(2, gutter: 6pt, separator: line(stroke: 0.4pt))[
  吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。
]

--- vertical-decoration paged ---
// Line decorations are drawn along the line direction. Underlines are on the
// right of the column and overlines on the left, mirroring their placement in
// horizontal writing mode. Strikethroughs run through the column's axis.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#underline[漢字]と#overline[漢字]と#strike[漢字]

#underline[Latin]と#strike[abc]と#overline[xyz]

--- vertical-shift paged ---
// A baseline shift moves upright and sideways runs towards the left of the page
// (positive) or the right (negative), which is what superscripts and
// subscripts need in vertical writing mode.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
漢字#super[2]と漢字#sub[2]

x#super[2]とx#sub[2]

--- vertical-vert-fallback paged ---
// Characters whose glyphs are rotated in vertical writing mode (UCD
// `VerticalOrientation = R`/`Tr`) are set sideways if the font does not provide
// a vertical form for them, so that the page-level rotation rotates them by 90°
// clockwise. Here the `vert` feature is disabled, which removes the vertical
// form of the prolonged sound mark.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl", features: (vert: 0))
#set par(leading: 5pt)
「引用」（括弧）——……ー

--- vertical-vert-fallback-cns paged ---
// The fullwidth colon and semicolon are upright and centered in Chinese
// typography (CLReq 2.1.2), so they are not rotated even when the font does not
// provide a vertical form for them. Only Japanese rotates them.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "zh", region: "TW", size: 10pt, writing-mode: "vertical-rl", features: (vert: 0))
#set par(leading: 5pt)
甲：乙；丙。「丁」

--- vertical-box paged ---
// Inline boxes are rotated by 90° clockwise and centered on the column's axis.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
前#box(fill: aqua, inset: 2pt)[箱]後

--- vertical-korean paged ---
// Korean: Hangul and Hanja are upright, CJK brackets use the font's vertical
// forms, Latin words are sideways. Fullwidth punctuation keeps its natural
// width (Korean has no CJK punctuation compression rules) and the halfwidth
// marks are substituted by the ideographic ones (klreq 6.1.3).
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
한국어 문장입니다. 「인용」과 (괄호), 1905년.

--- vertical-korean-jamo paged ---
// Conjoining jamo (NFD Hangul) are upright and composed by the shaper. The
// string is a code expression, so that the text does not contain the quotation
// marks of the markup, which Korean vertical writing substitutes (klreq 6.1.3).
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#"\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF}"

--- vertical-single-char paged ---
// A single Latin letter or digit at the end of a text element is upright, just
// like one in the middle of a paragraph.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#text[a]字#text[1]月 a字

--- vertical-vietnamese paged ---
// Vietnamese: Latin words are rotated sideways as a whole, including
// single-letter words.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: ("Libertinus Serif", "Noto Serif CJK JP"), lang: "vi", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
Tôi là người Việt Nam. Ý tưởng mới.

--- vertical-jis-line-end paged ---
// JIS X 4051 keeps the half-width space after a full stop at the end of a line
// (句点類の後ろは、行末に配置する場合を含めて必ず二分アキを確保する), while other
// punctuation may be set solid there. Here the second line ends with a full stop
// and the last line with a comma.
#set page(width: 100pt, height: 50pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
あいうえお。かきくけこ、

--- vertical-punct-adjust-solid paged ---
// With `text.punct-adjust: solid`, fullwidth punctuation is never compressed,
// neither by the consecutive punctuation rules nor by justification, so every
// character occupies exactly one cell of the character grid.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
#set text(punct-adjust: "solid")
「そうか、」と彼は言った。「では、……。」

--- vertical-punct-adjust-auto paged ---
// The line is 7.5em long, so eight characters only fit if the full stop is
// squeezed. With the default `text.punct-adjust: auto`, the line breaker is
// allowed to do that.
#set page(width: 100pt, height: 95pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
一二三四五六七。八

--- vertical-punct-adjust-grid paged ---
// With `text.punct-adjust: grid`, the rule-based compression of consecutive
// punctuation and of line-start / line-end punctuation stays in effect, but
// justification and the line breaker may not squeeze punctuation to fit a line.
// Compared to `vertical-punct-adjust-auto`, the full stop moves to the next
// column and the first column is justified over six characters instead.
#set page(width: 100pt, height: 95pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
#set text(punct-adjust: "grid")
一二三四五六七。八

--- vertical-punct-adjust-half paged ---
// With `text.punct-adjust: half`, the reading marks and the paired punctuation
// take half an em box, with the ink at the start of the box, while the
// sentence-final marks keep a full one. Compared to
// `vertical-punct-adjust-solid`, the commas and the quotation marks are half
// as wide, so the text needs fewer columns.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
#set text(punct-adjust: "half")
「そうか、」と彼は言った。「では、……。」

--- vertical-punct-adjust-half-fit paged ---
// The line is 7.5em long. With `text.punct-adjust: half`, the comma takes half
// a cell, so all eight characters fit into the first column; with `solid` the
// comma would push the last character into a second column.
#set page(width: 100pt, height: 95pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt, justify: true)
#set text(punct-adjust: "half")
一二三四五六，八

--- vertical-vertical-forms paged ---
// The vertical presentation forms (U+FE41..U+FE44, U+FE47, U+FE48) already are
// vertical, so they are set upright (UCD `VerticalOrientation = U`).
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
// Warning: 34-42 character `﹇` (U+FE47) is missing from the font family `Noto Serif CJK JP`
// Hint: 34-42 the character will be rendered as a missing glyph
// Warning: 42-50 character `﹈` (U+FE48) is missing from the font family `Noto Serif CJK JP`
// Hint: 42-50 the character will be rendered as a missing glyph
"\u{FE41}\u{FE42}\u{FE43}\u{FE44}\u{FE47}\u{FE48}"

--- vertical-punct-adjust-half-ink paged ---
// With `text.punct-adjust: "half"`, the fullwidth punctuation that measures
// one em is halved and its ink is moved into the remaining half of the cell,
// so that it does not overlap the following character.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#set text(punct-adjust: "half")
甲：乙。丙「丁」戊

--- vertical-line-thickness paged ---
// A line that only holds smaller text is still as thick as the paragraph's base
// font size, so that the column pitch stays the same and the character grid is
// not broken by a column of notes.
#set page(width: 60pt, height: 40pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
本文#text(size: 0.75em)[注釈]

--- vertical-columns-inline paged ---
// With `axis: "inline"`, the region is split along the line direction: In
// vertical writing mode, this produces two bands that lie above each other
// (上下分栏). Within a band, the lines still progress from right to left.
#set page(width: 120pt, height: 120pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 4pt)
#columns(2, gutter: 8pt, axis: "inline")[
  一#linebreak()二#linebreak()三#linebreak()四#linebreak()五#linebreak()六#linebreak()七#linebreak()八#linebreak()九#linebreak()十#linebreak()甲#linebreak()乙#linebreak()丙#linebreak()丁#linebreak()
]

--- vertical-columns-block paged ---
// With `axis: "block"`, the region is split along the block direction: In
// vertical writing mode, this produces two columns that lie next to each
// other, the first one on the right.
#set page(width: 120pt, height: 120pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 4pt)
#columns(2, gutter: 4pt, axis: "block")[
  吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。
]

--- vertical-columns-inline-separator paged ---
// The separator between two bands runs along the block direction, so that it
// separates the bands from each other.
#set page(width: 120pt, height: 120pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 4pt)
#columns(2, gutter: 8pt, axis: "inline", separator: line(stroke: 0.4pt))[
  一#linebreak()二#linebreak()三#linebreak()四#linebreak()五#linebreak()六#linebreak()七#linebreak()八#linebreak()九#linebreak()十#linebreak()甲#linebreak()乙#linebreak()丙#linebreak()丁#linebreak()
]

--- columns-inline-horizontal paged ---
// In horizontal writing mode, `axis: "inline"` is the default behavior:
// The columns lie next to each other.
#set page(width: 200pt, height: 120pt, margin: 10pt)
#set text(size: 8pt)
#set par(leading: 4pt)
#columns(2, gutter: 8pt, axis: "inline")[
  A#linebreak()B#linebreak()C#linebreak()D#linebreak()E#linebreak()F#linebreak()G#linebreak()H#linebreak()I#linebreak()J
]

--- columns-block-horizontal paged ---
// In horizontal writing mode, `axis: "block"` produces bands that lie above
// each other.
#set page(width: 200pt, height: 120pt, margin: 10pt)
#set text(size: 8pt)
#set par(leading: 4pt)
#columns(2, gutter: 8pt, axis: "block")[
  A#linebreak()B#linebreak()C#linebreak()D#linebreak()E#linebreak()F#linebreak()G#linebreak()H#linebreak()I#linebreak()J
]

--- vertical-dir-vertical eval ---
// Vertical text is selected with `writing-mode`, not `dir`.
// Error: 16-19 vertical text is selected with `writing-mode`, not `dir`
// Hint: 16-19 use `text(writing-mode: "vertical-rl")`
#set text(dir: ttb)

--- vertical-logical-props paged ---
// The logical properties adapt to the writing mode: `inline-space` runs along
// the line, `inline-size` is the size along the line and `block-size` the size
// across it, and `move(di:, db:)` moves along the inline and block axes.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#context {
  assert.eq(measure[甲#inline-space(1em)乙].width, 30pt)
  assert.eq(measure(box(inline-size: 2em, block-size: 1em)[甲]).width, 20pt)
  assert.eq(measure(box(inline-size: 2em, block-size: 1em)[甲]).height, 10pt)
}
#move(di: 1em, db: 0.5em)[丁]
#align(block-start)[丙]

--- vertical-writing-mode-mixed paged ---
// The writing mode is inherited and can be switched per block.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt)
横排の文。
#block[
  #set text(writing-mode: "vertical-rl")
  縦組みの文。
]

--- vertical-writing-mode-mixed-2 paged ---
// Horizontal content inside a vertical flow is laid out in page coordinates and
// rotated back, so that it stands upright on the page.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
縦組みの文。
#block[
  #set text(writing-mode: "horizontal-tb")
  横排の文。
]

--- vertical-writing-mode-table paged ---
// Elements with a native layout function (tables, grids, lists, ...) are laid
// out in the coordinate system of their own writing mode: A horizontal table in
// a vertical flow is transposed and rotated back, so that it stands upright on
// the page and its inline extent is its height.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#context {
  let t = measure({
    set text(writing-mode: "horizontal-tb")
    table(columns: 2, [甲], [乙])
  })
  assert(t.width < t.height)
}
#block[
  #set text(writing-mode: "horizontal-tb")
  #table(columns: 2, [甲], [乙], [丙], [丁])
]

--- vertical-lr paged ---
// In `vertical-lr`, lines run from top to bottom and progress from left to
// right. Glyphs are set upright with the font's vertical alternates, just
// like in `vertical-rl`.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-lr")
#set par(leading: 5pt, justify: true, first-line-indent: 1em)
吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。

--- vertical-lr-sideways paged ---
// Latin words and numbers of two or more characters are rotated sideways and
// single characters are set upright. The page transform of `vertical-lr`
// mirrors the frame, which the sideways runs compensate for.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-lr")
#set par(leading: 5pt, justify: true)
ＡＢＣやPDF、TeX 2026年版。1月。

--- vertical-lr-decoration paged ---
// Decorations are mirrored in `vertical-lr`: underlines are on the left of the
// column and overlines on the right, because the block axis points to the
// right.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-lr")
#underline[甲乙]#overline[丙丁]#strike[戊己]

--- vertical-lr-mixed paged ---
// Horizontal content inside a `vertical-lr` flow is mirrored into the
// transposed frame, so that it stands upright on the page.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-lr")
縦組みの文。
#block[
  #set text(writing-mode: "horizontal-tb")
  横排の文。
]

--- vertical-khitan paged ---
// Warning: character `𘬀` (U+18B00) is missing from the font family `Noto Serif CJK JP`
// Hint: the character will be rendered as a missing glyph
// Warning: character `𘬁` (U+18B01) is missing from the font family `Noto Serif CJK JP`
// Hint: the character will be rendered as a missing glyph
// Warning: character `𘬂` (U+18B02) is missing from the font family `Noto Serif CJK JP`
// Hint: the character will be rendered as a missing glyph
// Khitan small script is written in vertical columns. Its words are clusters
// of two to eight characters that are separated by spaces (WG2 N4943), which
// is where lines break; there is no break opportunity inside a cluster, as
// UAX #14 gives the characters the class AL.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", size: 10pt, writing-mode: "vertical-rl")
#context {
  let cluster = "𘬀𘬁𘬂"
  let text = cluster + " " + cluster + " " + cluster + " " + cluster
  assert(measure(text, width: 30pt).height > 10pt)
  assert.eq(measure(cluster * 4, width: 30pt).height, 10pt)
}

--- kinsoku-push-in paged ---
// With `kinsoku: "push-in"`, the punctuation at the end of a line may be
// squeezed so that one more character fits onto the line (追込み); with the
// default `push-out` the character is moved to the next line (追出し).
#set page(width: 102pt, height: 70pt, margin: 5pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt)
#block(width: 92pt, stroke: 0.3pt + red)[甲乙丙丁戊己庚辛壬。癸子丑寅卯辰巳午未申酉戌亥。]
#block(width: 92pt, stroke: 0.3pt + red, text(kinsoku: "push-in")[甲乙丙丁戊己庚辛壬。癸子丑寅卯辰巳午未申酉戌亥。])

--- kinsoku-hanging-punctuation paged ---
// With `hanging-punctuation`, the punctuation at the end of a line is not
// trimmed; its whole em box sticks out of the line (ぶら下げ).
#set page(width: 102pt, height: 70pt, margin: 5pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt)
#block(width: 92pt, stroke: 0.3pt + red, text(hanging-punctuation: true)[甲乙丙丁戊己庚辛壬。癸子丑寅卯辰巳午未申酉戌亥。])

--- vertical-combine-upright paged ---
// With `combine-upright`, runs of two to three halfwidth characters are set
// upright in a single em box (縦中横); longer runs stay sideways.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
明治38年、2026年、1905年
#set text(combine-upright: "digits")
明治38年、2026年、1905年
#set text(combine-upright: "all")
明治38年、TeX、ABC、1月

--- vertical-page-logical-size paged ---
// `page(inline-size:)` is the length of a line and `page(block-size:)` the
// extent across the columns.
#set page(inline-size: 80pt, block-size: 60pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
甲乙丙

--- vertical-inline-layout-mid paged ---
// In vertical writing mode, a `layout()` element can be used inline: It does not
// interrupt the paragraph, so the following content stays in the same column,
// and `size.width` is the width that is still available in the line. The line is
// 80pt long and three characters precede the element, so less than a full line
// is left. A block-level `layout()` would receive the full 80pt.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
甲乙丙#layout(size => {
  assert(size.width < 80pt)
  assert(size.width > 0pt)
  box(width: size.width, height: 2pt, fill: red)
})丁戊

--- vertical-inline-layout-line-start paged ---
// A `layout()` element at the start of a paragraph stays block-level and
// receives the full width of the region.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#layout(size => {
  assert.eq(size.width, 80pt)
  box(width: size.width, height: 2pt, fill: blue)
})
甲乙丙

--- vertical-inline-layout-new-line paged ---
// Right after a line break, the whole line is available again. The element is
// inline here, because it continues the paragraph that precedes it.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
甲乙丙#linebreak()#layout(size => {
  assert.eq(size.width, 80pt)
  box(width: size.width, height: 2pt, fill: green)
})丁戊

--- vertical-inline-layout-block paged ---
// A `layout()` element that stands on its own keeps its block-level semantics,
// so it still works as a column separator.
#set page(width: 120pt, height: 120pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 4pt)
#columns(2, gutter: 8pt, axis: "inline", separator: layout(size => {
  assert(size.width > 0pt)
  line(length: 100%, stroke: 0.4pt)
}))[
  一#linebreak()二#linebreak()三#linebreak()四#linebreak()五#linebreak()六
]

--- horizontal-inline-layout-unchanged paged ---
// In horizontal writing mode, `layout()` is still block-level: It interrupts the
// paragraph and receives the full width of the region.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(size: 10pt)
abc#layout(size => {
  assert.eq(size.width, 80pt)
  box(width: size.width, height: 2pt, fill: red)
})def

--- vertical-korean-substitution paged ---
// Korean vertical writing uses the ideographic comma and full stop and the
// corner brackets (klreq 6.1.2, 6.1.3). The halfwidth marks and the curly
// quotation marks are substituted before shaping, so that the font's vertical
// forms apply to them.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 0pt)
#context {
  // Every substituted mark takes one em box.
  assert.eq(measure[서울,부산].width, 50pt)
  assert.eq(measure[“안녕”].width, 40pt)
  assert.eq(measure[‘인용’].width, 40pt)
  // Decimal points and thousands separators are not sentence punctuation.
  assert(measure[3.14].width < 25pt)
}
서울, 부산. “안녕” ‘인용’ 3.14

--- vertical-korean-linebreak paged ---
// Korean may break between any two Hangul syllables, but punctuation and
// symbols stay attached to the word they belong to (klreq 7.1.2–7.1.4, CSS WG
// issue #14627). The lines are 2.2em long, so two characters fit.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 0pt)
#context {
  let lines(s) = measure(block(inline-size: 2.2em)[#s]).height
  // 표(일반석)는: No break before `(` and none after `)`.
  assert.eq(lines[표(일반석)는], 30pt)
  // 50%가: No break between `%` and `가`.
  assert.eq(lines[50%가], 10pt)
  // 글쎄…라고: No break after the ellipsis.
  assert.eq(lines[글쎄…라고], 30pt)
  // 서울/부산행: No break after the slash.
  assert.eq(lines[서울/부산행], 30pt)
  // 『토지』를: No break after the closing bracket.
  assert.eq(lines[『토지』를], 20pt)
}
표(일반석)는 50%가 글쎄…라고 서울/부산행 『토지』를

--- vertical-korean-keep-all paged ---
// With `text.word-break: "keep-all"`, Korean is broken at word boundaries only
// (어절 단위, klreq 7.1.1).
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 0pt)
#context {
  let lines(s, wb) = measure(block(inline-size: 2.2em)[#set text(word-break: wb);#s]).height
  // 한글한글 한글한글: Only the space is a break opportunity.
  assert.eq(lines([한글한글 한글한글], "keep-all"), 20pt)
  assert.eq(lines([한글한글 한글한글], "normal"), 40pt)
  // 한글이란: No break within the word.
  assert.eq(lines([한글이란], "keep-all"), 10pt)
}
한글한글 한글한글

--- vertical-korean-punct-box paged ---
// Korean fullwidth punctuation keeps its full em box: it is neither compressed
// by the line breaker nor by justification (klreq 4.1.2). With
// `punct-adjust: half`, the user asks for half-width punctuation explicitly.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 0pt, justify: true)
#context {
  let lines(s, adj) = measure(block(inline-size: 7.6em)[#set text(punct-adjust: adj);#s]).height
  // Eight glyphs take 8em; only with half-width punctuation do they fit into
  // the 7.6em long line.
  assert.eq(lines([가나다라마바，아], "auto"), 20pt)
  assert.eq(lines([가나다라마바，아], "half"), 10pt)
}
가나다라마바，아

--- vertical-korean-justification paged ---
// When a Korean line is adjusted, the inter-character width is not widened
// before and after brackets, marks, middle dots, dividing punctuation, hyphens
// and fullwidth spaces (klreq 7.2.2), so that characters and symbols that
// belong together stay grouped. Here only the space is stretched.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 0pt, justify: true)
#block(inline-size: 9em)[가「나」다 라·마#linebreak(justify: true)]

--- vertical-combined-decoration paged ---
// A combined 縦中横 run is treated as a single upright glyph for layout and
// decoration (CSS Writing Modes 4), so its decoration spans the whole em box.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set text(combine-upright: "digits")
#set par(leading: 5pt)
#underline[甲12乙]#overline[丙34丁]

--- vertical-deco-evade paged ---
// With `evade`, a decoration skips the parts where a glyph's ink crosses it,
// just as in horizontal mode: The descenders of the sideways Latin word leave
// gaps in the underline on the right of the column and in the overline on its
// left.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
#underline[甲 gjp 乙]#overline[丙 gjp 丁]

--- vertical-rtl paged ---
// Right-to-left scripts are typeset sideways, as if in a horizontal layout
// (CSS `text-orientation: mixed`), and keep their bidi direction, so that
// their contextual and mirrored glyphs stay intact: The Arabic word is rotated
// and joined, and the isolated Hebrew letter is rotated as well (the
// orientation rule itself is unit-tested in `vertical.rs`).
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: ("Noto Serif Hebrew", "Noto Sans Arabic", "Noto Serif CJK JP"), size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 5pt)
甲 مرحبا 乙 א

--- vertical-korean-script paged ---
// klreq 7.1.4: No line break between a base character and its super- or
// subscript, and none within a string of footnote numbers.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 0pt)
#context {
  let lines(s) = measure(block(inline-size: 2.2em)[#s]).height
  // 가¹²³⁴⁵: The script stays with its base, so the line is not broken.
  assert.eq(lines[가#super[12345]], 10pt)
}
가#super[12345]나

--- vertical-synthesized-metrics paged ---
// Fonts without vertical metrics get a synthesized character frame of one em
// (CSS Writing Modes 3 requires user agents to synthesize them). A single
// upright letter therefore occupies exactly one cell, just like it does in a
// CJK font that provides `vmtx`.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Sans", size: 10pt, writing-mode: "vertical-rl")
#set par(leading: 0pt)
#context {
  // An isolated letter is set upright in a one em frame.
  assert.eq(measure[a].width, 10pt)
  // Two letters are rotated sideways and keep their horizontal metrics.
  assert(measure[ab].width < 20pt)
}
a b

--- korean-horizontal-unchanged paged ---
// Horizontal Korean text is unaffected: The punctuation marks are not
// substituted and the line breaking rules of the vertical mode do not apply.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt)
#set par(leading: 0pt)
#context {
  // The halfwidth comma keeps its width.
  assert(measure[서울,부산].width < 45pt)
  // `50%가` may still be broken between `%` and `가`.
  let one = measure[가].height
  assert.eq(measure(block(width: 2.2em)[50%가]).height, 2 * one)
}
서울, 부산. “안녕”

