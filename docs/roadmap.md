# 路线图

接下来做什么、按什么顺序。已完成的组件和进度见 [`components.md`](components.md)，每个组件的做法见 [`AGENTS.md`](../AGENTS.md)。

## 范围

原库 riff-uiux 共 220 个组件，分 25 类，现已全部纳入并按职责拆分到两个 crate（**220 / 220，100% 覆盖**）：

- **`crates/riff-ui`（177 个组件 + `theme`）**：基础控件、浮层、表单、导航与数据展示、Chat、Analytics、Illustrations、Agents 专项等可复用组件（含补齐的 `glass-folder`、`toaster`、`decision-card`、`run-inspector`、`mission-control`、`mission-timeline`）。
- **`crates/riff-templates`（43 个 App screens 模板）**：完整应用外壳与屏幕级模板（`app-shell`、`app-shell-flat`、Onboarding 5 页、Settings 9 页、Workspace/Product/Ops 11 页、Agent 16 页），严格单向依赖 `riff-templates -> riff-ui -> gpui-kit`，保持 `riff-ui` 本体纯净。

## 已知遗留

| 事项 | 来源 | 处理 |
| ---- | ---- | ---- |
| `--riff-font-mono` / `--riff-mono` 统一 token | theme | 已在阶段 4 `code-block` 中补齐：`RiffTheme::font_mono` 与 gpui-component 的 `mono_font_family` 同步，并接入 `code_block`、`text_field`、`text_area`、`color_picker` |
| 卡片阴影 `--riff-shadow-card` 紧贴底边那一行比原库深（225 对 237） | theme | 已查清：`paint_drop_shadows` 的 `cover_bounds` 在 1× 下把 `0.5px` spread 外扩成 1px（亮度翻倍）。`paint::drop_shadows` 已改用 `paint_band` 绘制实心环，`Card` 实测顶/底阴影与原库一致（231/220 对 232/222）；`tokens` 展示页仍用 `.shadow()` 未改 |
| 按下状态的路径抗锯齿在显卡不支持 4× MSAA 时会降到 2× 或 1×，只在本机验证过 | button | 换机器时复查 |
| `tools/reference/build.py` 写死了原库路径和 cargo 缓存里 Lucide 图标的路径，只能在这台机器上跑 | 工具 | 需要换机器时改成可配置 |

## 建议顺序

每一阶段先做的那个组件会定下这一类的写法，后面照着做。

### 阶段 1：小件（9 个，已完成）

把 button 定下的写法推广到更多组件，风险低，也是后面各阶段都会用到的部件。

~~`icon-button`~~（已完成）、~~`badge`~~（已完成）、~~`kbd`~~（已完成）、~~`separator`~~（已完成）、~~`spinner`~~（已完成）、~~`skeleton`~~（已完成）、~~`avatar`~~（已完成）、~~`card`~~（已完成）、~~`gradient-text`~~（已完成）

- 阶段 1 的 9 个组件已全部完成；下一阶段进入阶段 2（先做 `tooltip`，做完后回头补 button 截断悬浮提示和替换 `icon_button` 的临时 tooltip）。

### 阶段 2：浮层（7 个）

共用一套浮层定位和出入场动画，先定下这套写法。

~~`tooltip`~~（已完成）、~~`popover`~~（已完成）、~~`hover-card`~~（已完成）、~~`dropdown-menu`~~（已完成）、~~`context-menu`~~（已完成）、~~`dialog`~~（已完成）、~~`command-menu`~~（已完成）

- gpui-base 有 `tooltip`、`popover`、`hover_card`、`dialog`、`positioner`。
- 阶段 2 的 7 个组件（`tooltip` 含 `overlay`/`icon_button`/`button` 联动、`popover`、`hover-card`、`dropdown-menu` 含共享 `menu` 引擎、`context-menu`、`dialog` 含 `AlertDialog`、`command-menu`）已全部完成；下一阶段进入阶段 3（表单）。

### 阶段 3：表单（20 个，已完成）

共用输入框的外观、焦点环、错误状态和 `form-field` 的标签与说明文字。

