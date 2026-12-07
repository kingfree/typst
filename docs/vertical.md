# 竖排（vertical writing mode）内核说明

本分支在 typst 0.15.1（`695ff9b`）上实现最小的竖排（縦組み / 直排）支持：
行自上而下、列自右向左（`vertical-lr` 下列自左向右），字形正立并使用字体的竖排字形（OpenType `vert`）。

```typst
#set text(writing-mode: "vertical-rl")   // 竖排；`dir` 只管行内方向（ltr / rtl）
```

## 1. 语义

| 事项 | 行为 |
|---|---|
| 行方向 | 行内自上而下（inline 轴 = 页面 y）；`vertical-rl` 换行后列向右→左推进（block 轴 = 页面 −x），`vertical-lr` 向左→右推进（block 轴 = 页面 +x） |
| 字形 | CJK 字符正立，走字体的 `vert` 竖排字形；标点、括号、长音符、小書き仮名由字体负责 |
| 拉丁/数字 | 连续 2 个及以上字符按词侧排（顺时针转 90°）；单个字符与全角字母正立 |
| 双向文本 | 段落基方向在竖排下恒为自上而下；RTL 文字（阿拉伯文、希伯来文等）一律侧排，并在 run 内保留自己的双向方向（CSS `text-orientation: mixed`：侧排 run 按横排排版后再旋转） |
| 行内盒 / 块级元素 | 按横排排好后整体顺时针转 90°（图表、表格、公式在竖排里的惯用处理），并居中于列轴 |
| 断行 / 禁则 / 两端对齐 / 标点挤压 | 完全复用横排流水线（UAX #14 + typst 的 CJK 规则）。约物间距按「位置 × 最小 / 希望 / 最大」三值表建模（`inline/punct.rs`）；禁则分两条维度：`text(kinsoku:)` 决定断行时是推入（追込み）还是推出（追出し），`text(hanging-punctuation:)` 决定行末全角标点是否悬挂（ぶら下げ） |
| 页面 | `binding` 默认 `right`（右綴じ），`vertical-lr` 下默认 `left`；`margin: (inside:, outside:)` 奇偶页镜像 |
| 页眉 / 页脚 / 页码 | 横排，位于天头 / 地脚 |
| 页级分栏 | `page(columns: n)` 支持：栏沿 block 轴堆叠，首栏在右 |
| `columns()` 元素 | 支持：段沿 block 轴堆叠，首段在右；`separator` 沿线方向；`balanced` 可用 |
| 行内装饰 | 按行的 em 盒定位，可跨列断开；`evade` 不生效（线连续）。`vertical-rl` 下 `underline` 在列的**右**侧、`overline` 在**左**侧，`vertical-lr` 下相反；`strike` 穿过列轴 |
| 基线位移 | `#super` / `#sub`、`text(baseline:)` 对正立字也生效：正位移往 block 方向（`vertical-rl` 页面左、`vertical-lr` 页面右），负位移相反 |
| 竖排字形回退 | 字体缺 `vert` 时，UCD `VerticalOrientation = R`/`Tr` 的字符（括号、破折号、省略号、长音符等）自动旋转 90°；全角冒号 / 分号只在日文（JIS）下才旋转，中文与韩文保持直立居中 |
| 逻辑属性 | `inline-space()` / `block-space()`、`block` / `box` / `page` 的 `inline-size` / `block-size`、`move(di:, db:)`、对齐 `block-start` / `block-end` / `inline-start` / `inline-end` 都按书写模式解释（见 §8） |
| 横竖混排 | 块级内容可以用 `text(writing-mode:)` 切换书写模式：与周围不同的片段在各自的坐标系里排版，再旋转回来（竖排嵌横排逆时针转 90°，横排嵌竖排顺时针转 90°）；行内不能切换，需要用 `box` / `block` 包起来。带原生 `layout` 的元素（表格 / 网格 / 列表 / 段組み / 块级公式 / `layout()`）同样转置，行内的形状 / 图片 / 变换不转置（`width` 沿行，要「页面上正立」由宏包用 `rotate` 抵消）。流外调用（顶层 `context` 块里的 `measure`，在文档级 realize 时求值）按周围样式的书写模式推断坐标系 |
| `vertical-lr` | 蒙古文、满文、八思巴文用的书写模式：行自上而下、列自左向右。页面变换是沿主对角线的**镜像**（`(x, y) -> (y, x)`）而不是旋转，所以正立段用镜像组、侧排段与行内非文本项用 `flip_y` 补偿；装饰线随镜像换边（`underline` 在列的**左**侧、`overline` 在**右**侧）；`binding` 默认 `left` |
| 縦中横 | `text(combine-upright: "digits" | "all")` + `combine-upright-max`（默认 3）：2–3 个半角字符横排塞进一格（CLReq 2.1.3），更长的串保持侧排；小数点与千分位算进同一串（`3.14` 不会被拆成 `3` + `14`）。合并结果在布局与装饰上视为单个正立字形（CSS Writing Modes 4），装饰线跨整格 |
| 整字网格 | `text(punct-adjust: "grid")`：标点保持整格，且所有 CJK 字符不被两端对齐拉伸或压缩，每个字恰好占一格 |
| 韩语 | 竖排下按 klreq 处理断行（`text(word-break: "normal" | "keep-all")`）、标点附着、1em 字框、符号替代与字间对齐，详见 §9 |
| HTML 导出 | 竖排下直接报错（PDF / PNG / SVG 正常） |

