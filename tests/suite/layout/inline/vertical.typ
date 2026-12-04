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
// The `columns` element is not supported in vertical writing mode.
#set text(dir: ttb)
// Error: 13-14 the `columns` element is not supported in vertical writing mode; use `page(columns: ..)` instead
#columns(2)[x]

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

--- vertical-btt eval ---
// Bottom-to-top text is not supported.
// Error: 16-19 bottom-to-top text direction is not supported
#set text(dir: btt)