~~`text-field`~~（已完成）、~~`text-area`~~（已完成）、~~`form-field`~~（已完成）、~~`checkbox`~~（已完成）、~~`switch`~~（已完成）、~~`segmented-control`~~（已完成）、~~`toggle-group`~~（已完成）、~~`select`~~（已完成）、~~`combobox`~~（已完成）、~~`number-input`~~（已完成）、~~`otp-input`~~（已完成）、~~`tag-input`~~（已完成）、~~`rating`~~（已完成）、~~`date-picker`~~（已完成）、~~`date-range-picker`~~（已完成）、~~`time-picker`~~（已完成）、~~`color-picker`~~（已完成）、~~`dropzone`~~（已完成）、~~`filter-menu`~~（已完成）、~~`stepper-form`~~（已完成）

- gpui-base 有 `input`、`checkbox`、`switch`、`select`、`combobox`、`number_input`、`otp_input`、`toggle_group`、`date_picker`、`time_field`、`color_picker`。
- 阶段 3 的 20 个表单组件已全部完成（含共享公历模块 `civil`）；下一阶段进入阶段 4（导航与数据展示）。

### 阶段 4：导航与数据展示（12 个，已完成）

~~`breadcrumb`~~（已完成）、~~`pagination`~~（已完成）、~~`scroll-area`~~（已完成）、~~`resizable`~~（已完成）、~~`tree-view`~~（已完成）、~~`data-table`~~（已完成）、~~`empty-state`~~（已完成）、~~`progress-tracker`~~（已完成）、~~`notification-stack`~~（已完成）、~~`usage-meter`~~（已完成）、~~`code-block`~~（已完成）、~~`profile-menu`~~（已完成）

- gpui-base 有 `pagination`、`scrollbar`、`resizable`、`tree`、`table`、`progress`。
- `code-block` 已一并解决 `--riff-font-mono` 等宽字体遗留。
- 阶段 4 的 12 个组件已全部完成；下一阶段进入阶段 5（复合组件）。

### 阶段 5：复合与专项组件（已完成，累计 171 / 171，范围内 100%）

按子阶段推进并全部收官：

- **阶段 5A：Chat（10 个，已完成）**：~~`thinking-loader`~~、~~`thinking-state`~~、~~`writing-assistant`~~、~~`message-actions`~~、~~`model-picker`~~、~~`comments-panel`~~、~~`comment-thread`~~、~~`cited-answer`~~、~~`ai-answer`~~、~~`chat-composer`~~。
- **阶段 5B：Cards + Feedback + 小工具（10 个，已完成）**：~~`shimmer-loader`~~、~~`number-ticker`~~、~~`grid-background`~~、~~`reaction-bar`~~、~~`tips-panel`~~、~~`setup-guide`~~、~~`decision-inbox`~~、~~`smart-recommendation`~~、~~`project-card`~~、~~`email-draft`~~。
- **阶段 5C：Data display + Analytics（10 个，已完成）**：~~`change-summary`~~、~~`kpi-chart`~~、~~`compact-breakdown`~~、~~`experiment-card`~~、~~`trend-chart`~~、~~`stat-card`~~、~~`breakdown-chart`~~、~~`model-usage`~~、~~`kpi-board`~~、~~`metrics-dashboard`~~。
- **阶段 5D：Inputs + Integrations + Feature sections + Social proof + Maps + Productivity（10 个，已完成）**：~~`integration-settings`~~、~~`billing-schedule`~~、~~`agent-gallery`~~、~~`app-directory`~~、~~`logo-marquee`~~、~~`testimonial-wall`~~、~~`world-map`~~、~~`region-dach`~~、~~`task-board`~~、~~`client-context`~~。
- **阶段 5E（Wave 1–2）：Text / Motion / Backgrounds / Illustrations / Card Illustrations / Billing / Finance / Integrations / Chat（20 个，已完成）**：~~`text-reveal`~~、~~`empty-calendar`~~、~~`enrichment-orbit`~~、~~`frost-cloud`~~、~~`gradient-floor`~~、~~`blur-crossfade`~~、~~`prompt-library`~~、~~`integration-picker`~~、~~`invoice-credit`~~、~~`pricing-plans`~~、~~`glow-cloud`~~、~~`layer-stack`~~、~~`lead-sourcing`~~、~~`outreach-branches`~~、~~`ghosted-chat`~~、~~`tab-overload`~~、~~`team-invite`~~、~~`agent-team`~~、~~`integration-grid`~~、~~`logo-cluster`~~。
- **阶段 5F（Wave 3–6）：Agents 专项（46 个，已完成）**：~~`agent-checkpoints`~~、~~`agent-inbox`~~、~~`agent-ledger`~~、~~`agent-steering`~~、~~`autonomy-dial`~~、~~`away-summary`~~、~~`conflict-radar`~~、~~`fan-out-grid`~~、~~`judge-bracket`~~、~~`parallel-attempts`~~、~~`root-cause-tree`~~、~~`running-now`~~、~~`agent-plan`~~、~~`agent-tree`~~、~~`agent-trail`~~、~~`approval-gates`~~、~~`commit-trail`~~、~~`cost-waterfall`~~、~~`decision-tree`~~、~~`fallback-chain`~~、~~`permission-request`~~、~~`rate-limit-planner`~~、~~`reasoning-summary`~~、~~`trace-waterfall`~~、~~`agent-findings`~~、~~`agent-fleet`~~、~~`agent-queue`~~、~~`agent-recap`~~、~~`approval-card`~~、~~`context-map`~~、~~`context-window`~~、~~`review-center`~~、~~`scheduled-runs`~~、~~`tool-access-map`~~、~~`inline-diff`~~、~~`run-controls`~~、~~`agent-lanes`~~、~~`delegate-board`~~、~~`tool-call-card`~~、~~`memory-panel`~~、~~`diff-timeline`~~、~~`flow-builder`~~、~~`agent-sequence`~~、~~`agent-monitor`~~、~~`agent-handoff`~~、~~`collaboration-stream`~~。
- **阶段 5G（Wave 7–8）：大型 Agents / Product Scenes / 3D 软件单应性及卡片视觉（16 个，已完成）**：~~`agent-crew`~~、~~`agent-cursors`~~、~~`agent-graph`~~、~~`glow-keyboard`~~、~~`integration-flow`~~、~~`live-session`~~、~~`memory-graph`~~、~~`project-flow`~~、~~`voice-orb`~~、~~`cover-flow`~~、~~`inspect-agent-card`~~、~~`inspect-composer`~~、~~`integration-beam`~~、~~`model-wheel`~~、~~`side-folder`~~、~~`tilt-card`~~。

