// Tests for the Chinese positional numeral system (汉字位值), which is
// selected with the `〇` counting symbol. In contrast to the additive Chinese
// systems (`一` / `壹`), every decimal digit is written out on its own.

--- numbering-chinese-positional eval ---
#let t(pat: "〇", step: 1, ..vals) = {
  let num = 0
  for val in vals.pos() {
    if type(val) == int {
      num = val
    } else {
      test(numbering(pat, num), val)
      num += step
    }
  }
}

// One digit.
#t(pat: "〇", 1, "一", 2, "二", 3, "三", 4, "四", 5, "五", 6, "六", 7, "七", 8, "八", 9, "九")

// Two digits, with a zero at the end and in the middle.
#t(pat: "〇", 10, "一〇", 11, "一一", 20, "二〇", 47, "四七", 99, "九九")

// Three digits.
#t(pat: "〇", 100, "一〇〇", 101, "一〇一", 201, "二〇一", 999, "九九九")

// Four digits.
#t(pat: "〇", 1000, "一〇〇〇", 2024, "二〇二四", 9999, "九九九九")

// Zero is representable.
#t(pat: "〇", 0, "〇")

// The additive Chinese systems are unaffected.
#t(pat: "一", 10, "十", 47, "四十七")
#t(pat: "壹", 10, "拾", 47, "肆拾柒")

// Other numeral systems are unaffected.
#t(pat: "1", 47, "47")
#t(pat: "i", 4, "iv")
#t(pat: "a", 27, "aa")
#t(pat: "*", 2, "†")

--- numbering-chinese-positional-negative eval ---
// Error: 17-19 number must be at least zero
#numbering("〇", -1)

--- numbering-chinese-positional-page paged ---
#set page(numbering: "〇")
#set text(font: "Noto Serif CJK JP", lang: "ja")
#context test(counter(page).display(), "一")
#context test(counter(page).display("〇"), "一")
= 第一章
#pagebreak()
= 第二章

--- numbering-chinese-positional-vertical paged ---
#set page(numbering: "〇")
#set text(font: "Noto Serif CJK JP", lang: "ja", size: 10pt, writing-mode: "vertical-rl")
#context test(counter(page).display(), "一")
#context test(counter(page).display("〇"), "一")
= 竖排第一頁
#pagebreak()
= 竖排第二頁

--- numbering-chinese-positional-outline paged ---
#set page(numbering: "〇")
#set text(font: "Noto Serif CJK JP", lang: "ja")
#outline(title: [目　錄])
= 第一章
#pagebreak()
= 第二章
