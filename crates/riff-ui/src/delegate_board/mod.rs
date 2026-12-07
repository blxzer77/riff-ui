//! riff-uiux `DelegateBoard`: delegate unassigned tasks to agents with live
//! queue load estimates, busy-until clocks, per-minute cost rollups, suggestion
//! previews, overflow tooltips, and an Auto/Manual routing switch.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui_kit::base::Switch as BaseSwitch;
use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    Hsla, ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, font, img, point, prelude::FluentBuilder as _, px,
};

use crate::civil::CivilDate;
use crate::paint::{hex, paint_circle, tabular_figures};
use crate::spinner::Spinner;
use crate::theme::RiffTheme;
use crate::tooltip::Tooltip;
pub use style::DelegateIcon;
use style::{
    Look, MAX_TASK_TOOLS, MAX_TOOLTIP_OVERFLOW, MAX_VISIBLE_CHIPS, MAX_WIDTH, NARROW_BP,
    PILE_WIDTH, brand_icon_image,
};

const DEFAULT_TITLE: &str = "Delegate";

/// Routing mode for [`DelegateBoard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DelegateMode {
    Auto,
    #[default]
    Manual,
}

/// One agent row in [`DelegateBoard`].
#[derive(Clone, Debug, PartialEq)]
pub struct DelegateAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<DelegateIcon>,
    /// Minutes remaining on the currently running task (overrides `tasks[0].estimate`).
    pub current: Option<f64>,
    /// Cost rate in USD per minute.
    pub rate: Option<f64>,
}

impl DelegateAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
            current: None,
            rate: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn avatar(mut self, avatar: DelegateIcon) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn current(mut self, minutes: f64) -> Self {
        self.current = Some(minutes);
        self
    }

    pub fn rate(mut self, usd_per_min: f64) -> Self {
        self.rate = Some(usd_per_min);
        self
    }
}

/// One assignable task in [`DelegateBoard`].
#[derive(Clone, Debug, PartialEq)]
pub struct DelegateTask {
    pub id: SharedString,
    pub title: SharedString,
    /// Estimated duration in minutes.
    pub estimate: f64,
    pub tools: Vec<DelegateIcon>,
    /// Assigned agent id (`None` = unassigned).
    pub agent_id: Option<SharedString>,
}

impl DelegateTask {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, estimate: f64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            estimate,
            tools: Vec::new(),
            agent_id: None,
        }
    }

    pub fn tools(mut self, tools: impl IntoIterator<Item = DelegateIcon>) -> Self {
        self.tools = tools.into_iter().collect();
        self
    }

    pub fn tool(mut self, tool: DelegateIcon) -> Self {
        self.tools.push(tool);
        self
    }

    pub fn agent_id(mut self, agent_id: impl Into<SharedString>) -> Self {
        let a = agent_id.into();
        self.agent_id = (!a.is_empty()).then_some(a);
        self
    }
}

/// Suggested assignment highlight pairing an unassigned task with a target agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelegateSuggestion {
    pub task_id: SharedString,
    pub agent_id: SharedString,
}

impl DelegateSuggestion {
    pub fn new(task_id: impl Into<SharedString>, agent_id: impl Into<SharedString>) -> Self {
        Self {
            task_id: task_id.into(),
            agent_id: agent_id.into(),
        }
    }
}

pub type AssignHandler = Rc<dyn Fn(&str, Option<&str>, &mut Window, &mut App) + 'static>;
pub type ModeChangeHandler = Rc<dyn Fn(DelegateMode, &mut Window, &mut App) + 'static>;
pub type CostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct DelegateBoardPin {
    pub freeze: Option<Duration>,
    pub picked_task_id: Option<SharedString>,
    pub hovered_agent_id: Option<SharedString>,
}

/// Default USD cost formatter matching `delegate-board.tsx`.
pub fn format_cost(amount: f64) -> String {
    if !amount.is_finite() || amount <= 0.0 {
        return "$0.00".to_owned();
    }
    if amount < 0.01 {
        return "<$0.01".to_owned();
    }
    if amount < 100.0 {
        return format!("${amount:.2}");
    }
    format!("${:.0}", amount.round())
}

