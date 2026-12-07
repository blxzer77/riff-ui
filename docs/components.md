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
