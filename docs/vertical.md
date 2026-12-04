# 竖排（vertical writing mode）内核说明

本分支在 typst 0.15.1（`695ff9b`）上实现最小的竖排（縦組み / 直排）支持：
行自上而下、列自右向左，字形正立并使用字体的竖排字形（OpenType `vert`）。

```typst
#set text(dir: ttb)   // 竖排；ttb 之外的竖向方向（btt）会报错
```

## 1. 语义

| 事项 | 行为 |
|---|---|
| 行方向 | 行内自上而下（inline 轴 = 页面 y），换行后列向右→左推进（block 轴 = 页面 −x） |
| 字形 | CJK 字符正立，走字体的 `vert` 竖排字形；标点、括号、长音符、小書き仮名由字体负责 |
| 拉丁/数字 | 连续 2 个及以上字符按词侧排（顺时针转 90°）；单个字符与全角字母正立 |
| 行内盒 / 块级元素 | 按横排排好后整体顺时针转 90°（图表、表格、公式在竖排里的惯用处理），并居中于列轴 |
| 断行 / 禁则 / 两端对齐 / 标点挤压 | 完全复用横排流水线（UAX #14 + typst 的 CJK 规则） |
| 页面 | `binding` 默认 `right`（右綴じ）；`margin: (inside:, outside:)` 奇偶页镜像 |
| 页眉 / 页脚 / 页码 | 横排，位于天头 / 地脚 |
| 页级分栏 | `page(columns: n)` 支持：栏沿 block 轴堆叠，首栏在右 |
| `columns()` 元素 | 支持：段沿 block 轴堆叠，首段在右；`separator` 沿线方向；`balanced` 可用 |
| 行内装饰 | `underline` 在列的**右**侧、`overline` 在列的**左**侧、`strike` 穿过列轴；按行的 em 盒定位，可跨列断开；`evade` 不生效（线连续） |
| 基线位移 | `#super` / `#sub`、`text(baseline:)` 对正立字也生效：正位移往页面左，负位移往页面右 |
| 竖排字形回退 | 字体缺 `vert` 时，UCD `VerticalOrientation = R`/`Tr` 的字符（括号、破折号、省略号、长音符等）自动旋转 90°；全角冒号 / 分号只在日文（JIS）下才旋转，中文与韩文保持直立居中 |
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

## 3. 改动清单

| 文件 | 改动 |
|---|---|
| `crates/typst-library/src/text/mod.rs` | `TextDir` 放开 `ttb`（`btt` 报错） |
| `crates/typst-layout/src/inline/vertical.rs`（新） | 朝向判定、竖排度量、竖排成帧、装饰线、基线位移、竖排字形回退判定 |
| `crates/typst-layout/src/inline/shaping.rs` | `ShapedText` 加 `sideways` 字段与 `is_vertical()`；按朝向切分 run；自上而下整形；缺 `vert` 时把需要旋转的字符改判为侧排 |
| `crates/typst-layout/src/inline/deco.rs` | 新增 `decorate_vertical`：按行的 em 盒画装饰线（underline 右 / overline 左 / strike 穿轴） |
| `crates/typst-layout/src/inline/mod.rs` | `Config.vertical` |
| `crates/typst-layout/src/inline/line.rs` | 行内盒在竖排下居中于列轴；行首不再把竖排原点偏移当作 CJK–拉丁间距 |
| `crates/typst-layout/src/flow/mod.rs` | `Config.vertical`；`ColumnConfig` 增加 `extent`（竖排下段沿 block 轴切分） |
| `crates/typst-layout/src/flow/compose.rs` | 新增 `page_contents_vertical`：竖排的段組み（段沿 block 轴堆叠 + 段间分隔线） |
| `crates/typst-layout/src/pages/run.rs` | 区域转置 + `rotate_cw`；页眉页脚强制横排；页级分栏 `layout_vertical_columns` |
| `crates/typst-html/src/document.rs` | 竖排下拒绝 HTML 导出 |
| `tests/suite/layout/inline/vertical.typ`（新） | 15 个竖排测试 |
| `tests/src/run.rs` | 测试框架：Windows 无符号链接权限时退化为复制（与竖排无关，可单独上游） |
| `tools/vo-intersect.py` | 由 UCD `VerticalOrientation.txt` 生成 `is_rotated_upright` 的字符表 |

整形细节：

- `rustybuzz` 以 `Direction::TopToBottom` 整形，自动启用 `vert`；
  字体有 `vmtx` 时用其竖排前进量与竖排原点，没有时回退到「1em 虚拟字身 +
  0.88em 原点」。
- `shape_range` 在竖排下额外按「朝向」切分 run（正立 / 侧排），侧排 run 仍按
  横向整形，保证拉丁词内的字距正确。
- 标点挤压沿用 typst 的 CLReq 规则（连续约物、行首行末约物），不做 JIS 专属处理。

## 4. 限制

- 竖排内的 RTL 文本（阿拉伯文、希伯来文）不做双向重排，按逻辑顺序自上而下排列。
- 装饰线的 `evade`（避开字形墨迹）在竖排下不生效，线总是连续的。
- 脚注、浮动体、页边行号沿 block 轴放置（页面的左缘 / 右缘），未做竖排专用版式。
- 块的 `width` / `height`、对齐的 `x` / `y` 在转置空间里解释：
  `width` 是行内方向（沿行），`height` 是 block 方向（列厚）。
- 标点位置（、。的「右下 / 右上」与小書き仮名的位置）仍完全交给字体的 `vert` 字形；
  字体只缺 `vert` 时会自动旋转 R/Tr 字符，但**不会**自动把 、。挪到竖排位置，
  台湾式「点号居中」需要字体本身提供相应字形或由宏包校正。
- 縦中横、ルビ、割注不在内核里，由宏包用 `rotate` / `stack` / `box` 组合实现。

## 5. 测试

```bash
cargo test --release -p typst-tests --test tests -- -p tests/suite/layout/inline/vertical.typ
cargo test --release -p typst-tests --test tests -- --no-report     # 全量回归
```

上游 3909 项集成测试在开启竖排补丁后全部通过（横排路径零行为变化）；
竖排测试现有 15 项（基础、标点、侧排、页级分栏、`columns()`、`columns()` 分隔线、
行内盒、装饰线、基线位移、竖排字形回退、韩文、NFD 韩文、单字符、越南语、`btt` 报错），
全量 3913 项通过。

## 6. 与上游同步

补丁集中在一个新文件加若干挂钩，冲突面小。建议每周：

```bash
git fetch upstream
git rebase upstream/main feat/vertical-min   # 或 merge
cargo build --release -p typst-cli
cargo test --release -p typst-tests --test tests -- --no-report
```