fn format_long_duration(minutes: f64) -> String {
    let mins = minutes.max(0.0).round() as u64;
    if mins < 24 * 60 {
        let h = mins / 60;
        let m = mins % 60;
        format!("{h}h {m:02}m")
    } else {
        let d = mins / (24 * 60);
        let h = (mins % (24 * 60)) / 60;
        format!("{d}d {h}h")
    }
}

/// Formats a task estimate for the unassigned pile (`u(m)`): `"12 min"`, `"1h 15m"`, `"2d 3h"`.
pub fn format_estimate_long(minutes: f64) -> String {
    let mins = minutes.max(0.0).round() as u64;
    if mins < 60 {
        format!("{mins} min")
    } else {
        format_long_duration(minutes)
    }
}

/// Formats a task estimate for the agent preview pill (`d(m)`): `"12m"`, `"1h 15m"`, `"2d 3h"`.
pub fn format_estimate_short(minutes: f64) -> String {
    let mins = minutes.max(0.0).round() as u64;
    if mins < 60 {
        format!("{mins}m")
    } else {
        format_long_duration(minutes)
    }
}

/// Computes total busy minutes for an agent's queue (`current ?? tasks[0].estimate` + rest).
pub fn busy_minutes(agent: &DelegateAgent, agent_tasks: &[&DelegateTask]) -> f64 {
    let Some((first, rest)) = agent_tasks.split_first() else {
        return 0.0;
    };
    let head = agent.current.unwrap_or(first.estimate).max(0.0);
    let tail: f64 = rest.iter().map(|t| t.estimate.max(0.0)).sum();
    head + tail
}

/// Computes the epoch-ms finish timestamp for an agent with an optional preview task.
pub fn busy_until_ms(
    agent: &DelegateAgent,
    agent_tasks: &[&DelegateTask],
    preview_task: Option<&DelegateTask>,
    now_ms: i64,
) -> Option<i64> {
    let base_tasks: Vec<&DelegateTask> = match preview_task {
        Some(pt) => agent_tasks
            .iter()
            .copied()
            .filter(|t| t.id != pt.id)
            .collect(),
        None => agent_tasks.to_vec(),
    };
    if base_tasks.is_empty() && preview_task.is_none() {
        return None;
    }
    let base_mins = busy_minutes(agent, &base_tasks);
    let extra_mins = preview_task.map(|t| t.estimate.max(0.0)).unwrap_or(0.0);
    Some(now_ms + ((base_mins + extra_mins) * 60_000.0).round() as i64)
}

/// Formats a busy-until timestamp relative to `now_ms` (`HH:MM` on the same UTC day).
pub fn format_busy_time(ts_ms: i64, now_ms: i64) -> String {
    let day_ts = ts_ms.div_euclid(86_400_000);
    let day_now = now_ms.div_euclid(86_400_000);
    let mins_of_day = ts_ms.div_euclid(60_000).rem_euclid(24 * 60);
    let hh = (mins_of_day / 60) as u32;
    let mm = (mins_of_day % 60) as u32;
    if day_ts == day_now {
        format!("{hh:02}:{mm:02}")
    } else if day_ts == day_now + 1 {
        format!("tomorrow {hh:02}:{mm:02}")
    } else {
        const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let wd = CivilDate::from_days_since_epoch(day_ts).weekday() as usize;
        format!("{} {hh:02}:{mm:02}", WEEKDAYS[wd])
    }
}

/// Extracts up to two uppercase initials for an agent without an avatar icon.
pub fn agent_initials(name: &str) -> String {
    let initials: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .flat_map(char::to_uppercase)
        .collect();
    if initials.is_empty() {
        "A".to_owned()
    } else {
        initials
    }
}

fn current_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

struct DelegateBoardState {
    mode_uncontrolled: DelegateMode,
    mode_initialized: bool,
    assigned_overrides: HashMap<SharedString, Option<SharedString>>,
    picked_task_id: Option<SharedString>,
    hovered_agent_id: Option<SharedString>,
    auto_focus: FocusHandle,
    task_focuses: HashMap<SharedString, FocusHandle>,
    agent_focuses: HashMap<SharedString, FocusHandle>,
    root_width: Cell<Pixels>,
}

