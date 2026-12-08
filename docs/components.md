# 组件对照表

团队原 React 组件库 → riff-ui 的复现进度。

底座取值：
- `base`：基于 gpui-base 的行为，自己写样式和结构（默认）。
- `component`：包装 gpui-component。
- `自研`：两者都不用。

| 原库组件 | riff-ui 模块 | 底座 | 状态 | 备注 |
| -------- | ------------ | ---- | ---- | ---- |
| `styles/tokens.css` | `theme` | 自研 | 完成 | 对齐 2026-11-20 15:11 版的 39 个 token；`--riff-font-mono` / `--riff-mono` 已通过 `RiffTheme::font_mono` 对齐并与 gpui-component 的 `Theme`（含 `mono_font_family`）同步 |
| `button` | `button` | base | 完成 | 行为用 gpui-base `Button`，外观全部自绘（按下缩到 97% 需要整体缩放，GPUI 的 div 做不到）。已与原库逐格对齐（见下）。模糊淡入用多层高斯采样近似；文字超宽时 `…` 省略并悬停用 `riff_ui::tooltip::Tooltip` 显示全文 |
| `icon-button` | `icon_button` | base | 完成 | 普通按钮用 gpui-base `Button`，设 `pressed` 时切为 gpui-base `Toggle`（提供 `aria-pressed`）；外观自绘（含 `:active` 95% 缩放、`reduce_motion` 下跳过缩放）。已与原库 35 格（亮/暗 Stacked 与 Overlay）逐格对齐。悬停/聚焦提示已切换为自研 `riff_ui::tooltip::Tooltip` |
| `badge` | `badge` | 自研 | 完成 | 六色调胶囊标签（`neutral` / `info` / `success` / `warning` / `danger` / `purple`），支持 `sm`/`md`、`dot`、`live`（1.8s 脉冲光环，支持冻结帧与 `reduce_motion`）、`icon`、等宽数字 `count`（`max+` 上限与千分位分组）及空值不渲染。已与原库 47 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `kbd` | `kbd` | 自研 | 完成 | 快捷键按键帽（单键与组合键），支持 `sm`/`md`、`mac`/`other` 平台映射（`mod` 在 Mac 为 `⌘`、其余为 `Ctrl`）及 1px 立体底边（`inset -1px`），屏幕阅读器自动拼读完整键名。已与原库 56 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `separator` | `separator` | 自研 | 完成 | 水平/垂直 1px 分隔线，支持居中标签（`12.5px`/`18px` 行高、`12px` 间距与最小线宽、80% 最大宽度折行）、`vertical` 默认 18px 居中及自定义长度、`decorative` 控制 `role="separator"` 语义及方向/名称。已与原库 14 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `spinner` | `spinner` | 自研 | 完成 | 加载旋转指示器（16×16 viewBox，20% 背景环 + 90° 圆角弧），默认 14px、继承 `currentColor`、750ms 线性旋转（`reduce_motion` 下减速为 2.4s 保持旋转），支持自定义速度、`freeze_motion_at` 冻结帧与仅在设 `label` 时暴露 `role="status"`。已与原库 19 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `skeleton` | `skeleton` | 自研 | 完成 | `Skeleton` 占位条（默认 `100%`×`12px`、受 `max-width: 100%` 限制、`circle` 50% 圆角、`line`/`line_height` 行高垂直居中、全局同步 1.6s 扫光渐变且 `reduce_motion` 下停止）与 `Loading` 容器（`role="status"` + `aria-busy` + `150ms` 延迟防闪烁淡入）。已与原库 12 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `avatar` | `avatar` | 自研 | 完成 | `Avatar`（`20/24/32/40`、`circle`/`square`、8 色确定性背景与 `seed`、首字母 `unicode-segmentation` 分词与后缀跳过、匿名轮廓、图片懒加载与 180ms 淡入、角标 `online`/`away`/`busy` 状态点、Agent 对称 3×3 像素徽记及 1.2s 对角波浪闪烁与 `reduce_motion` 停止）与 `AvatarGroup`（1/4 重叠、`+N`/`99+` 溢出徽章与背景镂空环）。已与原库 60 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `card` | `card` | base | 完成 | `Card` / `CardHeader` / `CardContent` / `CardFooter`（浅灰外托盘 `radius_lg+4px` + 内白卡 `radius_lg`、`--riff-shadow-card` 阴影及 160ms hover 抬升、`selected` 选中态、`interactive` 全卡点击与 `pressed` 切换、内部按钮 `block_mouse_except_scroll` 独立响应、语义角色 `Section`/`Article`/`ListItem` 及外圈 2px 焦点环）。同时查清并修复了 `--riff-shadow-card` 底边偏深问题（`paint::drop_shadows` 用抗锯齿路径画 `0.5px` 实心环，避免 GPUI `cover_bounds` 在 1× 下外扩成 1px）。已与原库 14 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `gradient-text` | `gradient_text` | 自研 | 完成 | `GradientText`（继承父级字体/字号/字重/行高/墨色、`100deg` 线性底色与 3 个按关键帧 `ease-in-out` 漂移的 `closest-side` 径向色斑、`swash` 光栅化字形遮罩 + BGRA `RenderImage` 实现 `background-clip: text`、首现 1100ms 从左向右扫入揭示、`reduce_motion` 静止展示、自定义 1–4 色与 `speed`、语义角色 `Span`/`H1`/`H2`/`P`）。已与原库 12 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `tooltip` | `tooltip` | 自研 | 完成 | `Tooltip`（亮/暗反色气泡、自定义双层阴影 + 暗色 1px 外环、`12.5px/18px` 自动换行最大宽度 `240px`、`shortcut` 快捷键帽、四方向与 `start`/`center`/`end` 对齐及自动翻转/视口边缘 `8px` 夹紧、500ms 首次悬停延迟 / 300ms 邻居免延迟无缝切换 / 120ms 移出宽限可停留在气泡上、Tab 键盘聚焦立即打开而点击聚焦不触发、Esc 捕获先关自身不穿透外层、160ms `ease` 渐显与 3px 方向漂移、`reduce_motion` 跳过动效、受控 `open` 与 `on_open_change`）。同时完成共享定位层 `overlay`、替换 `icon_button` 临时 tooltip，以及 `button` 截断省略与悬停全文提示。已与原库 22 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `popover` | `popover` | 自研 | 完成 | `Popover`（`--riff-overlay` 表面、圆角 `16px`、`--riff-shadow-popover`、默认 `padding 16px` / `max_width 360px`、`title`/`description`/`width`/`unstyled`、`side`/`align`/`offset` 视口翻转与边缘夹紧、点击外部/`Escape` 关闭并将焦点交还触发器、`220ms` 渐显与 `4px` 方向漂移；GPUI 侧无 `scale(0.96→1)` 缩放动效及移动端 coarse 命中放大）。已与原库 19 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `hover-card` | `hover_card` | 自研 | 完成 | `HoverCard`（`--riff-overlay` 表面、圆角 `16px`、`--riff-shadow-popover`、默认 `padding 16px` / `max_width 320px`、`side` 默认 `bottom` / `align` 默认 `start` / `offset 8px` / `open_delay 600ms` / `close_delay 300ms`、单窗口仅激活一张、`window.last_input_was_touch()` 触摸不打开、触发器到卡片对角线凸包走廊与 `4px` 容差保持打开、键盘 `:focus-visible` 延迟打开与 `Tab` 顺畅进入卡片内链接、`Escape` 关闭且焦点在内时交还触发器、`200ms` 淡入+`4px` 漂移；GPUI 侧无 `scale(0.97→1)` 缩放动效及移动端 coarse 命中字号调整）。已与原库 13 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `dropdown-menu` | `dropdown_menu` | 自研 | 完成 | `DropdownMenu`（复用内部共享 `menu` 引擎；`--riff-overlay` 表面、圆角 `14px`、`--riff-shadow-popover`、默认宽 `180px..320px` 及长文案省略号截断、图标/品牌 `logo`/次行描述/快捷键/单选与多选对勾及其 `280ms` 描边绘入动效、`180ms` 行间顺滑滑动底亮、危险项、`divider`、`disabled` 跳过、标题/自定义页眉/空态、键盘 `↓`/`↑`/`Home`/`End`/`A–Z` 700ms 前置搜索/`→`/`←` 级联子菜单/`keep_open`/`Esc`/`Tab` 关闭还焦与点击外部关闭；GPUI 侧无面板 `scale(0.96→1)` 缩放及移动端 `40px` 行高调整）。已与原库 12 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `context-menu` | `context_menu` | 自研 | 完成 | `ContextMenu`（与 `DropdownMenu` 共用 `menu` 引擎；在目标区域任意位置右键锚定指针点弹出、支持静态 `items` 与按点动态生成 `items_for_point`、`Shift+F10` / `ContextMenu` 键从焦点锚点打开并聚焦首项、`disabled` 或空菜单时不拦截右键、重新右键刷新坐标、点击外部关闭、选后或 `Esc`/`Tab` 关闭还焦、图标/描述/快捷键/单多选对勾/危险项/级联子菜单/滑动底亮齐全；GPUI 桌面环境未内置触摸 500ms 长按触发，且无面板 `scale(0.96→1)` 缩放）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `dialog` | `dialog` | 自研 | 完成 | `Dialog` 与 `AlertDialog`（灰外托盘 `radius_lg+4px` + 内白卡 `radius_lg`、`sm 400 / md 480 / lg 720` 与自定义 `width`、固定头尾与可滚动内容区、关闭按钮带 `Tooltip`、点击遮罩与 `Esc` 经由 `OverlayStack` 按最顶层顺序关闭并交还触发器焦点、`Tab`/`Shift+Tab` 模态焦点循环、初始焦点优先正文→页脚→面板、`AlertDialog` 默认焦点落在安全的 `Cancel` 并拒绝遮罩关闭、`busy` 下禁止 `Esc`/`Cancel`/遮罩关闭、支持 `contained` 局部舞台、窄容器 `≤520px` 自动切为贴底抽屉且 `AlertDialog` 按钮等分撑满；GPUI 侧无面板 `scale(0.97→1)` 缩放，滚动边缘 1px 遮盖渐隐由标准滚动裁剪替代）。已与原库 8 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `command-menu` | `command_menu` | base | 完成 | `CommandMenu`（搜索框基于 gpui-base `InputState`/`Input`，其余界面与行为自研；灰外托盘 `radius_lg+4px` + 内白卡 `radius_lg` + `--riff-shadow-popover`、默认 `Suggestions`（5 项自带矢量绘制的品牌 Logo 与动态 `Ctrl/⌘+1..5`）/`Share`/`General`/`Go to` 四组、`320ms` 列表高度过渡与 `220ms` 跨行顺滑底亮胶囊、不区分大小写/重音筛选并动态置顶 `Ask assistant about “…”` 与 `<mark>` 蓝底命中高亮、`↑`/`↓` 循环与自动滚入视野、`Tab`/`Shift+Tab` 跨组跳转、`Enter` 执行（含 600ms 轻按回弹与 1800ms 页脚绿色对勾播报）、`Esc` 先清输入再关闭、窗口级 `Ctrl/⌘+K` 聚焦全选、窄容器 `≤480px` 隐藏副标题/快捷键/页脚提示并切为 44px 行高）。已与原库 6 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `text-field` | `text_field` | base | 完成 | `TextField`（编辑引擎基于 gpui-base `InputState`/`Input`，容器框、外圈 1px 描边/阴影、头部/页脚与操作按钮自研；`sm 32 / md 36 / lg 40px` 三尺寸与 `13 / 13.5 / 14px` 字号、`label` 点击聚焦与 `Optional` 标签、`-6px` 文本前后缀与 `16px` 图标前后缀、窄容器下保留至少 `6em` 输入区并将超长前缀从开头省略为 `…/workspaces/`、内嵌清除（`×` 排除在 Tab 外 + `Esc` 清空且保焦）、密码显隐切换（暴露 `aria-pressed`、`•` 掩码）、复制按钮（写入剪贴板后切为 `1.6s` 绿色带 `320ms` 自绘对勾）、`maxLength` + 等宽数字 `counter`（支持预填超长可删减不可再增与超限红字）、`invalid` / `error` 红框浅红底与错误替代 `hint`、`disabled` 精确 `0.55` 整组透明度；GPUI 侧无短时模糊滤镜与浏览器触屏 `@media (pointer: coarse)` 放大）。已与原库 31 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `text-area` | `text_area` | base | 完成 | `TextArea`（多行编辑基于 gpui-base `TextareaState`/`Textarea`，复用共享 `field` 外框/头尾槽位；按行高自动撑高（`min_rows..=max_rows`，超出内部滚动）、右上角展开切换按钮（`expanded_rows` + `300ms` 平滑高度过渡）、`Cmd/Ctrl+Enter` 提交快捷键、`maxLength` UTF-16 截断与千分位等宽数字计数、等宽字体模式、`invalid`/`error`/`readOnly`/`disabled` 状态；GPUI 侧无短时模糊滤镜及移动端触屏字号放大）。已与原库 18 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `form-field` | `form_field` | 自研 | 完成 | `FormField`（复用共享 `field` 头部与页脚槽位；统一标签、`*` 必填标记、`Optional` 副标签、`hint` / `error` 互换、右对齐等宽计数及 `0.55` 禁用整组透明，可包裹任意表单控件）。已与原库 10 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `checkbox` | `checkbox` | base | 完成 | `Checkbox`（基于 gpui-base `Checkbox`；`16×16` 圆角复选框、路径绘制对勾与中间扩展半选短横、`active` 90% 缩放、`Card` 整行可点卡片变体、副标题描述、禁用透明度及错误提示；GPUI 侧无短时模糊滤镜及触屏 20px 放大）。已与原库 16 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `switch` | `switch` | base | 完成 | `Switch`（基于 gpui-base `Switch`；`md 32×20` / `sm 26×16` 胶囊轨道、`Start`/`End` 标签布局、拇指滑行与按下拉伸形变、键盘焦点环、暗色选中黑芯与禁用态；GPUI 侧无触屏 40×24 放大）。已与原库 16 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `segmented-control` | `segmented_control` | 自研 | 完成 | `SegmentedControl`（`Tray` 滑块托盘与 `Underline` 底线标签两种变体、`sm`/`md`/`lg` 三尺寸、首尾差速拉伸滑块、按住指针横向拖拽选段、箭头/`Home`/`End` 焦点与选中联动、图标/等宽计数胶囊/`Save 20%` 浅蓝徽章、`Semibold` 隐形占位防切换抖动、`full_width` 等宽分列及单项/整组禁用；GPUI 侧无横向溢出渐隐蒙版与触屏增高）。已与原库 13 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `toggle-group` | `toggle_group` | base | 完成 | `ToggleGroup`（基于 gpui-base `ToggleGroup` 水平工具栏；`Single`/`Multiple` 模式、`Tray`/`Buttons` 双变体、`sm`/`md`/`lg` 三尺寸、图标按钮自附 `Tooltip`、86%→100% 选中浮层缩放、`96%` 按压微缩、箭头/`Home`/`End` 焦点漫游与单项/整组禁用）。已与原库 10 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `select` | `select` | base | 完成 | `Select`（基于 gpui-base `Select`；复用共享 `field` 外框、头尾标签与禁用透明度；`sm 32 / md 36 / lg 40px` 三尺寸、图标/placeholder/悬停/键盘焦点环/错误提示/禁用态、弹出卡片 `--riff-overlay` 14px 圆角与行间滑动底亮、可选项图标与描述及自绘对勾、A–Z 前置键入匹配、`inline` 舞台模式；GPUI 侧无面板打开弹性缩放及触屏 44px 行高放大）。已与原库 11 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `combobox` | `combobox` | base | 完成 | `Combobox`（搜索框与弹出协调基于 gpui-base `InputState`/`Combobox`；支持 `multiple` 与单选 `multiple=false` 芯片展示、`max_visible_tags` 溢出 `+ N` 芯片与退格二次确认删除、首字母圆形头像与网络图片头像、颜色点/分组标题/次行说明/命中 `<mark>` 蓝底高亮、`creatable` 新建项、`180ms/220ms` 跨行顺滑底亮胶囊与页脚键盘提示及窄容器 `≤380px` 隐藏键位；GPUI 侧芯片进出场未做列宽折叠动画，静态展开预览通过 `inline` 承载）。已与原库 6 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `number-input` | `number_input` | base | 完成 | `NumberInput`（编辑框基于 gpui-base `InputState`；`sm 32 / md 36 / lg 40px`、千分位/小数位/百分比格式化、自定义前置文本/图标与紧随数字的 `unit` 后缀、`-` / `+` 步进按钮含长按连发与边界自动禁用、`↑`/`↓`/`PageUp`/`PageDown`/`Home`/`End` 快捷键、`readonly`/`disabled`/`error` 红框状态；GPUI 侧步进无模糊竖向滚动过渡）。已与原库 14 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `otp-input` | `otp_input` | base | 完成 | `OtpInput`（支持 `4..24` 格、数字/字母模式、`Middle` / `Every(n)` 短横分隔符、`Start`/`Center` 对齐、`≤360px` 自动收窄间距为 `6px` 格距与 `8px` 分隔符、跨格顺滑焦点环与闪烁光标、粘贴整串回填、箭头/`Home`/`End`/`Backspace` 编辑、`verifying` 交错微光扫过、`error` 红框与底部告警行、`success` 居中绿色对勾胶囊及倒计时/重新发送按钮）。已与原库 11 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `tag-input` | `tag_input` | base | 完成 | `TagInput`（文本编辑基于 gpui-base `InputState`；逗号/分号/换行/可选空格拆分、粘贴多标签展开与去重闪烁、最大上限计数与满额禁用、头像首字母圆徽、退格二段确认删除、`←`/`→` 芯片焦点漫游、禁用态隐藏 `×` 按钮且 `0.55` 整体透明度；GPUI 侧无标签增删模糊入场及错误抖动物理曲线外全数对齐）。已与原库 9 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `rating` | `rating` | 自研 | 完成 | `Rating`（支持 `Stars` 五角星与 `Thumbs` 赞/踩双变体；`sm`/`md`/`lg` 三尺寸、半星精确只读渲染、悬停高亮与按下缩放、多星联动波浪弹出、可再次点击清除与不可清模式、`allow_half`/自定义最大星数、`Arrow`/`Home`/`End` 键盘单选组漫游与聚焦环）。已与原库 14 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `date-picker` | `date_picker` | 自研 | 完成 | `DatePicker`（共享 `civil` 纯公历数学与 `field` 触发器外框；`sm 32 / md 36 / lg 40px`、周几短日期 `Thu, Nov 12, 2026` 格式化、`6×7` 固定六周月历卡片、`today` 圆点、`min`/`max` 与逐日禁用、自定义 `week_starts_on`、方向键/`PageUp`/`PageDown`/`Home`/`End`/`Escape` 网格漫游与 `inline` 舞台模式）。已与原库 10 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `date-range-picker` | `date_range_picker` | 自研 | 完成 | `DateRangePicker`（主起止与 `vs.` 对比双行触发器、8 项默认分析预设及滑动高亮、双月并排视图含连续选区蓝带与对比期描边、`Off` / `Previous period` / `Previous year` 分段开关、`Cancel`/`Apply` 草稿确认与 `≤600px` 单月横排紧凑布局）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `time-picker` | `time_picker` | base | 完成 | `TimePicker`（编辑框基于 gpui-base `InputState`/`Input`，复用 `field` 外框与标签；弹性时间解析 `930` / `9:30 pm` / `21.30`、12h/24h 切换、悬停切换按钮高亮、`min`/`max` 与 `step` 步长选项表、跨行滑动高亮与自绘对勾）。已与原库 10 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `color-picker` | `color_picker` | base | 完成 | `ColorPicker` 与 `ColorPickerPanel`（hex/`rgb()` 输入基于 gpui-base `InputState`/`Input`；棋盘格透明预览触发器、`sm`/`md`/`bare`/`alpha`、SV 饱和亮度面、彩虹色相条、Alpha 透明条、可拖拽交互滑块、命名预设圆环高亮及 `inline` 浮层）。已与原库 9 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `dropzone` | `dropzone` | 自研 | 完成 | `Dropzone`（浅灰外托盘与虚线拖放区、三页扇形文档堆叠图形、拖拽激活计数、6 类彩色扩展名徽章、确定进度条与剩余时间估算、校验与上传失败错误行及 `Retry`/`Remove`/`Clear` 页脚与 `autoplay` 演示）。已与原库 6 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `filter-menu` | `filter_menu` | 自研 | 完成 | `FilterMenu`（外托盘卡片、顶部可移除已选标签与 `Clear all`、可折叠复选框分组与 `chip_prefix`/各组计数、`↑`/`↓`/`←`/`→`/`Home`/`End`/`Enter`/`Space` 焦点漫游与底部键盘键帽提示条）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `stepper-form` | `stepper_form` | 自研 | 完成 | `StepperForm`（多步向导外托盘、顶部带状态编号/对勾步骤条、前缀输入框 / Email 标签芯片 / 蓝圈选中方案卡 / 可回跳 `Edit` 审阅清单 / 提交中与 `StepperSuccess` 完了页；GPUI 侧静态对比含字段校验与标签回显，自由交互演示支持步骤跳转与方案选择）。已与原库 6 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `empty-state` | `empty_state` | 自研 | 完成 | `EmptyState`（浅灰虚线圆角框或 `bare` 无框、默认空盒图形 / 自定义图标 / `no_icon`、标题、`-0.01em` 追踪说明文案、`tall` 增高及单/多操作按钮；GPUI 无 CSS `text-wrap: balance`，多行说明按自然行宽折行）。已与原库 5 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `breadcrumb` | `breadcrumb` | 自研 | 完成 | `Breadcrumb`（可点击路径项与末项当前态、图标、`/` 与 `>` 两种分隔符、`max_items` 自动折叠中间层级为 `…` 按钮并弹出下拉菜单、超宽单段截断与 `Tooltip` 全文、悬停态与焦点环）。已与原库 9 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `pagination` | `pagination` | base | 完成 | `Pagination`（基于 gpui-base `Pagination` / `PaginationState`；`sm 28 / md 32px` 两尺寸、`compact` 紧凑页码文本、`boundary_count` / `sibling_count` 省略窗口、`show_edges` 首尾页按钮、等宽数字与按 `'0'` 测量的页码按钮最小宽度、`Arrow`/`Home`/`End` 导航及禁用/当前态）。已与原库 9 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `code-block` | `code_block` | 自研 | 完成 | `CodeBlock`（灰外托盘 + 内白卡、头部语言徽标与文件名及复制按钮（写入剪贴板并切换为绿色对勾）、零依赖词法高亮覆盖 JS/TS、JSON、Bash、Python 含跨行注释、可选行号与高亮行蓝条、超宽横向滚动及 `max_height` 纵向滚动；同步补齐 `RiffTheme::font_mono`）。已与原库 7 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `scroll-area` | `scroll_area` | 自研 | 完成 | `ScrollArea`（纵向/横向/双向滚动容器、`Always` / `Hover` / `Scroll` 三种自绘浮层滚动条显现模式、指针拖拽拇指直跳及轨道点击、`fade` 边缘渐隐遮罩）。已与原库 5 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `resizable` | `resizable` | 自研 | 完成 | `ResizablePanelGroup` / `ResizablePanel` / `ResizableHandle`（水平/垂直多面板百分比分配、完整移植原库 `shift()` 联动压缩算法、`min_size`/`max_size` 与 `collapsible`/`collapsed_size` 折叠阈值、可拖拽分割条与中间胶囊握把、键盘方向键/`Home`/`End` 调节与双击重置）。已与原库 6 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `progress-tracker` | `progress_tracker` | base | 完成 | `ProgressTracker`（进度条基于 gpui-base `Progress`；入职清单卡片、顶部计数与进度条、圆形对勾与完成项删除线动画、右侧可选图标、`auto_play` 演示步进及点击/键盘切换）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `notification-stack` | `notification_stack` | 自研 | 完成 | `NotificationStack`（叠放通知卡片栈、后排卡片露底与层级缩放/透明度、`Orbit` / `Grid` / `Rays` 三种径向渐隐背景几何纹理、操作按钮与单条/全部关闭流程）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `profile-menu` | `profile_menu` | base | 完成 | `ProfileMenu`（安装进度条基于 gpui-base `Progress`；浅灰外托盘 + 内白卡、默认蓝色人物头像 / 圆形图片头像、5 枚 `1.5px` 描边内置菜单图标与自定义 SVG、红色胶囊徽章、`↑`/`↓`/`Home`/`End`/`Enter`/`Space` 键盘导航及底部 `Profile setup` 进度条与 `Next:` 快捷按钮）。已与原库 6 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `tree-view` | `tree_view` | 自研 | 完成 | `TreeView`（32px 行高、每层 `18px` 缩进且上限 45% 宽、旋转 90° 箭头仅折叠不改选中而行点击兼顾选中与展开、开合双态图标与右对齐等宽 `meta`、随选中直接子项变深的 `1px` 缩进引导线、空分支占位与禁用态、完整 WAI-ARIA 键盘导航含 `*` 展开同级与 700ms 键入跳转）。已与原库 5 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `usage-meter` | `usage_meter` | base | 完成 | `UsageMeter`（额度条基于 gpui-base `Progress`；外托盘卡片、周期单选切换胶囊、`28px` `-0.02em` 等宽大数字与 `ok`/`warn`/`limit` 百分比徽点及光环、分段堆叠条带 `2px` 卡片色间隔与悬停联动浮层提示、图例列表、每日柱状迷你图含未来短桩、多列额度条含 `-45°` 斜纹无限轨道、`≤400px` 紧凑单列排版及随状态转实的底部按钮）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `data-table` | `data_table` | base | 完成 | `DataTable`（语义表结构基于 gpui-base `Table` 族、行内文本编辑基于 gpui-base `InputState`/`Input`；外托盘卡片、标题与 100 步撤销/重做按钮、`Title`/`Tag`（6 色调）/`Link`/`Number`（千分位与真减号 `−`）/`Text` 五类列、`asc`/`desc`/`none` 排序、半选/全选复选框与批量删除栏、拖拽与键盘单元格/区域选区、行内编辑与标签浮层选择器、TSV 复制/剪切/粘贴与底部单元格汇总；原库 `.ui-dt button { font: inherit }` 优先级在 16px 根字号页面下把 `Add row` 误覆写为 16px，GPUI 按声明值 `14px` 渲染）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `thinking-loader` | `thinking_loader` | 自研 | 完成 | `ThinkingLoader`（3×3 点阵循环思考动画，内置 `Classic`/`Wave`/`Pulse`/`Orbit`/`Snake`/`Spiral`/`Diagonal`/`Bounce` 八种预置波形及自定义帧序列、`sm 14 / md 18 / lg 24px`、自定义 `fps`/颜色/`label` 提示与微光文字、支持冻结帧与 `reduce_motion`）。已与原库 7 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `thinking-state` | `thinking_state` | 自研 | 完成 | `ThinkingState`（可折叠 AI 思考过程时间线，顶部实时计时与 `Thinking`/`Worked for Ns` 切换、左轴连接线与旋转地球搜索图标/脉冲点/蓝色完成对勾、来源芯片及 `+N more` / `Show less` 展开切换、逐步流式揭示与微光标题）。已与原库 5 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `writing-assistant` | `writing_assistant` | base | 完成 | `WritingAssistant`（多行输入基于 gpui-base `TextareaState`/`Textarea`；灰托盘+白卡、3 团三通道可分离盒式模糊 `RenderImage` 环境辉光、预设快捷建议芯片、用户/助手对话气泡与逐词流式回复、内置模拟语音听写与波形条、复制/重新生成与发送按钮；原库 `.ui-wa button { font: inherit }` 优先级覆写了 `.ui-wa__chip { font-size: 13px }`，GPUI 保留设计的 `13px`）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `message-actions` | `message_actions` | 自研 | 完成 | `MessageActions` 与 `MessageText`（消息工具条含 `Copy`→绿色对勾+`Copied` 反馈、`Regenerate`、`Good`/`Bad` 赞踩切换及展开原因胶囊、`Share`/`Edit`/`More` 扩展槽、`bare` 与卡片变体、紧凑/完整标签与禁用态）。已与原库 9 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `model-picker` | `model_picker` | 自研 | 完成 | `ModelPicker`（模型触发器含首字母/路由图标与推理开关指示灯、弹出面板列出模型名称/副标题/速度·质量·成本 5 格评分点阵、悬停实时预览页脚延迟与价格、`Extended thinking` 开关与 `Low`/`Medium`/`High` 档位分段、以及 `Web search` 开关和键盘提示）。已与原库 5 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `comments-panel` | `comments_panel` | base | 完成 | `CommentsPanel`（搜索过滤基于 gpui-base `InputState`/`Input`；外托盘卡片、类型/解决态筛选胶囊、`Newest`/`Oldest` 排序弹出菜单、引用片段/行内删改对比红绿高亮、相对时间、单条解决/重开与空态提示）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `comment-thread` | `comment_thread` | base | 完成 | `CommentThread` 与 `AssistantMark`（行内回复输入基于 gpui-base `InputState`/`Input`；对角三段渐变 `RenderImage` 助手徽记、多轮消息列表、可折叠助手操作状态与 1.25px 圆角 L 形树状明细分支、助手微光 `Thinking...` 占位行与 Enter 发送）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `cited-answer` | `cited_answer` | 自研 | 完成 | `CitedAnswer`（灰托盘+白卡、顶部重叠三色来源微标与阅读页数统计、正文逐段内联引用角标与悬停/展开蓝底联动高亮、可折叠引用预览面板含显式短语或自动共享词高亮及 `Open source`/`Copy quote`→绿色 `Copied` 反馈、底部来源芯片与汇总/操作栏）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `ai-answer` | `ai_answer` | 自研 | 完成 | `AiAnswer`（支持 `framed` 灰托盘白卡与无框内联双形态、3 列来源卡+`+N more` 计数砖与 `≤480px` 窄屏 2 列切换、内置 6 枚 16×16 品牌图标、3× 光栅化黏连云朵吉祥物 `RenderImage`+实时矢量眼球注视/眨眼动画、Markdown 段落/无序列表/粗体/`[1,3]` 合并引用芯片及悬停预览浮层、逐词流式输出与 `Stop`、Related 追问列表、复制/重新生成/赞踩与踩后展开原因胶囊）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `chat-composer` | `chat_composer` | base | 完成 | `ChatComposer`（多行输入基于 gpui-base `TextareaState`/`Textarea`；按容器宽度等比缩放 `u = min(width/1900, 0.27)`、灰托盘与圆角白卡、附件加号、权限审批三态 `Request approval`→挥手微光加载→橙底 `Unrestricted access` 护盾胶囊、模型切换弹出菜单含 Auto/Claude/ChatGPT 矢量图标、语音录制模式含 16 柱实时音量波形与灰字听写预览及放弃/确认按钮、底部 `Work in a folder` 与 `Connect apps` 弹出列表及 Gmail/Slack/ClickUp 矢量图标；GPUI 无 `Textarea` 负字距，字符宽度略宽于 CSS `letter-spacing: -0.4px`）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `shimmer-loader` | `shimmer_loader` | 自研 | 完成 | `Skeleton`（视口坐标同步 100° 线性扫光占位块，支持圆形、百分比/定宽、冻结帧与 `reduce_motion`）与 `ShimmerText`（3 层羽化遮罩扫光文字）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `number-ticker` | `number_ticker` | 自研 | 完成 | `NumberTicker` 与 `NumberFormat`（整数/千分位/货币/百分比与非有限数 `–` 回退，按右侧对齐位次驱动的滚轮数字列与四次方缓出动画，支持初始值与 `reduce_motion`）。已与原库 4 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `grid-background` | `grid_background` | 自研 | 完成 | `GridBackground` 与 `GridDirection`（1px 分段网格背景，按 CSS `radial-gradient(ellipse farthest-corner, #000 20%, transparent fade%)` 精确边缘渐隐、入场圆形揭示与无缝方向漂移，支持冻结帧与 `reduce_motion`）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `reaction-bar` | `reaction_bar` | 自研 | 完成 | `ReactionBar`（单胶囊四反应按钮 Like/Comment/Repost/Share、22×22 矢量描边与激活实心弹出动画、紧凑 `1.2K`/`15K`/`1M` 计数及 `≥1000` 悬停 `Tooltip`、按 `shape_line` 四舍五入匹配浏览器 `offsetWidth` 宽度）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `tips-panel` | `tips_panel` | 自研 | 完成 | `TipsPanel`、`Tip` 与 `TipTextPart`（灰托盘+可滚动白卡 `max-h: 420px`、按 560px/380px 自动 3/2/1 列网格、完成计数与已做对勾态、支持内联 `<Kbd>` 与主/次按钮及可选页脚关闭按钮）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `setup-guide` | `setup_guide` | 自研 | 完成 | `SetupGuide`（入职引导面板、头部可选 `Edit`/折叠/关闭操作、顶部进度条、可折叠分组与完成删除线、顺序解锁任务 `done`/`current`/`locked` 状态及整组完成后 420ms 自动展开下一未完成组；原库 `.ui-sgd button { font: inherit }` 优先级覆写了 `.ui-sgd__edit` 的 `14px`，GPUI 保留设计的 `14px`）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `decision-inbox` | `decision_inbox` | 自研 | 完成 | `DecisionInbox`（灰托盘+白卡、头部动态待办计数告警三角 / `All caught up` 绿色对勾、展开项详情与主/次决策按钮、确认后 1.1s 折叠并自动展开下一折叠项、全部处理后空态文案；原库 `.ui-di button { font: inherit }` 优先级把折叠标题覆写为 16px，GPUI 保留 `.ui-di__title` 声明的 `14px` Medium）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `smart-recommendation` | `smart_recommendation` | 自研 | 完成 | `SmartRecommendation`（灰托盘+可折叠白卡、星标与 `Alternative` 胶囊、0–3 档置信度信号柱与文字说明、`Alternatives` 弹出单选菜单与 `Recommended` 标签、一键 `Accept` 及 `Undo`；原库 `.ui-sr [data-level] > span[data-on]` 直接子代选择器漏选了 `.ui-sr__bars` 内的信号柱导致页脚柱始终呈灰色，GPUI 按设计着色 1/2/3 档信号柱）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `project-card` | `project_card` | 自研 | 完成 | `ProjectCard`（两行紧凑摘要卡片与展开清单、32×32 分段环形进度与中间计数、六色调内置状态图标与可展开单选状态条、成员叠放头像（最多 4 人 + `+N` 溢出）及悬停/固定人物筛选、行悬停联动加粗对应环段与动态页脚说明及操作按钮）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `email-draft` | `email_draft` | base | 完成 | `EmailDraft`（行内编辑基于 gpui-base `TextareaState`/`Textarea`；灰托盘顶部单号/状态芯片/等宽金额与账户、内白卡收件人下拉选择与姓名联动替换、附件移除/重新添加、带下划线外链正文与点击/铅笔行内编辑、多语气切换、`Discard`/`Send email`（900ms 发送态）折叠为带 `Undo` 的回执及底部 Agent/状态徽章；原库根 `.ui-ed` 漏写 `box-sizing: border-box` 导致外框实际宽 532px 且 `.ui-ed button { font: inherit }` 覆写按钮字号，GPUI 遵循 `max-width: 520px` 盒模型与各按钮声明字号）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `change-summary` | `change_summary` | 自研 | 完成 | `ChangeSummary`、`ChangeSummaryLine` 与 `ChangeSummaryDiff`（双列浅灰托盘卡片、等宽大数字 + 绿/红涨跌胶囊、多行明细及内嵌 Before→After 数值对比与可选小徽章、`≤440px` 窄屏自动切换单列堆叠）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `kpi-chart` | `kpi_chart` | 自研 | 完成 | `KpiChart` 与 `KpiSeries`（多系列折线图卡片、`-0.02em` 等宽主指标与涨跌色、3 档自动 `niceCeil` Y 轴与首/中/尾 X 轴、指针划过/点击与左右方向键逐日巡检、自动左右翻转浮层提示与零值/空态占位）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `compact-breakdown` | `compact_breakdown` | 自研 | 完成 | `CompactBreakdown` 与 `BreakdownItem`（紧凑多段进度条卡片、`-0.02em` 等宽总额、8px 圆角分段条与 2px 间隙、列表/图例点击或悬停联动高亮与淡化其余段、可选百分比显示）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `experiment-card` | `experiment_card` | 自研 | 完成 | `ExperimentCard`、`ExperimentOption` 与 `ExperimentSeries`（浅灰外托盘 + 可展开白卡、双色系列对比折线图与悬停/点击分日浮层、方案单选列表带蓝底高亮与展开后即时切换图表数据、`Pick` 确认回执及页脚说明）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `trend-chart` | `trend_chart` | 自研 | 完成 | `TrendChart`、`TrendChartVariant`、`TrendChartAxis` 与 `TrendSeries`（独立折线 / 渐隐面积 / 分组柱状 / 迷你 Sparkline 四变体、支持 `previous` 虚线/半透明对比系列、可选 `zero: false` 缩放 Y 轴、支持 `fill_height` 弹性撑满父级高度、指针与键盘逐点巡检联动、Sparkline 胶囊浮标、空态提示及 `≤320px` 自动隐藏中间 X 轴标签）。已与原库 5 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `stat-card` | `stat_card` | 自研 | 完成 | `StatCard`（可点击/选中态的独立指标卡片、支持 `stacked` 与 `inline` 布局、可选图标 / 右上角 `action` 绝对定位槽 / 自定义图表槽 / 页脚槽、`dimmed` 未选中淡化、带涨跌三角与 `lower_is_better` 翻转着色、`loading` 骨架屏及悬浮交互态）。已与原库 6 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `breakdown-chart` | `breakdown_chart` | 自研 | 完成 | `BreakdownChart`（灰托盘 + 内白卡、头部等宽汇总、Measure / Slice / Segment 三下拉维度切换器、堆叠/单色柱状图与 3 档 Y 轴及悬停分栏胶囊与浮层、按内容测量列宽且支持横向滚动的联动数据表、页脚分段芯片显隐过滤与 `Show all` 重置）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `model-usage` | `model_usage` | 自研 | 完成 | `ModelUsage`、`UsageCompany`、`UsageModel`、`UsageAmounts` 与 `UsageMetric`（多厂商堆叠柱状图卡片、顶部总量与同比胶囊及 `Tokens`/`Cost`/`Requests` 指标切换、悬停单厂商弹出模型占比明细并实时联动下方 2×2 任务分布条、`≤420px` 紧凑单列排版与空态占位）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `kpi-board` | `kpi_board` | 自研 | 完成 | `KpiBoard`（组合 `StatCard` 与 `TrendChart` 的 6 列看板：顶部标题与周期下拉菜单、3 张日趋势指标卡、4 列 `Sales overview` 带分段筛选与上期虚线对比、2 列产品焦点卡含弹性撑满的 Sparkline 与逐日巡检/图例与 `Set up`/`See full analytics` 操作；支持 `≤820px`/`≤600px` 响应式重排；对齐原库 `.ui-kb :is(... .ui-kb__legend) b` 令焦点图例当期数值呈 `ink` 色）。已与原库 1 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `metrics-dashboard` | `metrics_dashboard` | 自研 | 完成 | `MetricsDashboard`（组合 `StatCard` 与 `TrendChart` 的销售指标面板：灰托盘顶部 `Week`/`Month`/`Quarter` 分段开关与 `Export` 确认按钮、4 张可点击切换指标的 KPI 卡、折线面积/柱状图切换与 `Compare to previous period` 对比开关、下方 `Top products` 与 `Channels` 双列占比进度列表及 `≤640px`/`≤460px` 响应式布局；原库 `.ui-md button { font: inherit }` 优先级把 `.ui-md__export` 覆写为 16px，GPUI 保留设计的 `13px` Medium）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `integration-settings` | `integration_settings` | base | 完成 | `IntegrationSettings`（输入框基于 gpui-base `InputState`/`Input`；灰托盘+白卡、头部品牌微标与状态胶囊及 `Disconnect`/`Reconnect` 切换、Shopify 子域名输入框与可搜索 IANA 时区下拉列表、Webhook 密钥显示/隐藏及剪贴板复制对勾反馈、双行开关项、底部脏状态 `Discard`/`Save changes` 条及 `≤420px` 窄屏堆叠）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `billing-schedule` | `billing_schedule` | base | 完成 | `BillingSchedule`（自定义数量/频率输入基于 gpui-base `InputState`/`Input`；灰托盘+可折叠白卡、付款人/收款人卡片与周期日期选择菜单、按周/月/年/自定义生成即将到来分期账单与自定义金额/数量校验、`Next invoice` 与多期账单预览表及底部取消/保存操作；原库 `.ui-bs button/select/input { font: inherit }` 优先级覆写了声明的 `13.5px`/`14px`，GPUI 按设计字号渲染）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `agent-gallery` | `agent_gallery` | 自研 | 完成 | `AgentGallery`（AI Agent 陈列画廊：可切换分类筛选胶囊、多卡片网格含 3×3 对称像素徽记与运行态点、右侧 4 等分 KPI 概览条与微缩屏幕预览（待办清单/聊天线程/指标图/日历日程）及点击展开详情动作）。已与原库 1 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `app-directory` | `app_directory` | base | 完成 | `AppDirectory`（搜索框基于 gpui-base `InputState`/`Input`；头部搜索与分类筛选下拉及排序、3 列集成应用目录卡片含自绘品牌图标/`Connected` 胶囊/2 行省略描述与 `Configure`/`Connect` 按钮、详情配置弹层含权限清单与连接/断开开关及空态重置）。已与原库 1 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `logo-marquee` | `logo_marquee` | 自研 | 完成 | `LogoMarquee`（双行反向或单行无限滚动品牌条、`beside`/`below`/`none` 标签形态、灰度默认态与悬停升至品牌色及同排其余项淡化、指针惯性拖拽与键盘方向键微调、双侧渐隐遮罩、`≤520px` 窄容器缩放及 `reduce_motion` 折行静态模式；`two-rows-color` 在 12px Inter 下因 HarfBuzz 与 Chromium 字形微距差产生约 0.4px/项累积偏移）。已与原库 3 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `testimonial-wall` | `testimonial_wall` | 自研 | 完成 | `TestimonialWall`（1–3 列垂直交替滚动客户评价瀑布流、每列独立速度与悬停减速/卡片悬浮抬升与其余卡片淡化、垂直惯性拖拽、星级评分/认证对勾/首字母或照片头像、上下 96px 渐隐遮罩及 `reduce_motion` 静态网格；GPUI 多行文本不支持 CSS `letter-spacing: -0.006em` 与 `text-wrap: pretty`，临界长句折行位置略有差异）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `world-map` | `world_map` | 自研 | 完成 | `WorldMapContinental`（复用共享 `map_render` 矢量光栅化管线：`swash::zeno` 渲染六大洲投影路径、高斯模糊投影与沿高亮洲海岸线环绕流动的粉彩光晕带，并支持左上角大洲切换下拉菜单与直接点击大洲切换、冻结帧与 `reduce_motion`）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `region-dach` | `region_dach` | 自研 | 完成 | `RegionDach`（复用共享 `map_render` 管线：支持 DACH 及 US/CN/IN/BR/JP 六区域投影边界、周邻国家径向渐隐描边、高亮区域阴影与流动粉彩边界光晕，左上角区域切换菜单、冻结帧与 `reduce_motion`）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `task-board` | `task_board` | base | 完成 | `TaskBoard`（搜索/新建/标题编辑基于 gpui-base `InputState`/`Input`；面包屑头与星标收藏、任务计数/实时搜索/多选标签筛选菜单/紧凑视图切换、多列看板含 6 类状态矢量图标/优先级柱/工时/截止日（含临期与逾期粉红态）/子任务环/PR 号/颜色标签/首字母头像/列内快速新建与空列虚线槽、点击展开右侧滑出详情编辑抽屉含状态·优先级·标签·负责人编辑与删除；原库 `.ui-tb button { margin: 0 }` 优先级覆盖了 `.ui-tb__add { margin-left: auto }`，GPUI 按声明右对齐 `+` 按钮）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `client-context` | `client_context` | base | 完成 | `ClientContext`（搜索/新建客户基于 gpui-base `InputState`，多行输入基于 `TextareaState`；灰托盘+白卡、头部品牌方标/同步按钮/客户切换与行内新建菜单、4 列 KPI 迷你折线图（`≤680px` 折为 2×2）点击联动 Financials、4 段标签栏（Context/Reports/Financials/Settings）、带 `@` 报告联想与文件附件的输入器、带内联 `@Report` 胶囊/PDF·XLSX·CSV·DOC 文件徽标/Stripe 矢量图标与检索高亮的时间线、可展开报告与设置开关；原库 `.ui-cx` 漏写 `box-sizing: border-box` 导致外框宽 912px 且其编译产物 `me: ClientContextSub1` 误遮蔽时间线子组件，已在 `tools/reference/build.py` 临时目录做无侵入打桩以完成视觉对照，GPUI 遵循 `max-width: 900px` 盒模型）。已与原库 2 格（亮/暗 Stacked 与 Overlay）对照对齐 |
| `text-reveal` | `text_reveal` | 自研 | 完成 | `TextReveal`（逐字/逐词/逐行模糊淡入揭示、`up`/`down`/`none` 方向位移动画、多层偏移残影与 `swash` 采样近似 CSS `filter: blur()`、可配置延迟与步进、`reduce_motion` 静止展示）。已与原库 6 格（亮/暗对照）验证 |
| `empty-calendar` | `empty_calendar` | 自研 | 完成 | `EmptyCalendar`（空日程插画：三层斜叠磨砂日历卡片、日期角标、彩色事件占位条、微妙悬浮阴影与亮暗主题适配）。已与原库 4 格（亮/暗对照）验证 |
| `enrichment-orbit` | `enrichment_orbit` | 自研 | 完成 | `EnrichmentOrbit`（数据富集轨道插画：中心核心徽标与多层同心旋转虚线轨道、沿轨道分布的品牌/数据源节点胶囊及脉冲光点，支持冻结帧与 `reduce_motion`）。已与原库 3 格（亮/暗对照）验证 |
| `frost-cloud` | `frost_cloud` | 自研 | 完成 | `FrostCloud`（毛玻璃云团插画：多层柔焦 `RenderImage` 云朵渐变光晕与柔和描边高亮，支持亮暗配色、多尺寸与微幅呼吸漂移）。已与原库 4 格（亮/暗对照）验证 |
| `gradient-floor` | `gradient_floor` | 自研 | 完成 | `GradientFloor`（底部流动渐变辉光背景：三色多波峰路径经可分离高斯模糊渲染为 `RenderImage` 并在底边柔化，支持色板定制、冻结帧与 `reduce_motion`）。已与原库 4 格（亮/暗对照）验证 |
| `blur-crossfade` | `blur_crossfade` | 自研 | 完成 | `BlurCrossfade`（多状态柔焦交叉淡变容器：离场/进场双层淡变叠加微缩放与高斯模糊过渡，支持自动轮播、手动切换、冻结帧与 `reduce_motion`）。已与原库 7 格（亮/暗对照）验证 |
| `prompt-library` | `prompt_library` | base | 完成 | `PromptLibrary`（搜索与变量编辑基于 gpui-base `InputState`/`TextareaState`；外托盘白卡、分类筛选胶囊、模板列表与快捷搜索、变量槽位 `{{var}}` 实时填充预览及一键复制/使用回调）。已与原库 3 格（亮/暗对照）验证 |
| `integration-picker` | `integration_picker` | base | 完成 | `IntegrationPicker`（搜索框基于 gpui-base `InputState`；多选集成应用选择器、分类标签、自绘品牌徽标网格、已选状态高亮/勾选徽章与连接回调）。已与原库 4 格（亮/暗对照）验证 |
| `invoice-credit` | `invoice_credit` | base | 完成 | `InvoiceCredit`（金额/备注输入基于 gpui-base `InputState`；发票贷项/抵扣卡片、等宽数字账单明细、抵扣金额校验与预览汇总及提交/取消操作）。已与原库 3 格（亮/暗对照）验证 |
| `pricing-plans` | `pricing_plans` | 自研 | 完成 | `PricingPlans`（多档位定价对比卡片：月付/年付分段切换及省幅徽章、推荐档位强调边框与渐变按钮、功能清单对勾、等宽价格与窄屏单列自适应）。已与原库 4 格（亮/暗对照）验证 |
| `glow-cloud` | `glow_cloud` | 自研 | 完成 | `GlowCloud`（卡片辉光云朵插画：多瓣渐变发光云团经高斯模糊光栅化为 `RenderImage`，搭配悬浮交互与亮暗主题适配）。已与原库 4 格（亮/暗对照）验证 |
| `layer-stack` | `layer_stack` | 自研 | 完成 | `LayerStack`（层叠斜透视面板插画：三层错落堆叠卡片、悬停展开间距动画、阴影深度层次与冻结帧）。已与原库 3 格（亮/暗对照）验证 |
| `lead-sourcing` | `lead_sourcing` | 自研 | 完成 | `LeadSourcing`（潜在客户发掘卡片插画：多渠道信号节点汇入线索评分卡、匹配度胶囊与自动高亮循环）。已与原库 2 格（亮/暗对照）验证 |
| `outreach-branches` | `outreach_branches` | 自研 | 完成 | `OutreachBranches`（多分支触达流程卡片插画：圆角正交连线串联触发器、条件分支与多渠道发送节点及活跃光脉）。已与原库 2 格（亮/暗对照）验证 |
| `ghosted-chat` | `ghosted_chat` | 自研 | 完成 | `GhostedChat`（轻量渐隐对话气泡插画：半透明多轮消息骨架卡片与边缘渐隐遮罩，适合作为功能卡片背景视觉）。已与原库 2 格（亮/暗对照）验证 |
| `tab-overload` | `tab_overload` | 自研 | 完成 | `TabOverload`（标签页过载插画：拥挤浏览器标签栏叠层与一键收束整理视觉，支持悬停展开与亮暗主题）。已与原库 2 格（亮/暗对照）验证 |
| `team-invite` | `team_invite` | 自研 | 完成 | `TeamInvite`（团队邀请卡片插画：成员头像群组、角色权限胶囊与发出邀请状态流转）。已与原库 2 格（亮/暗对照）验证 |
| `agent-team` | `agent_team` | 自研 | 完成 | `AgentTeam`（AI Agent 团队协同卡片插画：多角色像素徽记卡片与任务分工状态标签）。已与原库 2 格（亮/暗对照）验证 |
| `integration-grid` | `integration_grid` | 自研 | 完成 | `IntegrationGrid`（集成生态瓦片网格插画：内置多枚品牌矢量图标磁贴、边缘径向渐隐遮罩与悬停高亮）。已与原库 4 格（亮/暗对照）验证 |
| `logo-cluster` | `logo_cluster` | 自研 | 完成 | `LogoCluster`（错落聚集品牌微标插画：多层圆角白/暗磁贴带微妙阴影与微幅浮动，支持冻结帧）。已与原库 2 格（亮/暗对照）验证 |
| `agent-checkpoints` | `agent_checkpoints` | 自研 | 完成 | `AgentCheckpoints`（多分支 Agent 检查点历史时间线：自动泳道分配与分支合并连线、耗时与费用格式化、键盘导航及点击/快捷键回滚 `on_rewind`）。已与原库 3 格（亮/暗对照）验证 |
| `agent-inbox` | `agent_inbox` | 自研 | 完成 | `AgentInbox`（Agent 待办收件箱：外托盘白卡、状态/优先级徽标、待审批条目展开、行内批准/拒绝与打开详情回调及空态）。已与原库 3 格（亮/暗对照）验证 |
| `agent-ledger` | `agent_ledger` | 自研 | 完成 | `AgentLedger`（Agent 费用与用量账本：顶部等宽汇总与预算进度、按任务/模型分组明细列表、筛选切换与导出/点击回调）。已与原库 4 格（亮/暗对照）验证 |
| `agent-steering` | `agent_steering` | 自研 | 完成 | `AgentSteering`（Agent 运行中实时干预指令条：支持输入指令与 `@` 目标选择、快捷指令胶囊、中断/插队/排队三种投递模式及 `width` 撑满适配）。已与原库 4 格（亮/暗对照）验证 |
| `autonomy-dial` | `autonomy_dial` | 自研 | 完成 | `AutonomyDial`（Agent 自主权档位旋钮/分段调节器：刻度圆弧与指示针、从人工确认到全自动多档切换、各档位能力说明与键盘调节）。已与原库 4 格（亮/暗对照）验证 |
| `away-summary` | `away_summary` | 自研 | 完成 | `AwaySummary`（离线期间 Agent 进展摘要卡片：时间区间、完成/待处理/异常指标计数、关键成果折叠清单与快速跳转按钮）。已与原库 4 格（亮/暗对照）验证 |
| `conflict-radar` | `conflict_radar` | 自研 | 完成 | `ConflictRadar`（多 Agent 文件冲突雷达：展示并行 Agent 修改的重叠文件与行段、冲突严重度徽章、展开对比与一键仲裁回调）。已与原库 4 格（亮/暗对照）验证 |
| `fan-out-grid` | `fan_out_grid` | 自研 | 完成 | `FanOutGrid`（扇出并行子任务网格：顶部总览与进度条、自适应多列子任务卡片含状态/耗时/费用及点击展开详情）。已与原库 3 格（亮/暗对照）验证 |
| `judge-bracket` | `judge_bracket` | 自研 | 完成 | `JudgeBracket`（多方案评审对阵淘汰赛图：多轮锦标赛连线、候选模型得分与评审理由卡片、胜出路径高亮与点击查看详情）。已与原库 4 格（亮/暗对照）验证 |
| `parallel-attempts` | `parallel_attempts` | 自研 | 完成 | `ParallelAttempts`（并行尝试方案对比面板：横向多列展示不同模型/温度的并行执行进度、测试结果、耗时/费用及一键采纳胜出方案）。已与原库 3 格（亮/暗对照）验证 |
| `root-cause-tree` | `root_cause_tree` | 自研 | 完成 | `RootCauseTree`（故障根因分析树：可折叠因果层级节点、置信度/证据标签、正交树形连线与定位根因节点高亮）。已与原库 3 格（亮/暗对照）验证 |
| `running-now` | `running_now` | 自研 | 完成 | `RunningNow`（实时运行中 Agent 紧凑状态条：3×3 像素徽记闪烁、当前步骤微光、实时计时/费用及展开/停止控制）。已与原库 5 格（亮/暗对照）验证 |
| `agent-plan` | `agent_plan` | base | 完成 | `AgentPlan`（暂停/继续控制与行内编辑基于 gpui-base `InputState`；多步骤执行计划卡片、顶部汇总与运行状态胶囊、完成/进行中/待办/跳过图标、内嵌干预指令条及折叠子步骤）。已与原库 6 格（亮/暗对照）验证 |
| `agent-tree` | `agent_tree` | 自研 | 完成 | `AgentTree`（动态派发 Agent 层级树：圆角正交父子连线、单卡实时耗时/费用/模型与审批操作、展开详情与窄屏堆叠）。已与原库 3 格（亮/暗对照）验证 |
| `agent-trail` | `agent_trail` | 自研 | 完成 | `AgentTrail`（单 Agent 执行轨迹时间线：按工具调用/思考/文件改动串联竖轴、耗时与结果摘要、点击展开负载详情与折叠长链路）。已与原库 4 格（亮/暗对照）验证 |
| `approval-gates` | `approval_gates` | 自研 | 完成 | `ApprovalGates`（多道审批关卡管道：串联风险等级徽章、审批人状态、单关批准/驳回与一键放行及策略说明）。已与原库 6 格（亮/暗对照）验证 |
| `commit-trail` | `commit_trail` | 自研 | 完成 | `CommitTrail`（Agent 自动提交记录时间线：等宽短 SHA、分支/PR 胶囊、增删行数统计、文件变更展开及回滚/检出操作）。已与原库 4 格（亮/暗对照）验证 |
| `cost-waterfall` | `cost_waterfall` | 自研 | 完成 | `CostWaterfall`（费用瀑布拆解图：按步骤/工具/缓存命中堆叠展示 token 与美元成本、比例条与悬停明细浮层及总额汇总）。已与原库 6 格（亮/暗对照）验证 |
| `decision-tree` | `decision_tree` | 自研 | 完成 | `DecisionTree`（Agent 决策分支树：展示条件判断节点、已选路径实线高亮与未选路径淡化、分支概率/理由及交互展开）。已与原库 4 格（亮/暗对照）验证 |
| `fallback-chain` | `fallback_chain` | 自研 | 完成 | `FallbackChain`（模型/工具容错降级链路：顺序展示主备节点、超时/限流失败标记、命中回退高亮及重试延迟统计）。已与原库 3 格（亮/暗对照）验证 |
| `permission-request` | `permission_request` | 自研 | 完成 | `PermissionRequest`（高危工具权限审批卡：风险等级着色、命令/路径参数预览、单次允许/本会话始终允许/拒绝操作及超时/决策回执）。已与原库 8 格（亮/暗对照）验证 |
| `rate-limit-planner` | `rate_limit_planner` | base | 完成 | `RateLimitPlanner`（配额调节滑块与输入基于 gpui-base；RPM/TPM 限流配额规划面板、并发预估曲线、超限预警与自动节流开关）。已与原库 5 格（亮/暗对照）验证 |
| `reasoning-summary` | `reasoning_summary` | 自研 | 完成 | `ReasoningSummary`（推理过程结构化摘要卡：可折叠关键假设/证据/结论分区、置信度指示与来源跳转）。已与原库 3 格（亮/暗对照）验证 |
| `trace-waterfall` | `trace_waterfall` | 自研 | 完成 | `TraceWaterfall`（分布式执行 Span 耗时瀑布图：树形折叠缩进、按时间比例对齐的彩色甘特条、刻度尺及点击弹出 Span 详情浮层）。已与原库 4 格（亮/暗对照）验证 |
| `agent-findings` | `agent_findings` | 自研 | 完成 | `AgentFindings`（多 Agent 审查发现汇总：顶部 Agent 过滤行与清除胶囊、按严重度/时间排序的发现列表、文件定位标签与点击展开详情）。已与原库 5 格（亮/暗对照）验证 |
| `agent-fleet` | `agent_fleet` | 自研 | 完成 | `AgentFleet`（大规模 Agent 舰队监控树：子树费用汇总、深度路径高亮、交互式展开/切换与问题解决弹层及窄屏适配）。已与原库 6 格（亮/暗对照）验证 |
| `agent-queue` | `agent_queue` | 自研 | 完成 | `AgentQueue`（Agent 待执行任务队列：运行中与排队项分离、优先级标记、拖拽/按钮调整顺序、取消及立即执行回调）。已与原库 6 格（亮/暗对照）验证 |
| `agent-recap` | `agent_recap` | 自研 | 完成 | `AgentRecap`（任务收尾复盘卡片：成果要点、修改文件与测试结果徽章、总耗时/总费用指标及一键分享/继续按钮）。已与原库 4 格（亮/暗对照）验证 |
| `approval-card` | `approval_card` | 自研 | 完成 | `ApprovalCard`（独立审批决策卡片：操作摘要、影响范围/差异预览、批准/拒绝/要求修改按钮与审批后只读回执状态）。已与原库 9 格（亮/暗对照）验证 |
| `context-map` | `context_map` | 自研 | 完成 | `ContextMap`（上下文来源分布树图：按比例矩形区块可视化 System/Files/Tools/History 占用、悬停高亮明细与一键裁剪操作）。已与原库 6 格（亮/暗对照）验证 |
| `context-window` | `context_window` | 自研 | 完成 | `ContextWindow`（Token 上下文窗口仪表盘：型号胶囊、大字号用量与剩余统计、200 格矩阵点阵占比、分类折叠明细与 `Compact` 压缩按钮）。已与原库 7 格（亮/暗对照）验证 |
| `review-center` | `review_center` | 自研 | 完成 | `ReviewCenter`（多变更统一审阅中心：左侧筛选列表与右侧变更详情双栏、逐项通过/退回/批注与全部批准流程）。已与原库 5 格（亮/暗对照）验证 |
| `scheduled-runs` | `scheduled_runs` | 自研 | 完成 | `ScheduledRuns`（定时 Agent 任务管理面板：Cron 周期标签、下次运行倒计时、最近执行状态点、启用开关与立即运行触发）。已与原库 4 格（亮/暗对照）验证 |
| `tool-access-map` | `tool_access_map` | 自研 | 完成 | `ToolAccessMap`（Agent 工具访问权限矩阵：按标签切换权限表/调用日志、读写/受限/禁用权限编辑、调用重放与拦截工具详情）。已与原库 5 格（亮/暗对照）验证 |
| `inline-diff` | `inline_diff` | 自研 | 完成 | `InlineDiff`（行内代码差异审阅组件：支持 Unified 与 Split 双视图、增删行绿/红高亮与行内字符级 diff、逐块 Accept/Reject 审阅与折叠未改动上下文）。已与原库 6 格（亮/暗对照）验证 |
| `run-controls` | `run_controls` | 自研 | 完成 | `RunControls`（Agent 运行控制条：状态指示灯与实时计时、暂停/继续/单步/停止按钮、速度倍率切换与键盘快捷键提示）。已与原库 6 格（亮/暗对照）验证 |
| `agent-lanes` | `agent_lanes` | 自研 | 完成 | `AgentLanes`（多 Agent 并行泳道时间轴：按时间刻度排布各 Agent 执行段、工具徽标、受控审批/拒绝操作及窄屏自适应）。已与原库 5 格（亮/暗对照）验证 |
| `delegate-board` | `delegate_board` | base | 完成 | `DelegateBoard`（新建/筛选输入基于 gpui-base `InputState`；多列委派任务看板：按状态列组织委派卡、Agent 认领徽章、详情展开与状态流转回调）。已与原库 4 格（亮/暗对照）验证 |
| `tool-call-card` | `tool_call_card` | 自研 | 完成 | `ToolCallCard`（结构化工具调用卡片：内置工具图标、运行中/成功/失败/待批状态、耗时与参数/返回值 JSON 折叠面板及重试/复制操作）。已与原库 10 格（亮/暗对照）验证 |
| `memory-panel` | `memory_panel` | base | 完成 | `MemoryPanel`（搜索与记忆条目编辑基于 gpui-base `InputState`/`TextareaState`；分类/置信度标签、新增/编辑/锁定/遗忘记忆流程及来源链接）。已与原库 4 格（亮/暗对照）验证 |
| `diff-timeline` | `diff_timeline` | 自研 | 完成 | `DiffTimeline`（累计代码增删净值面积折线图 + 文件级比例变更条：绿色新增/红色删除/虚线净增曲线、单文件分段条与二进制标注、悬停/键盘聚焦联动高亮）。已与原库 6 格（亮/暗对照）验证 |
| `flow-builder` | `flow_builder` | 自研 | 完成 | `FlowBuilder`（可视化 Agent 工作流编排器：Trigger/Agent/If-else 分支节点卡片、圆角正交连线与线上 `+` 插入步骤菜单、`Run test` 逐步运行态高亮与分支高亮）。已与原库 6 格（亮/暗对照）验证 |
| `agent-sequence` | `agent_sequence` | 自研 | 完成 | `AgentSequence`（多 Agent 交互时序图：顶部参与者泳道与生命线、带方向箭头的同步/异步消息与返回虚线、激活条及点击查看消息负载）。已与原库 3 格（亮/暗对照）验证 |
| `agent-monitor` | `agent_monitor` | 自研 | 完成 | `AgentMonitor`（实时单 Agent 活动监视器：步骤列表、精确耗时四舍五入格式化、资源与 token 指标、实时输出流预览与异常告警态）。已与原库 12 格（亮/暗对照）验证 |
| `agent-handoff` | `agent_handoff` | 自研 | 完成 | `AgentHandoff`（Agent 交接上下文审视面板：左右参与者列与中间交接记录、展开查看保留/丢失的上下文条目、单条恢复 `Add back` 及参与者卡片窥视/重新指派）。已与原库 3 格（亮/暗对照）验证 |
| `collaboration-stream` | `collaboration_stream` | 自研 | 完成 | `CollaborationStream`（多 Agent 实时协作消息流：顶部参与者过滤胶囊与 Live 指示、带 `to` 目标与引用块及附件芯片的气泡、内联品牌图标、`Needs you` 回复操作及底部输入条）。已与原库 7 格（亮/暗对照）验证 |
| `agent-crew` | `agent_crew` | 自研 | 完成 | `AgentCrew`（常驻全览多层级 Agent 编组树：3×3 对称像素徽记、按分支着色的圆角正交连线与交汇点、0–1 上下文用量条（80% 橙/95% 红）与 token 限额、工具微标与交接摘要、项目切换下拉及点击展开详情与干预操作）。已与原库 5 格（亮/暗 Stacked 与 Live）对照对齐 |
| `agent-cursors` | `agent_cursors` | base | 完成 | `AgentCursors`（批注回复基于 gpui-base `InputState`；多人/多 Agent 协同文档：内联增删建议高亮与接受/拒绝浮层、带姓名与费用的彩色光标旗标、头像跟随筛选、可调整尺寸图片与可编辑表格、气泡批注引脚及靠底自动向上翻转）。已与原库 7 格（亮/暗对照）对齐 |
| `agent-graph` | `agent_graph` | 自研 | 完成 | `AgentGraph`（双轨道实时 Agent 拓扑网络：中心主 Agent + 内环子 Agent + 外环工具与人工节点、按调用频次加粗的圆角正交路由连线与呼吸脉动光点、头部粗体统计与告警筛选胶囊、点击节点打开详情浮层及 Esc/空处点击关闭）。已与原库 4 格（亮/暗 Stacked 与 Live）对照对齐 |
| `glow-keyboard` | `glow_keyboard` | 自研 | 完成 | `GlowKeyboard`（2200×1200 等比缩放舞台：三遍 O(W×H) 滑窗盒模糊实时合成流动渐变地板、按键涌浪与四层悬浮输入器辉光至单张无缝 `RenderImage`、发光圆球与 79 键 ISO-DE QWERTZ 玻璃键盘，支持虚拟点击、物理键盘输入、回车提交与自动演示）。已与原库 3 格（亮/暗对照）对齐 |
| `integration-flow` | `integration_flow` | 自研 | 完成 | `IntegrationFlow`（集成数据流场景：三色径向辉光背景网格、沿虚线弧形轨道旋转的玻璃集成胶囊（Slack/Snowflake/Okta/ClickUp 等品牌图标）与汇聚至中心分析枢纽的数据光束）。已与原库 3 格（亮/暗对照）对齐 |
| `live-session` | `live_session` | 自研 | 完成 | `LiveSession`（组合 `CollaborationStream`、`AgentPlan`、`ContextWindow` 与 `AgentSteering` 的双栏实时协作工作台，左侧自适应高度跟随右侧边栏并在窄屏自动切换单列堆叠）。已与原库 5 格（亮/暗 Stacked 与 Live）对照对齐 |
| `memory-graph` | `memory_graph` | 自研 | 完成 | `MemoryGraph`（中心 Agent 与四周记忆/工具辐射图谱：圆角正交连线、回忆/调用实时脉冲态、文档/应用矢量图标、`+N more` 溢出展开、过期/禁用态及点击打开记忆与工具详情弹层跳转）。已与原库 6 格（亮/暗 Stacked 与 Live）对照对齐 |
| `project-flow` | `project_flow` | 自研 | 完成 | `ProjectFlow`（2312×1644 项目工作流动画场景：点阵径向背景、客户/任务/子任务/备注/角色卡片、虚线圆角连接器、时间轴阶段与边缘渐隐遮罩；用自研矢量头像替代原库专有 memoji PNG 资源）。已与原库 3 格（亮/暗 Stacked 与 Live）对照对齐 |
| `voice-orb` | `voice_orb` | 自研 | 完成 | `VoiceOrb`（3D 斐波那契球面语音光球：2× HiDPI 软件光栅化 `RenderImage`、`idle`/`listening`/`thinking`/`speaking` 四态球面变形与柔和径向辉光、指针排斥交互、跳动省略号状态标签及点击/Enter/Space 按钮语义）。已与原库 8 格（亮/暗对照）对齐 |
| `cover-flow` | `cover_flow` | 自研 | 完成 | `CoverFlow`（3D 透视旋转封面画廊：精确投影单应性 2× HiDPI 软件渲染、内置多款矢量封面艺术、实时地板倒影与景深压暗、弹簧阻尼切卡、指针拖拽/滚轮/键盘左右切换及指示刻度）。已与原库 5 格（亮/暗对照）对齐 |
| `inspect-agent-card` | `inspect_agent_card` | 自研 | 完成 | `InspectAgentCard`（3D 倾斜设计稿审视 Agent 卡片：精确 CSS `perspective(1100px) rotateX/Y/Z` 单应性 + `swash` Inter 字形 2× HiDPI 软件合成、斜线填充内边距/蓝色选框/角手柄/红色间距虚线/`W Fill 236px` 尺寸标与手型光标、双轴边缘渐隐及镜像/平展变体）。已与原库 4 格（亮/暗对照）对齐 |
| `inspect-composer` | `inspect_composer` | 自研 | 完成 | `InspectComposer`（3D 倾斜设计稿审视聊天输入框：与 `InspectAgentCard` 同源的 2× HiDPI 投影单应性 + `swash` 管线、含上方渐隐对比卡、工具栏/Gmail·Slack·ClickUp 图标及 Message/Toolbar/Footer 三行轮播标注）。已与原库 5 格（亮/暗对照）对齐 |
| `integration-beam` | `integration_beam` | 自研 | 完成 | `IntegrationBeam`（中心枢纽与两侧应用节点的三次贝塞尔连线束：自绘多款品牌徽标、沿曲线流向中心的同步脉冲光点、悬停提示与点击暂停及窄屏上下堆叠）。已与原库 4 格（亮/暗对照）对齐 |
| `model-wheel` | `model_wheel` | 自研 | 完成 | `ModelWheel`（3D 圆柱滚筒 AI 模型选择器：精确 `rotateX` 圆柱面 `f64` 逆单应性 2× HiDPI 光栅化、`swash` 文字与 8 大模型品牌矢量图标、22%–78% 垂直边缘渐隐、居中高亮胶囊及棘轮吸附拖拽/滚轮/键盘物理动效）。已与原库 3 格（亮/暗对照）对齐 |
| `side-folder` | `side_folder` | 自研 | 完成 | `SideFolder`（侧卧玻璃蓝文件夹：2× HiDPI 软件合成含背板高光/三页扇形纸张/左侧铰链 3D `rotateY` 翻开且保持真实 `blur(4.5cqw)` 磨砂质感的前口袋；注：Chromium 无头模式在 3D 旋转遮罩层上丢弃了 `backdrop-filter`，GPUI 保留了规范要求的磨砂效果）。已与原库 6 格（亮/暗对照）对齐 |
| `tilt-card` | `tilt_card` | 自研 | 完成 | `TiltCard`（指针跟随高光与抬升卡片：精确柔光径向高光 `RenderImage`、边缘高光唇、弹簧回弹缓动与焦点/禁用态；因 GPUI 无法对任意 live 子元素树做 3D 透视变形，倾斜态采用 2D 抬升阴影 + 实时高光 + 微视差平滑降级）。已与原库 11 格（亮/暗对照）验证 |
| `glass-folder` | `glass_folder` | 自研 | 完成 | `GlassFolder`（2× HiDPI 光栅化多层磨砂蓝玻璃文件夹：背板高光、三页扇形纸张卡片、可微抬透光前口袋与悬停展开动画，支持自定义主题色、纸张内容与禁用态）。已与原库（亮/暗对照）验证 |
| `toaster` | `toaster` | 自研 | 完成 | `Toaster` 与 `Toast` 全局队列（`TopLeft`/`TopCenter`/`TopRight`/`BottomLeft`/`BottomCenter`/`BottomRight` 六方位、`Default`/`Success`/`Info`/`Warning`/`Error`/`Loading` 语义态、悬停展开叠放卡片、主操作与关闭按钮及定时自动消失）。已与原库（亮/暗对照）验证 |
| `decision-card` | `decision_card` | 自研 | 完成 | `DecisionCard`（Agent 关键决策审批卡：选项单选、推荐徽标、利弊条目、备注补充与 Approve/Decline 回执状态流转）。已与原库（亮/暗对照）验证 |
| `run-inspector` | `run_inspector` | 自研 | 完成 | `RunInspector`（单次 Agent 运行检视器：顶部状态/耗时/费用/千分位 Token 四舍五入格式化、按阶段折叠步骤列表、工具调用负载展开与运行控制）。已与原库（亮/暗对照）验证 |
| `mission-control` | `mission_control` | 自研 | 完成 | `MissionControl`（多 Agent 任务总控台：顶部集群指标与健康状态、并行任务泳道卡片、实时干预与详情面板）。已与原库（亮/暗对照）验证 |
| `mission-timeline` | `mission_timeline` | 自研 | 完成 | `MissionTimeline`（任务推进时间轴：按时间刻度串联里程碑、并行 Agent 阶段条、阻塞审批标记与展开详情）。已与原库（亮/暗对照）验证 |