### 阶段 6：补齐剩余组件与屏幕级模板 `riff-templates`（已完成，累计 220 / 220，全库 100%）

按波次推进并全部收官：

- **Wave T0：剩余 6 个 `riff-ui` 组件 + 2 个应用外壳（8 个，已完成）**：~~`glass-folder`~~、~~`toaster`~~、~~`decision-card`~~、~~`run-inspector`~~、~~`mission-control`~~、~~`mission-timeline`~~（以上 6 个在 `crates/riff-ui`）；~~`app-shell`~~、~~`app-shell-flat`~~（进入 `crates/riff-templates`）。
- **Wave T1：Onboarding（5 个）+ Settings（9 个）（14 个，已完成）**：~~`onboarding`~~、~~`onboarding-website`~~、~~`onboarding-brand`~~、~~`onboarding-tone`~~、~~`onboarding-ready`~~、~~`settings-general`~~、~~`settings-profile`~~、~~`settings-preferences`~~、~~`settings-notifications`~~、~~`settings-privacy`~~、~~`settings-security`~~、~~`settings-members`~~、~~`settings-models`~~、~~`settings-subscription`~~。
- **Wave T2：Workspace / Product / Ops 屏幕（11 个，已完成）**：~~`analytics`~~、~~`assistant-home`~~、~~`assistant-overview`~~、~~`crm`~~、~~`evals`~~、~~`files`~~、~~`folder`~~、~~`inbox`~~、~~`integrations`~~、~~`kanban`~~、~~`workflow-builder`~~。
- **Wave T3：Agent 屏幕第一批（8 个，已完成）**：~~`agents`~~、~~`agent-activity`~~、~~`agent-chat`~~、~~`agent-chat-progress`~~、~~`agent-chat-rail`~~、~~`agent-inbox-board`~~、~~`agent-memory`~~、~~`agent-orchestration`~~。
- **Wave T4：Agent 屏幕第二批（8 个，已完成）**：~~`agent-permissions`~~、~~`agent-run`~~、~~`agent-run-detail`~~、~~`agent-schedules`~~、~~`agent-skills`~~、~~`agent-tasks`~~、~~`agent-thread`~~、~~`agent-usage`~~。

至此原库 `riff-uiux` 全部 **220 / 220** 个组件与屏幕模板已 100% 完成复现、单测与亮/暗视觉对照验证。