impl DelegateBoardState {
    fn new(default_mode: DelegateMode, cx: &mut Context<Self>) -> Self {
        Self {
            mode_uncontrolled: default_mode,
            mode_initialized: true,
            assigned_overrides: HashMap::new(),
            picked_task_id: None,
            hovered_agent_id: None,
            auto_focus: cx.focus_handle(),
            task_focuses: HashMap::new(),
            agent_focuses: HashMap::new(),
            root_width: Cell::new(MAX_WIDTH),
        }
    }

    fn task_focus(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.task_focuses
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }

    fn agent_focus(&mut self, id: &SharedString, cx: &mut Context<Self>) -> FocusHandle {
        self.agent_focuses
            .entry(id.clone())
            .or_insert_with(|| cx.focus_handle())
            .clone()
    }
}

/// Interactive task delegation board matching riff-uiux `DelegateBoard`.
#[derive(IntoElement)]
pub struct DelegateBoard {
    id: ElementId,
    agents: Vec<DelegateAgent>,
    tasks: Vec<DelegateTask>,
    on_assign: Option<AssignHandler>,
    mode: Option<DelegateMode>,
    default_mode: DelegateMode,
    on_mode_change: Option<ModeChangeHandler>,
    suggestion: Option<DelegateSuggestion>,
    now: Option<i64>,
    format_cost: Option<CostFormatter>,
    title: SharedString,
    width: Option<Pixels>,
    pin: Option<DelegateBoardPin>,
}