用户态的縦中横、ルビ、书籍模板见宏包
[`tategaki`](https://github.com/kingfree/tategaki)，内核不提供这些。

## 2. 实现：转置坐标系

核心想法是**不重写行内与流式布局**，而是让它们在「转置」后的坐标系里照常工作：

```
转置空间 (u, v)          页面空间 (X, Y)
u = 行内方向（沿行）  →   Y（向下）
v = 块的推进方向      →   −X（向左）
```

- 断行、禁则、两端对齐、标点挤压、孤行寡行控制全部沿用横排代码，
  `x_advance` 在转置空间里表示「沿行的前进量」。
- 页面层把区域宽高互换（`pages/run.rs`），流式布局照旧沿 `y` 填充；
  排完后把整个区域帧顺时针转 90°（`rotate_cw`），于是列从右向左推进。
- 竖排文本项本身是「沿 y 前进」的 `TextItem`（`y_advance` 为负，Y-up 约定），
  包在一个逆时针 90° 的 `GroupItem` 里；与页面层的顺时针 90° 相消，
  字形在页面上保持正立。侧排 run 不加这个组，页面旋转后正好是顺时针 90°。
- `vertical-lr` 的页面变换是**镜像**（`mirror`：`(x, y) -> (y, x)`），等于「先上下翻转
  再顺时针转 90°」。因此正立段改用镜像组、侧排段与行内非文本项加 `flip_y`；
  装饰线保持转置空间的语义（`underline` 在 block 轴起点的外侧），由镜像自动换边。

## 3. 改动清单

| 文件 | 改动 |
|---|---|
| `crates/typst-library/src/text/mod.rs` | 新增 `writing-mode`（`horizontal-tb` / `vertical-rl` / `vertical-lr`）、`kinsoku`（`push-out` / `push-in`）、`hanging-punctuation`、`word-break`（`normal` / `keep-all`）；`dir` 只保留 `ltr` / `rtl`，竖向值报错并提示改用 `writing-mode`；`combine-upright` / `combine-upright-max`（縦中横） |
| `crates/typst-layout/src/inline/vertical.rs`（新） | 朝向判定（RTL 文字一律侧排）、竖排成帧（含合并段的装饰线）、基线位移、竖排字形回退判定、标点墨迹校正；`vertical-lr` 下正立段用镜像组、侧排段用 `flip_y`；`orientations` 标出 `combine-upright` 合并的半角字符段，成帧时横向整形、正立放进一格（必要时缩放） |
| `crates/typst-layout/src/inline/shaping.rs` | `ShapedText` 加 `sideways` 字段与 `is_vertical()`；按朝向切分 run（竖排下的侧排 run 保留自己的双向方向）；`shape()` 的语言与地区直接从样式链读取；自上而下整形；缺 `vert` 时把需要旋转的字符改判为侧排；约物类别 `punct_class` 与 `apply_spacing`（行中可调性来自三值表）；`punct-adjust: grid` 下所有 CJK 字符锁定为一格；`ShapingContext` 记下语言，竖排韩语在整形前替换标点（`shape_segment`）并在 `calculate_adjustability` 里应用 1em 字框与字间加宽禁止；正立字形的竖排度量改由 `vmetrics::metrics` 提供 |
| `crates/typst-layout/src/inline/punct.rs`（新） | 约物三值表：`Spacing { min, desired, max }` × `Position { Start, Mid, End }` × 类别（墨迹在左 / 右 / 中）；行中可压到半格，行首行末裁掉无墨迹的半格，`push-in` 时可再压到零。三个位置由同一个 `spacing()` 给出，`mid_spacing()` 只是它在行中的取值 |
| `crates/typst-layout/src/inline/korean.rs`（新） | klreq 标点分类（cl1–cl14）统一成一张 `Klass` 表，行首禁则、标点附着、字间加宽禁止的边界都从它推出；竖排符号替代（带「替换后偏移 → 原文偏移」映射） |
| `crates/typst-layout/src/inline/vmetrics.rs`（新） | 竖排度量层：字体 `vmtx` / `VORG` 优先，缺失或不可用时合成 1em 字框（见 §10） |
| `crates/typst-layout/src/inline/linebreak.rs` | `breakpoints()` 里按 klreq 7.1 / CSS WG #14627 过滤韩语断点（含基字与上下标之间不断行）；`keep-all` 抑制字形单元之间的隐式断点；新增 `text_lang_at` / `word_break_at`，以及每段算一次的 `Rules`（非韩语、非 `keep-all` 的段落完全不做逐断点的样式查询） |
| `crates/typst-layout/src/inline/deco.rs` | 新增 `decorate_vertical`：按行的 em 盒画装饰线（underline / overline 在 block 轴起点 / 终点一侧，strike 穿轴；落在列的哪一侧由页面变换决定） |
| `crates/typst-layout/src/inline/mod.rs` | `Config.vertical` / `Config.lr` / `Config.kinsoku` / `Config.word_break` |
| `crates/typst-layout/src/inline/line.rs` | 韩语竖排下基字与上 / 下标之间不加宽（`adjust_korean_script_boundaries`，跨 run）；行内盒在竖排下居中于列轴；行首不再把竖排原点偏移当作 CJK–拉丁间距；`vertical-lr` 下非文本行内项 `flip_y`；行首 / 行末按三值表裁剪约物；`hanging-punctuation` 时行末全角标点不裁剪、其宽度不计入行宽 |
| `crates/typst-layout/src/flow/mod.rs` | `Config.vertical`；`ColumnConfig` 增加 `extent`（竖排下段沿 block 轴切分）；横竖混排：线程局部标记（周围书写模式）+ `Coordinates`（转置区域、排完用 `to_page` / `from_page` 变回来）；`mirror` / `flip_y` |
| `crates/typst-layout/src/flow/block.rs` | 带原生 `layout` 的块（`MultiLayouter`）按自身书写模式转置；`SingleLayouter`（形状 / 图片 / 变换）留在周围坐标系 |
| `crates/typst-layout/src/flow/compose.rs` | `page_contents` 按分栏轴统一处理：竖排的段組み（段沿 block 轴堆叠 + 段间分隔线） |
| `crates/typst-layout/src/pages/run.rs` | 区域转置 + `to_page`（`vertical-rl` 旋转、`vertical-lr` 镜像）；页眉页脚强制横排并在**页面坐标系**里排版；页级分栏与 `columns()` 走同一套 block 轴分栏（支持 `balanced` / `separator`） |
| `crates/typst-html/src/document.rs` | 竖排下拒绝 HTML 导出 |
| `tests/suite/layout/inline/linebreak.rs` | `kinsoku: "push-in"` 时简单断行器允许把行压到可调宽度（追込み） |
| `tests/suite/layout/inline/vertical.typ`（新） | 59 个竖排测试 |
| `tests/src/run.rs` | 测试框架：Windows 无符号链接权限时退化为复制（与竖排无关，可单独上游） |
| `tools/vo-intersect.py` | 由 UCD `VerticalOrientation.txt` 生成 `is_rotated_upright` 的字符表 |

整形细节：

- `rustybuzz` 以 `Direction::TopToBottom` 整形，自动启用 `vert`；
  竖排度量由 `inline/vmetrics.rs` 提供（字体 `vmtx` / `VORG` 优先，否则合成 1em 字框，
  见 §10）。
- `shape_range` 在竖排下额外按「朝向」切分 run（正立 / 侧排），侧排 run 仍按
  横向整形，保证拉丁词内的字距正确。
- 缺 `vert` 需要侧排时，正立段复用首次整形的字形（`ShapedText::sub_glyphs`），
  只有侧排段重新整形；相邻标点的挤压上下文因此不再在回退边界处丢失。
- 标点挤压沿用 typst 的 CLReq 规则（连续约物、行首行末约物），不做 JIS 专属处理。

## 4. 限制

- 竖排下段落基方向恒为自上而下：`direction: rtl` 不改变行的方向。RTL 文字侧排并在 run 内保留双向方向，但行内各 run 仍按逻辑顺序排列。
- 装饰线的 `evade`（避开字形墨迹）在竖排下与横排一致：线会断开字形墨迹穿过的部分；合并的縦中横段不参与（它的字形不在转置坐标系里）。
- 脚注、浮动体、页边行号沿 block 轴放置（页面的左缘 / 右缘），未做竖排专用版式。
- 块的 `width` / `height`、对齐的 `x` / `y` 在转置空间里解释：
  `width` 是行内方向（沿行），`height` 是 block 方向（列厚）。
- 标点位置已由内核校正（见 §7），不再依赖字体的 `vert` 字形。
- 縦中横、ルビ、割注不在内核里，由宏包用 `rotate` / `stack` / `box` 组合实现。
- 行内 `layout(size => …)` 只在竖排下可用；横排下块级 `layout()` 仍不能出现在段落里。
- `vertical-lr` 下的蒙古文 / 满文 / 八思巴文按侧排处理（UCD `VerticalOrientation = R`）：横向整形后由页面变换转回原生方向，依赖字体自带的连写特性；没有做这些文字的专用断行（按 UAX #14 的默认类别）。
- 书写模式与周围不同的片段只拿到**单个区域**（周围各区域共用行内方向的长度，转置后无法表达），因此不能跨区域断行。
- 行取り（标题占 N 行）仍在宏包层（`ja-heading`）：内核没有 `block(lines:)` 原语。
- 韩语的限制见 §9。

## 7. 竖排标点：位置与宽度策略

### 7.1 位置校正

点号（、。，：；？！）与小書き仮名在竖排里**不换字形**，只是在 em 盒里换位置：
横排字形的墨迹在**左下角**，竖排要求在**右上角**。

- 字体有 `vert` 时用字体的竖排字形；
- 字体**没有** `vert`（glyph id 仍是字符本身的默认字形）时，内核量出该字形的墨迹
  外框，把它沿 em 盒中心**镜像**到右上角（`inline/vertical.rs::punct_ink_shift`）；
  默认字形本来就已在右上角的字体不会被重复挪动；
- **台湾体例**（`lang: zh` + `region: TW|HK`，即 CNS 风格）下，点号一律移到 em 盒**正中**
  （CLReq 2.1.2、教育部《重訂標點符號手冊》），会覆盖字体 `vert` 的右上角字形。

这样宏包不再需要用 `box + move` 挪标点——那种做法会让被包住的标点脱离内核的
禁则与标点挤压。

### 7.2 宽度策略 `text(punct-adjust:)`

全角标点此前无条件参与两端对齐与断行的压缩，会把严格字格版面里的标点压成
任意宽度（例如 0.81em）。新增参数：

| 值 | 行为 |
|---|---|
| `auto`（默认） | 标点参与两端对齐与断行压缩，并遵守连续约物、行首行末规则（CLReq / JLReq） |
| `grid` | 对齐与断行时标点**保持整格**（严格字格）；连续约物挤压与行首行末规则仍然生效 |
| `solid` | 标点一律整格，不做任何挤压 |
| `half` | 读号与成对标点（`，、；：「」『』《》〈〉（）【】〔〕〖〗“”‘’`）占半格、墨迹在格首；句末标点（`。？！．`）保持整格且墨迹在格首；不再被两端对齐或连续约物规则压缩（中华书局式点校本） |

实现：字形上新增 `grid_locked` 标记；断行（`linebreak.rs` 的估算）与两端对齐
（`line.rs` / `shaping.rs` / `vertical.rs`）改用 `just_shrinkability()` /
`just_stretchability()`，被锁定的标点在那里为 0；规则性的调整（连续约物、
`adjust_cj_at_line_start` / `adjust_cj_at_line_end`）仍读完整可调宽度，行为不变。

横排路径同样可用该参数；不设置时行为与上游完全一致。

## 8. 逻辑属性

RFC #5908 主张逻辑 API 先行。本分支提供第一批：

| 逻辑属性 | 等价于 | 竖排下的含义 |
|---|---|---|
| `inline-space(amount, weak:)` | `h()` | 沿行方向（页面纵向）的间距 |
| `block-space(amount, weak:)` | `v()` | 列与列之间的间距 |
| `block(inline-size:)` / `box(inline-size:)` | `width` | 沿行方向的长度 |
| `block(block-size:)` / `box(block-size:)` | `height` | 跨行方向的厚度 |
| `page(inline-size:)` | 竖排下是 `height`，横排下是 `width` | 一行的长度 |
| `page(block-size:)` | 竖排下是 `width`，横排下是 `height` | 版心在列方向上的宽度 |
| `move(di:, db:)` | `dx` / `dy` | 沿行 / 跨行方向的位移 |
| `block-start` / `block-end` | `top` / `bottom` | 首列 / 末列 |
| `inline-start` / `inline-end` | `start` / `end` | 行首 / 行尾 |

`block` / `box` 的 `width` / `height` 在转置坐标系里本来就已经是逻辑的（`width` 沿行、`height` 跨行），逻辑名只是把它们显式写出来；`page` 的尺寸是物理的，所以 `inline-size` / `block-size` 会按书写模式互换。

## 9. 韩语（klreq）

依据 W3C《Requirements for Korean Text Layout》（klreq，2025-08-18 版）与 CSS WG
issue #14627（`word-break: keep-all` 不足以给出正确的韩语断行）。

| 事项 | 规则 | 来源 |
|---|---|---|
| 断行单位 | `text(word-break: "normal")`（默认）= 글자 단위：任意两个韩文音节 / 汉字之间可断；`"keep-all"` = 어절 단위：只在空格与标点处断 | klreq 7.1.1、CSS Text 3 §5.2 |
| 禁则 | 行首禁则：闭括号（cl2）、连字符（cl5）、`？！`（cl6）、中点（cl7）、句读点（cl8–9）、叠字符（cl11）、长音符（cl12）；行尾禁则：开括号（cl1）。UAX #14 默认已覆盖大部分，内核补上破折号、中点、叠字符 | klreq 7.1.2 / 7.1.3 |
| 标点附着 | 闭括号 / 后置符号 / 不可分符号 / 斜杠之后、开括号之前，不与相邻的韩文或汉字拆开：`표(일반석)는`、`“안녕하세요”라고`、`『토지』를`、`50%가`、`글쎄…라고`、`서울/부산행`；宽逗号 / 句号 / 冒号 / 分号之后仍可断 | CSS WG #14627 |
| 标点字框 | 全角标点保持 1em 字框（`grid_locked`），不做断行与两端对齐的压缩；开括号字面在字框下端、闭括号在上端、句读点在上端（由字体 `vert` 字形与内核的位置校正共同保证） | klreq 4.1.2 |
| 符号替代 | 竖排用 `、`(U+3001) `。`(U+3002) 与 `「」『』`，横排用 `,` `.` 与 `‘’“”`。在整形前替换，替换后的字符因此走字体的 `vert`；文本层仍保留原字符（复制粘贴得到原文） | klreq 6.1.2 / 6.1.3 |
| 字间对齐 | 行调整时不在开 / 闭括号、句读点、中点、`？！`、连字符、全角空格前后加宽，也不在破折号 / 省略号连用、数字之间、数字与前后缀符号之间加宽 | klreq 7.2.2、7.1.4 |
| 基字与上下标 | 基字与上 / 下标之间不断行、不加宽；上下标 run 内部（脚注编号串）也不加宽 | klreq 7.1.4、7.2.2 |

适用范围：韩语专属规则（禁则、标点附着、1em 字框、符号替代、字间对齐）只在**竖排**下
生效；横排韩语只有显式设置 `word-break: "keep-all"` 时才应用断行规则（保持「横排路径
零行为变化」）。`keep-all` 对所有语言都抑制字形单元之间的隐式断点（CSS 语义），
不影响 `text(hyphenate:)`。

限制：

- 符号替代只作用于跟在韩文 / 汉字 / 标点之后的句读点与引号；拉丁短语内部的 `,` `.`
  与撇号（`don’t`）保持原样；小数点与千分位（`3.14`、`1,234`）不替换；侧排（旋转）
  run 内的半角 `,` `.` 不替换。

## 10. 竖排度量层

竖排需要自己的度量：字形沿行的前进量，以及字形原点沿行与跨行的位置。字体在 `vmtx`
（前进高度与顶边距）与 `VORG`（CFF 字体的竖排原点）里提供它们。CSS Writing Modes 3
要求「字体缺竖排度量时必须合成」，并明确**不规定**合成启发式——2012 年 CSS WG 的讨论
（Koji Ishii / fantasai / Ambrose Li）结论是由实现自定。

`inline/vmetrics.rs` 是回答「这个字形的竖排度量是什么」的唯一入口：

| 来源 | 行为 |
|---|---|
| 字体有 `vmtx` 且前进量 > 0 | 用字体自己的度量：自上而下整形时取 rustybuzz 的竖排位置，否则取 `vmtx` 前进量 + `VORG` / 字形上沿推出的竖排原点 |
| 字体没有 `vmtx`，或前进量为 0 且不是组合符号 | 合成 1em 字框：前进量 1em，原点在表意字框上沿（字体的 typo ascender / descender 恰好跨 1em 时取字体值，否则取惯例的 0.88em），跨行方向按水平前进量的一半居中 |

合成帧对**任何文字的正立字形**都是 1em：CJK 字体的 `vmtx` 给的正是这个值，这样在没有
竖排度量的拉丁字体里单独正立的字母也恰好占一格，混排时字格不被撑破（此前回退到
「字体行高」，会把这一格拉长）。组合符号（UAX #14 类别 `CM`）允许前进量为 0——它叠在
基字上，不合成。

## 5. 测试

```bash
cargo test --release -p typst-tests --test tests -- -p tests/suite/layout/inline/vertical.typ
cargo test --release -p typst-tests --test tests -- --no-report     # 全量回归
```

全量 3979 项集成测试通过（横排路径零行为变化）；竖排测试 59 项（基础、标点、
跨回退边界的连续标点、侧排、页级分栏、`columns()`、`columns()` 分隔线、行内盒、
装饰线、基线位移、竖排字形回退、竖排 Presentation Form、韩文、NFD 韩文、单字符、
越南语、`dir` 竖向报错、逻辑属性、横竖混排两个方向、表格转置、页面逻辑尺寸、
`vertical-lr` 的基础 / 侧排 / 装饰线 / 横竖混排、契丹小字断行、禁则推入与悬挂、縦中横、
韩语的符号替代 / 断行 / `keep-all` / 1em 字框 / 字间对齐 / 基字与上下标、横排韩语不变、
无竖排度量字体合成 1em 字框、合并段的装饰线、竖排下的 RTL 文字）。

## 6. 与上游同步

补丁集中在一个新文件加若干挂钩，冲突面小。建议每周：

```bash
git fetch upstream
git rebase upstream/main feat/vertical-min   # 或 merge
cargo build --release -p typst-cli
cargo test --release -p typst-tests --test tests -- --no-report
```