## App screens（`crates/riff-templates`，43 个）

以下 43 个屏幕级模板位于 `crates/riff-templates`，仅单向依赖 `riff-ui` 与 `gpui-kit`（`riff-ui` 永不反向依赖 `riff-templates`），均在 `riff-story` 中登记并完成亮/暗主题验证。

| 原库组件 | riff-templates 模块 | 底座 | 状态 | 备注 |
| -------- | ------------------- | ---- | ---- | ---- |
| `app-shell` | `app_shell` | 自研 | 完成 | `AppShell`（Inset 外壳：侧栏导航/项目/置顶/聊天列表、顶部搜索与通知/指南卡、工作区多标签面板、双侧栏 `rail` 图标轨与 Toast 提示） |
| `app-shell-flat` | `app_shell` (`ShellLayout::Flat`) | 自研 | 完成 | 扁平边到边应用外壳变体，与 `AppShell` 共用同一实现并默认带顶部通栏页头 |
| `onboarding` | `onboarding` | 自研 | 完成 | 四步入职引导总流程外壳（`Website` → `Brand` → `Tone` → `Ready`），支持步骤跳转与交互流转 |
| `onboarding-website` | `onboarding_website` | base | 完成 | 入职第一步：公司域名输入（基于 gpui-base `InputState`）、品牌名自动推导与实时预览 |
| `onboarding-brand` | `onboarding_brand` | 自研 | 完成 | 入职第二步：品牌主色与字体风格选择、实时品牌卡片预览 |
| `onboarding-tone` | `onboarding_tone` | 自研 | 完成 | 入职第三步：语气风格卡片多选与示例文案即时切换 |
| `onboarding-ready` | `onboarding_ready` | 自研 | 完成 | 入职完成页：3×3 像素徽记 Agent 准备就绪摘要与下一步快捷入口 |
| `settings-general` | `settings_general` | base | 完成 | 通用工作区设置页（共享 `settings_layout` 侧栏、名称/URL/语言与危险区） |
| `settings-profile` | `settings_profile` | base | 完成 | 个人资料设置页（头像、姓名、邮箱、关联登录方式） |
| `settings-preferences` | `settings_preferences` | base | 完成 | 偏好与系统提示词设置页（主题模式、紧凑度、默认指令） |
| `settings-notifications` | `settings_notifications` | base | 完成 | 通知设置页（邮件/桌面/审批/日报分项开关矩阵） |
| `settings-privacy` | `settings_privacy` | base | 完成 | 隐私与数据保留设置页（训练数据开关、留存周期与导出） |
| `settings-security` | `settings_security` | base | 完成 | 安全设置页（2FA、活跃会话列表、API 密钥管理） |
| `settings-members` | `settings_members` | base | 完成 | 成员管理页（搜索筛选、成员角色切换、邀请成员与待接受列表） |
| `settings-models` | `settings_models` | base | 完成 | 模型配置页（默认/快思/长上下文模型路由与厂商密钥状态） |
| `settings-subscription` | `settings_subscription` | 自研 | 完成 | 订阅与账单页（当前方案用量、升级卡片与历史发票明细） |
| `analytics` | `analytics` | 自研 | 完成 | 收入分析仪表盘（4 张 KPI 迷你柱图卡、多系列渠道折线图、收入拆解与热销产品） |
| `assistant-home` | `assistant_home` | base | 完成 | AI 助手主页（居中品牌徽记、快捷建议芯片与 `ChatComposer`） |
| `assistant-overview` | `assistant_overview` | base | 完成 | AI 工作区概览首页（`ChatComposer`、活动热力图、最近会话、额度条与生成文件） |
| `crm` | `crm` | base | 完成 | 客户关系管理页（销售管道侧栏、多视图标签栏与可编辑 `DataTable`） |
| `evals` | `evals` | 自研 | 完成 | Prompt 评测仪表盘（4 指标卡、版本通过率曲线、系统提示词行内红绿 diff 与测试用例表） |
| `files` | `files` | base | 完成 | 云端文件库（网格/列表切换、文件夹与文件卡片、搜索筛选与空态/骨架态） |
| `folder` | `folder` | base | 完成 | 项目文件夹工作台（文件清单、右侧文档/表格预览面板与 `ChatComposer`） |
| `inbox` | `inbox` | base | 完成 | 编排器决策收件箱（Open/Done 列表、单选利弊卡/视觉方案卡/审批卡与右侧任务步骤面板） |
| `integrations` | `integrations` | base | 完成 | 应用集成市场页（分类筛选、已连接与可连接应用卡片及配置面板） |
| `kanban` | `kanban` | 自研 | 完成 | 优先级看板与列表视图（Low/Medium/High/Completed 四列、状态点与评论/附件统计） |
| `workflow-builder` | `workflow_builder` | 自研 | 完成 | 可视化工作流编排画布（左侧节点调色板、Trigger/Agent/Tool/Logic/Action 节点与贝塞尔连线） |
| `agents` | `agents` | 自研 | 完成 | Agent 团队总览（3×3 像素徽记卡片、状态筛选、网格/列表切换与右侧运行柱图/指令/技能/权限检视面板） |
| `agent-activity` | `agent_activity` | 自研 | 完成 | Agent 跨应用操作审计日志（按日分组、应用微标、自动/已批来源、实时撤销 `Undo` 与右侧步骤详情） |
| `agent-chat` | `agent_chat` | base | 完成 | 多 Agent 编排对话页（工作中子 Agent 胶囊、`ChatComposer` 与右侧 `Brief`/`Assets`/`Activity` 结构化面板） |
| `agent-chat-progress` | `agent_chat_progress` | base | 完成 | 带实时进展侧栏的对话页（可展开工具调用卡与内嵌右侧 `Progress`/`Outputs`/`Used in this session` 面板） |
| `agent-chat-rail` | `agent_chat_rail` | base | 完成 | 双侧栏（`AppShell::rail` 图标轨 + 内嵌浅灰项目会话栏）网络搜索对话与右侧表格/来源工作区 |
| `agent-inbox-board` | `agent_inbox_board` | 自研 | 完成 | 后台 Agent 任务看板（`Needs you` / `Running` / `Done` 分组、右侧详情含实时 `Approve`/`Reject`/`Retry` 状态流转） |
| `agent-memory` | `agent_memory` | 自研 | 完成 | Agent 记忆管理页（`Saved`/`To review` 标签、按作用域分组、记忆来源引用与使用记录及 `Keep`/`Forget`） |
| `agent-orchestration` | `agent_orchestration` | 自研 | 完成 | 多 Agent 运行编排树画布（Orchestrator 层级树节点、缩放条与底部停靠 `Trace`/`Tokens & cost`/`Events` 面板） |
| `agent-permissions` | `agent_permissions` | 自研 | 完成 | Agent 自主权策略页（`Careful`/`Balanced`/`Hands-off` 预设与比例条、应用列表及右侧规则/限额/近期记录） |
| `agent-run` | `agent_run` | 自研 | 完成 | 单次自主运行详情页（5 步计划与工具胶囊、活动流及右侧待批/行内红绿 diff 草稿/生成文件） |
| `agent-run-detail` | `agent_run_detail` | 自研 | 完成 | 单次运行步骤瀑布图页（4 指标卡、Thinking/Tool/Sub-agent/Failed 时间轴与蓝线及右侧 Input/Output 检视） |
| `agent-schedules` | `agent_schedules` | base | 完成 | 周期调度页（`Around now` 活动时间轴、任务列表与暂停开关及右侧 `Run now`/下次运行/历史记录） |
| `agent-skills` | `agent_skills` | base | 完成 | Agent 技能市场与管理页（分类筛选、已装技能开关卡及右侧 14 日运行柱图/触发语/步骤/所需权限） |
| `agent-tasks` | `agent_tasks` | 自研 | 完成 | 按项目分组的 Agent 任务列表（`Active`/`Done`、进度环与 `Needs you` 徽标及右侧决策提示/步骤/产物） |
| `agent-thread` | `agent_thread` | base | 完成 | 单线程编排器主对话（顶部运行/待办计数、内嵌任务进展卡、视觉三选一决策卡与 `ChatComposer`） |
| `agent-usage` | `agent_usage` | 自研 | 完成 | 月度费用与预算追踪页（累计支出曲线与预算线、4 指标卡、`Projects`/`Models` 拆解与右侧日柱图/高耗任务） |