impl DelegateBoard {
    pub fn new(
        id: impl Into<ElementId>,
        agents: impl IntoIterator<Item = DelegateAgent>,
        tasks: impl IntoIterator<Item = DelegateTask>,
    ) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            tasks: tasks.into_iter().collect(),
            on_assign: None,
            mode: None,
            default_mode: DelegateMode::Manual,
            on_mode_change: None,
            suggestion: None,
            now: None,
            format_cost: None,
            title: DEFAULT_TITLE.into(),
            width: None,
            pin: None,
        }
    }

    pub fn on_assign(
        mut self,
        handler: impl Fn(&str, Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_assign = Some(Rc::new(handler));
        self
    }

    pub fn mode(mut self, mode: DelegateMode) -> Self {
        self.mode = Some(mode);
        self
    }

    pub fn default_mode(mut self, mode: DelegateMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn on_mode_change(
        mut self,
        handler: impl Fn(DelegateMode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_mode_change = Some(Rc::new(handler));
        self
    }

    pub fn suggestion(mut self, suggestion: DelegateSuggestion) -> Self {
        self.suggestion = Some(suggestion);
        self
    }

    pub fn now(mut self, epoch_ms: i64) -> Self {
        self.now = Some(epoch_ms);
        self
    }

    pub fn format_cost(mut self, formatter: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Some(Rc::new(formatter));
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        if !t.is_empty() {
            self.title = t;
        }
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: DelegateBoardPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for DelegateBoard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let now_ms = self.now.unwrap_or_else(current_epoch_ms);
        let default_mode = self.default_mode;

        let state: Entity<DelegateBoardState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                DelegateBoardState::new(default_mode, cx)
            });

        let (
            mode_uncontrolled,
            overrides,
            picked_state,
            hovered_agent_state,
            auto_focus,
            measured_w,
        ) = state.update(cx, |s, _| {
            if !s.mode_initialized {
                s.mode_uncontrolled = default_mode;
                s.mode_initialized = true;
            }
            (
                s.mode_uncontrolled,
                s.assigned_overrides.clone(),
                s.picked_task_id.clone(),
                s.hovered_agent_id.clone(),
                s.auto_focus.clone(),
                self.width.unwrap_or_else(|| s.root_width.get()),
            )
        });

        let narrow = measured_w <= NARROW_BP;
        let effective_mode = self.mode.unwrap_or(mode_uncontrolled);
        let is_auto = effective_mode == DelegateMode::Auto;
        let is_controlled_mode = self.mode.is_some();
        let is_controlled_assign = self.on_assign.is_some();

        // Apply uncontrolled local assignment overrides only when `on_assign` is omitted.
        let effective_tasks: Vec<DelegateTask> = self
            .tasks
            .iter()
            .map(|t| {
                let mut cloned = t.clone();
                if !is_controlled_assign && let Some(ov) = overrides.get(&t.id) {
                    cloned.agent_id = ov.clone();
                }
                cloned
            })
            .collect();

        // Active picked task & target agent: user pick takes priority over `suggestion`.
        let user_picked_id = pin.picked_task_id.clone().or(picked_state);
        let user_hovered_agent = pin.hovered_agent_id.clone().or(hovered_agent_state);

        let (active_picked_id, target_agent_id): (Option<SharedString>, Option<SharedString>) =
            if let Some(pid) = user_picked_id {
                (Some(pid), user_hovered_agent)
            } else if let Some(sug) = &self.suggestion {
                (Some(sug.task_id.clone()), Some(sug.agent_id.clone()))
            } else {
                (None, None)
            };

        let preview_task: Option<&DelegateTask> = active_picked_id
            .as_ref()
            .and_then(|pid| effective_tasks.iter().find(|t| &t.id == pid));

        let unassigned: Vec<&DelegateTask> = effective_tasks
            .iter()
            .filter(|t| t.agent_id.is_none())
            .collect();

        let format_usd = |amount: f64| -> String {
            if let Some(fmt) = &self.format_cost {
                fmt(amount)
            } else {
                format_cost(amount)
            }
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();
        let mut tnum_medium = tnum_font.clone();
        tnum_medium.weight = FontWeight::MEDIUM;

        // Compute total cost in queues across all agents that declare a rate.
        let total_queue_cost: f64 = self
            .agents
            .iter()
            .filter_map(|agent| {
                let rate = agent.rate.filter(|r| *r > 0.0)?;
                let queued: Vec<&DelegateTask> = effective_tasks
                    .iter()
                    .filter(|t| t.agent_id.as_ref() == Some(&agent.id))
                    .collect();
                Some(rate * busy_minutes(agent, &queued))
            })
            .sum();

        // --- Header bar ---
        let hint_text = if is_auto {
            "New tasks go to whoever is free first"
        } else {
            "Drag a task onto an agent"
        };

        let st_mode = state.clone();
        let cb_mode = self.on_mode_change.clone();
        let auto_switch = BaseSwitch::new((self.id.clone(), "auto-switch"))
            .checked(is_auto)
            .track_focus(&auto_focus)
            .accessibility_label("Auto")
            .cursor_pointer()
            .flex()
            .items_center()
            .gap(px(8.))
            .pr(px(4.))
            .on_change(move |next_checked, _, window, cx| {
                let next_mode = if next_checked {
                    DelegateMode::Auto
                } else {
                    DelegateMode::Manual
                };
                if !is_controlled_mode {
                    st_mode.update(cx, |s, cx| {
                        s.mode_uncontrolled = next_mode;
                        cx.notify();
                    });
                }
                if let Some(cb) = &cb_mode {
                    cb(next_mode, window, cx);
                }
            })
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .when(!is_auto, |d| d.opacity(0.45))
                    .child("Auto"),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(30.))
                    .h(px(18.))
                    .p(px(2.))
                    .rounded_full()
                    .bg(if is_auto {
                        look.accent
                    } else {
                        look.switch_off
                    })
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .size(px(14.))
                            .rounded_full()
                            .bg(hex(0xffffff))
                            .shadow(look.thumb_shadow.clone())
                            .ml(if is_auto { px(12.) } else { px(0.) }),
                    ),
            );

        let header_bar = div()
            .w_full()
            .pt(px(8.))
            .pr(px(6.))
            .pb(px(10.))
            .pl(px(14.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(icon_spark(look.accent))
            .child(
                div()
                    .flex_none()
                    .text_size(px(13.5))
                    .line_height(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .when(!narrow, |d| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(hint_text),
                )
            })
            .when(narrow, |d| d.child(div().flex_1()))
            .child(auto_switch);

        // --- Left lane: Unassigned pile ---
        let mut pile_list = div()
            .id(ElementId::from((self.id.clone(), "pile-list")))
            .w_full()
            .role(Role::List)
            .aria_label("Unassigned tasks")
            .flex()
            .flex_col()
            .gap(px(6.));

        if unassigned.is_empty() {
            pile_list = pile_list.child(
                div()
                    .w_full()
                    .min_h(px(52.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child("Everything is handed out"),
            );
        } else {
            for task in &unassigned {
                let is_picked = active_picked_id.as_ref() == Some(&task.id);
                let task_focus = state.update(cx, |s, cx| s.task_focus(&task.id, cx));
                let task_focus_click = task_focus.clone();
                let st_click = state.clone();
                let st_key = state.clone();
                let tid_click = task.id.clone();
                let tid_key = task.id.clone();

                let mut meta_row = div().flex().items_center().gap(px(6.)).min_w_0();

                if !task.tools.is_empty() {
                    let mut icons_box = div().flex().items_center().gap(px(4.)).flex_none();
                    for &tool in task.tools.iter().take(MAX_TASK_TOOLS) {
                        icons_box = icons_box.child(icon_brand_el(tool, look.dark, px(12.)));
                    }
                    meta_row = meta_row.child(icons_box);
                }

                meta_row = meta_row.child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(format!("~{}", format_estimate_long(task.estimate))),
                );

                let task_card = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("task-{}", task.id),
                    )))
                    .role(Role::Button)
                    .aria_label(task.title.clone())
                    .test_support()
                    .track_focus(&task_focus)
                    .w_full()
                    .pt(px(10.))
                    .pr(px(12.))
                    .pb(px(10.))
                    .pl(px(8.))
                    .rounded(px(12.))
                    .bg(if is_picked { look.target_bg } else { look.card })
                    .shadow(if is_picked {
                        look.target_shadow.clone()
                    } else {
                        look.shadow.clone()
                    })
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        task_focus_click.focus(window, cx);
                        st_click.update(cx, |s, cx| {
                            if s.picked_task_id.as_ref() == Some(&tid_click) {
                                s.picked_task_id = None;
                                s.hovered_agent_id = None;
                            } else {
                                s.picked_task_id = Some(tid_click.clone());
                            }
                            cx.notify();
                        });
                    })
                    .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                        let key = ev.keystroke.key.as_str();
                        if key == "enter" || key == "space" || key == " " {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                if s.picked_task_id.as_ref() == Some(&tid_key) {
                                    s.picked_task_id = None;
                                    s.hovered_agent_id = None;
                                } else {
                                    s.picked_task_id = Some(tid_key.clone());
                                }
                                cx.notify();
                            });
                        } else if key == "escape" {
                            st_key.update(cx, |s, cx| {
                                if s.picked_task_id.is_some() {
                                    s.picked_task_id = None;
                                    s.hovered_agent_id = None;
                                    cx.notify();
                                }
                            });
                        }
                    })
                    .child(div().mt(px(3.)).flex_none().child(icon_grip(look.faint)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(task.title.clone()),
                            )
                            .child(meta_row),
                    );

                pile_list = pile_list.child(task_card);
            }
        }

        let st_unassign = state.clone();
        let cb_unassign = self.on_assign.clone();
        let mut pile = div()
            .id(ElementId::from((self.id.clone(), "pile")))
            .p(px(6.))
            .pt(px(10.))
            .rounded(px(14.))
            .bg(look.lane)
            .flex()
            .flex_col()
            .gap(px(6.))
            .on_click(move |_, window, cx| {
                let picked_assigned = st_unassign.read(cx).picked_task_id.clone();
                if let Some(pid) = picked_assigned {
                    if let Some(cb) = &cb_unassign {
                        cb(pid.as_ref(), None, window, cx);
                    }
                    st_unassign.update(cx, |s, cx| {
                        if !is_controlled_assign {
                            s.assigned_overrides.insert(pid.clone(), None);
                        }
                        s.picked_task_id = None;
                        s.hovered_agent_id = None;
                        cx.notify();
                    });
                }
            })
            .child(
                div()
                    .px(px(6.))
                    .pb(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child("Unassigned"),
                    )
                    .child(
                        div()
                            .min_w(px(16.))
                            .h(px(16.))
                            .px(px(4.))
                            .rounded(px(4.))
                            .bg(look.card)
                            .shadow(look.shadow.clone())
                            .flex()
                            .items_center()
                            .justify_center()
                            .font(tnum_medium.clone())
                            .text_size(px(10.))
                            .line_height(px(12.))
                            .text_color(look.text)
                            .child(unassigned.len().to_string()),
                    ),
            )
            .child(pile_list);

        if narrow {
            pile = pile.mt(px(12.)).mx(px(12.));
        } else {
            pile = pile
                .w(PILE_WIDTH)
                .flex_none()
                .mt(px(12.))
                .mb(px(12.))
                .ml(px(12.));
        }

        // --- Right section: Agents ---
        let mut agents_list = div()
            .id(ElementId::from((self.id.clone(), "agents-list")))
            .w_full()
            .role(Role::List)
            .aria_label("Agents")
            .flex()
            .flex_col()
            .gap(px(4.));

        for agent in &self.agents {
            let agent_tasks: Vec<&DelegateTask> = effective_tasks
                .iter()
                .filter(|t| t.agent_id.as_ref() == Some(&agent.id))
                .collect();

            let is_target = target_agent_id.as_ref() == Some(&agent.id);
            let agent_preview = if is_target { preview_task } else { None };
            let until_ms = busy_until_ms(agent, &agent_tasks, agent_preview, now_ms);

            let avatar_el: AnyElement = if let Some(icon) = agent.avatar {
                div()
                    .flex_none()
                    .size(px(30.))
                    .rounded_full()
                    .bg(look.card)
                    .shadow(look.shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon_brand_el(icon, look.dark, px(15.)))
                    .into_any_element()
            } else {
                div()
                    .flex_none()
                    .size(px(30.))
                    .rounded_full()
                    .bg(look.fill)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.5))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.ink)
                    .child(agent_initials(&agent.name))
                    .into_any_element()
            };

            let mut who_sub = div().flex().items_center().gap(px(6.)).min_w_0();
            if let Some(model) = &agent.model {
                who_sub = who_sub.child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(model.clone()),
                );
            }
            if let Some(rate) = agent.rate
                && rate > 0.0
            {
                who_sub = who_sub.child(
                    div()
                        .flex_none()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.faint)
                        .whitespace_nowrap()
                        .child(format!("{}/min", format_usd(rate))),
                );
            }

            let has_sub = agent.model.is_some() || agent.rate.is_some_and(|r| r > 0.0);
            let who_col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(13.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(agent.name.clone()),
                )
                .when(has_sub, |d| d.child(who_sub));

            let preview_cost_el = agent_preview.and_then(|pt| {
                let rate = agent.rate.filter(|r| *r > 0.0)?;
                let delta = rate * pt.estimate.max(0.0);
                (delta > 0.0).then(|| {
                    div()
                        .flex_none()
                        .font(tnum_medium.clone())
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(look.brand_fg)
                        .whitespace_nowrap()
                        .child(format!("+{}", format_usd(delta)))
                })
            });

            let status_pill: AnyElement = if let (Some(pt), Some(ts)) = (agent_preview, until_ms) {
                div()
                    .flex_none()
                    .h(px(22.))
                    .px(px(9.))
                    .rounded_full()
                    .bg(look.card)
                    .shadow(look.shadow.clone())
                    .flex()
                    .items_center()
                    .font(tnum_medium.clone())
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(look.brand_fg)
                    .whitespace_nowrap()
                    .child(format!(
                        "+{} until {}",
                        format_estimate_short(pt.estimate),
                        format_busy_time(ts, now_ms),
                    ))
                    .into_any_element()
            } else if let Some(ts) = until_ms {
                div()
                    .flex_none()
                    .h(px(22.))
                    .px(px(9.))
                    .rounded_full()
                    .bg(look.fill)
                    .flex()
                    .items_center()
                    .font(tnum_medium.clone())
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(look.text)
                    .whitespace_nowrap()
                    .child(format!("Busy until {}", format_busy_time(ts, now_ms)))
                    .into_any_element()
            } else {
                div()
                    .flex_none()
                    .h(px(22.))
                    .px(px(9.))
                    .rounded_full()
                    .bg(look.ok_bg)
                    .flex()
                    .items_center()
                    .font(tnum_medium.clone())
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(look.ok_fg)
                    .whitespace_nowrap()
                    .child("Free")
                    .into_any_element()
            };

            let load_area = div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .when_some(preview_cost_el, |d, c| d.child(c))
                .child(status_pill);

            let chips_row = (!agent_tasks.is_empty()).then(|| {
                let mut row = div()
                    .w_full()
                    .pl(px(42.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.));

                for (idx, task) in agent_tasks.iter().take(MAX_VISIBLE_CHIPS).enumerate() {
                    let is_running = idx == 0;
                    if is_running {
                        let mut sp = Spinner::new().size(px(12.)).color(look.brand_fg);
                        if let Some(d) = pin.freeze {
                            sp = sp.freeze_motion_at(d);
                        }
                        row = row.child(
                            div()
                                .h(px(26.))
                                .pl(px(7.))
                                .pr(px(10.))
                                .rounded_full()
                                .bg(look.brand_bg)
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(sp)
                                .child(
                                    div()
                                        .max_w(px(150.))
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.brand_fg)
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .child(task.title.clone()),
                                ),
                        );
                    } else {
                        let mut chip = div()
                            .h(px(26.))
                            .pl(if task.tools.is_empty() {
                                px(10.)
                            } else {
                                px(7.)
                            })
                            .pr(px(10.))
                            .rounded_full()
                            .bg(look.card)
                            .shadow(look.shadow.clone())
                            .flex()
                            .items_center()
                            .gap(px(6.));

                        if !task.tools.is_empty() {
                            let mut tbox = div().flex().items_center().gap(px(3.)).flex_none();
                            for &tool in task.tools.iter().take(MAX_TASK_TOOLS) {
                                tbox = tbox.child(icon_brand_el(tool, look.dark, px(12.)));
                            }
                            chip = chip.child(tbox);
                        }

                        chip = chip.child(
                            div()
                                .max_w(px(150.))
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.text)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(task.title.clone()),
                        );

                        row = row.child(chip);
                    }
                }

                if agent_tasks.len() > MAX_VISIBLE_CHIPS {
                    let overflow = &agent_tasks[MAX_VISIBLE_CHIPS..];
                    let extra_count = overflow.len();
                    let mut lines: Vec<String> = overflow
                        .iter()
                        .take(MAX_TOOLTIP_OVERFLOW)
                        .map(|t| t.title.to_string())
                        .collect();
                    if extra_count > MAX_TOOLTIP_OVERFLOW {
                        lines.push(format!("+{} more", extra_count - MAX_TOOLTIP_OVERFLOW));
                    }
                    let tip_text = lines.join("\n");

                    let more_chip = div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("more-{}", agent.id),
                        )))
                        .role(Role::Button)
                        .aria_label(format!("{extra_count} more queued tasks"))
                        .test_support()
                        .h(px(26.))
                        .px(px(8.))
                        .rounded_full()
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .flex()
                        .items_center()
                        .font(tnum_medium.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.text)
                        .child(format!("+{extra_count}"));

                    let tip = Tooltip::new(ElementId::from((
                        self.id.clone(),
                        format!("more-tip-{}", agent.id),
                    )))
                    .content(tip_text)
                    .child(more_chip);

                    row = row.child(tip);
                }

                row
            });

            let agent_focus = state.update(cx, |s, cx| s.agent_focus(&agent.id, cx));
            let agent_focus_click = agent_focus.clone();
            let st_hover = state.clone();
            let st_click = state.clone();
            let st_key = state.clone();
            let cb_click = self.on_assign.clone();
            let cb_key = self.on_assign.clone();
            let aid_hover = agent.id.clone();
            let aid_click = agent.id.clone();
            let aid_key = agent.id.clone();
            let wash_bg = look.wash;

            let agent_row = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("agent-{}", agent.id),
                )))
                .role(Role::Button)
                .aria_label(agent.name.clone())
                .test_support()
                .track_focus(&agent_focus)
                .w_full()
                .p(px(10.))
                .rounded(px(12.))
                .when(is_target, |d| d.bg(look.target_bg))
                .when(!is_target, |d| d.hover(move |s| s.bg(wash_bg)))
                .flex()
                .flex_col()
                .gap(px(8.))
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |over, _, cx| {
                    st_hover.update(cx, |s, cx| {
                        if s.picked_task_id.is_none() {
                            return;
                        }
                        if *over {
                            if s.hovered_agent_id.as_ref() != Some(&aid_hover) {
                                s.hovered_agent_id = Some(aid_hover.clone());
                                cx.notify();
                            }
                        } else if s.hovered_agent_id.as_ref() == Some(&aid_hover) {
                            s.hovered_agent_id = None;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    agent_focus_click.focus(window, cx);
                    let picked = st_click.read(cx).picked_task_id.clone();
                    if let Some(pid) = picked {
                        if let Some(cb) = &cb_click {
                            cb(pid.as_ref(), Some(aid_click.as_ref()), window, cx);
                        }
                        st_click.update(cx, |s, cx| {
                            if !is_controlled_assign {
                                s.assigned_overrides
                                    .insert(pid.clone(), Some(aid_click.clone()));
                            }
                            s.picked_task_id = None;
                            s.hovered_agent_id = None;
                            cx.notify();
                        });
                    }
                })
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let key = ev.keystroke.key.as_str();
                    if key == "enter" || key == "space" || key == " " {
                        let picked = st_key.read(cx).picked_task_id.clone();
                        if let Some(pid) = picked {
                            cx.stop_propagation();
                            if let Some(cb) = &cb_key {
                                cb(pid.as_ref(), Some(aid_key.as_ref()), window, cx);
                            }
                            st_key.update(cx, |s, cx| {
                                if !is_controlled_assign {
                                    s.assigned_overrides
                                        .insert(pid.clone(), Some(aid_key.clone()));
                                }
                                s.picked_task_id = None;
                                s.hovered_agent_id = None;
                                cx.notify();
                            });
                        }
                    }
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(12.))
                        .child(avatar_el)
                        .child(who_col)
                        .child(load_area),
                )
                .when_some(chips_row, |d, chips| d.child(chips));

            agents_list = agents_list.child(agent_row);
        }

        let agents_section = div()
            .flex_1()
            .min_w_0()
            .pt(px(14.))
            .pr(px(12.))
            .pb(px(12.))
            .pl(px(12.))
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .w_full()
                    .px(px(10.))
                    .pb(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child("Agents"),
                    )
                    .when(total_queue_cost > 0.0, |d| {
                        d.child(
                            div()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .whitespace_nowrap()
                                .child(format!("{} in queues", format_usd(total_queue_cost))),
                        )
                    }),
            )
            .child(agents_list);

        let card_body = if narrow {
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(pile)
                .child(agents_section)
        } else {
            div()
                .w_full()
                .flex()
                .flex_row()
                .items_stretch()
                .child(pile)
                .child(agents_section)
        };

        let card = div()
            .w_full()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.shadow.clone())
            .overflow_hidden()
            .child(card_body);

        let st_measure = state;
        let measure_overlay = canvas(
            move |b, window, cx| {
                if b.size.width > px(0.) {
                    let prev = st_measure.read(cx).root_width.get();
                    if (prev - b.size.width).abs() > px(0.5) {
                        let was_narrow = prev <= NARROW_BP;
                        let now_narrow = b.size.width <= NARROW_BP;
                        st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                        if was_narrow != now_narrow {
                            window.request_animation_frame();
                        }
                    }
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .line_height(px(20.))
            .text_color(look.ink)
            .flex()
            .flex_col();

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(header_bar)
            .child(card)
    }
}

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn icon_spark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(7., 1.0));
            pb.cubic_bezier_to(p(13.0, 7.), p(7.5, 5.4), p(8.6, 6.5));
            pb.cubic_bezier_to(p(7., 13.0), p(8.6, 7.5), p(7.5, 8.6));
            pb.cubic_bezier_to(p(1.0, 7.), p(6.5, 8.6), p(5.4, 7.5));
            pb.cubic_bezier_to(p(7., 1.0), p(5.4, 6.5), p(6.5, 5.4));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_grip(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * (0.95 / 12.0);
            for &x in &[4.0_f32, 8.0] {
                for &y in &[2.5_f32, 6.0, 9.5] {
                    paint_circle(p_box(b, 12., x, y), r, color, window);
                }
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_brand_el(icon: DelegateIcon, dark: bool, sz: Pixels) -> AnyElement {
    let image = brand_icon_image(icon, dark);
    img(ImageSource::Render(image))
        .flex_none()
        .size(sz)
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}
