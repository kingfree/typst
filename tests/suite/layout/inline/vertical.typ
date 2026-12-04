--- vertical-basic paged ---
// Basic vertical text: Lines run from top to bottom and progress from right
// to left. Glyphs are set upright with the font's vertical alternates.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true, first-line-indent: 1em)
吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。

--- vertical-punctuation paged ---
// Punctuation is set with vertical forms; consecutive punctuation and
// line-final punctuation are compressed along the line.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true)
「そうか、」と彼は言った。「では、……。」

--- vertical-sideways paged ---
// Latin words and numbers of two or more characters are rotated sideways.
// Single characters and fullwidth letters are set upright.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true)
ＡＢＣやPDF、TeX 2026年版。1月。

--- vertical-page-columns paged ---
// Page-level columns are stacked along the block axis: The first column is on
// the right.
#set page(width: 100pt, height: 100pt, margin: 10pt, columns: 2)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true)
吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。

--- vertical-columns paged ---
// The `columns` element stacks columns along the block axis: The first column
// is on the right. A separator runs along the line direction.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true)
#columns(2, gutter: 4pt)[
  吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。
]

--- vertical-columns-separator paged ---
// A column separator runs along the line direction between the columns.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true)
#columns(2, gutter: 6pt, separator: line(stroke: 0.4pt))[
  吾輩は猫である。名前はまだ無い。どこで生れたかとんと見当がつかぬ。何でも薄暗いじめじめした所でニャーニャー泣いていた事だけは記憶している。
]

--- vertical-decoration paged ---
// Line decorations are drawn along the line direction. Underlines are on the
// right of the column and overlines on the left, mirroring their placement in
// horizontal writing mode. Strikethroughs run through the column's axis.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt)
#underline[漢字]と#overline[漢字]と#strike[漢字]

#underline[Latin]と#strike[abc]と#overline[xyz]

--- vertical-shift paged ---
// A baseline shift moves upright and sideways runs towards the left of the page
// (positive) or the right (negative), which is what superscripts and
// subscripts need in vertical writing mode.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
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
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb, features: (vert: 0))
#set par(leading: 5pt)
「引用」（括弧）——……ー

--- vertical-vert-fallback-cns paged ---
// The fullwidth colon and semicolon are upright and centered in Chinese
// typography (CLReq 2.1.2), so they are not rotated even when the font does not
// provide a vertical form for them. Only Japanese rotates them.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "zh", region: "TW", size: 10pt, dir: ttb, features: (vert: 0))
#set par(leading: 5pt)
甲：乙；丙。「丁」

--- vertical-box paged ---
// Inline boxes are rotated by 90° clockwise and centered on the column's axis.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt)
前#box(fill: aqua, inset: 2pt)[箱]後

--- vertical-korean paged ---
// Korean: Hangul and Hanja are upright, CJK brackets use the font's vertical
// forms, Latin words are sideways. Fullwidth punctuation keeps its natural
// width (Korean has no CJK punctuation compression rules).
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true)
한국어 문장입니다. 「인용」과 (괄호), 1905년.

--- vertical-korean-jamo paged ---
// Conjoining jamo (NFD Hangul) are upright and composed by the shaper.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK KR", lang: "ko", size: 10pt, dir: ttb)
#set par(leading: 5pt)
"\u{1112}\u{1161}\u{11AB}\u{1100}\u{1173}\u{11AF}"

--- vertical-single-char paged ---
// A single Latin letter or digit at the end of a text element is upright, just
// like one in the middle of a paragraph.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt)
#text[a]字#text[1]月 a字

--- vertical-vietnamese paged ---
// Vietnamese: Latin words are rotated sideways as a whole, including
// single-letter words.
#set page(width: 100pt, height: 100pt, margin: 10pt)
#set text(font: ("Libertinus Serif", "Noto Serif CJK JP"), lang: "vi", size: 10pt, dir: ttb)
#set par(leading: 5pt, justify: true)
Tôi là người Việt Nam. Ý tưởng mới.

--- vertical-jis-line-end paged ---
// JIS X 4051 keeps the half-width space after a full stop at the end of a line
// (句点類の後ろは、行末に配置する場合を含めて必ず二分アキを確保する), while other
// punctuation may be set solid there. Here the second line ends with a full stop
// and the last line with a comma.
#set page(width: 100pt, height: 50pt, margin: 10pt)
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, dir: ttb)
#set par(leading: 5pt)
あいうえお。かきくけこ、

--- vertical-btt eval ---
// Bottom-to-top text is not supported.
// Error: 16-19 bottom-to-top text direction is not supported
#set text(dir: btt)