### button 与原库的对齐

逐格对比 Compare 页的 60 格（亮暗各一套，1× 截图逐像素相减）：

- 尺寸：每格与原库相差 0.4px 以内（GPUI 对齐到整像素）。
- 填充色、渐变、hover / pressed / disabled / loading 着色：与原库一致。
- 边缘：secondary、ghost、destructive 一致；primary 静止状态平均差异 1–2%。
- 文字：字体、字号、字重、字距、基线位置一致。基线按浏览器规则取整（行框上下沿各自取整；落在 .5 像素时向下对齐，GPUI 默认向上）。

为对齐而做的处理：

- `letter-spacing: -0.01em` 在逐字绘制时实现（GPUI 没有这个属性）。
- 外扩阴影的圆角按 CSS 规则取「圆角 + 外扩」（GPUI 沿用元素自己的圆角）。
- 半透明（disabled）时边框带和填充分开画、互不重叠（GPUI 按图元分别乘透明度，CSS 是整体合成后再乘）。
- 按下缩放时改用抗锯齿路径绘制，边缘能落在小数像素上（GPUI 的矩形和阴影会对齐到整像素）。

有意保留的差异：

- **文字像素**：GPUI 在本机用彩色次像素抗锯齿，Chrome 截图用灰度抗锯齿，小字号的字形微调也不同。字形位置和宽度一致，像素不同。
- **primary 圆角的浅色缝**：原库在深色外圈和按钮之间沿圆角有一条约 1px 的浅缝，是浏览器把两条弧线分别抗锯齿造成的渲染瑕疵，不是设计的一部分，不复刻。
- **按下时的边缘一行像素**：GPUI 路径用 4× MSAA，只有 5 级覆盖率，浏览器是精确覆盖率；外圈和按钮共用的那一行像素的明暗会略有不同。
