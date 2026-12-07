//! riff-uiux `AgentCheckpoints`: branching run checkpoint timeline with
//! lane-layout rail, live-path highlighting, tool icons, status badges,
//! hover/focus rewind action, and keyboard row navigation.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    Hsla, ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ObjectFit,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, TextRun,
    Window, canvas, div, font, img, point, prelude::FluentBuilder as _, px, size,
};

use crate::paint::{format_grouped, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
pub use style::CheckpointToolIcon;
use style::{
    LANE_STEP, LANE_X0, LIST_PAD_TOP, LIST_PAD_Y, Look, MAX_LIST_H, NARROW_BP, ROW_H,
    SHIMMER_PERIOD_MS, tool_icon_image,
};

/// Execution status of a [`Checkpoint`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CheckpointStatus {
    Running,
    #[default]
    Done,
    Failed,
    Stopped,
}

/// One node in [`AgentCheckpoints`].
#[derive(Clone, Debug, PartialEq)]
pub struct Checkpoint {
    pub id: SharedString,
    pub title: SharedString,
    pub icon: Option<CheckpointToolIcon>,
    pub parent: Option<SharedString>,
    pub status: CheckpointStatus,
    pub at: Option<f64>,
    pub files: Option<u32>,
    pub cost: Option<f64>,
}

impl Checkpoint {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            parent: None,
            status: CheckpointStatus::Done,
            at: None,
            files: None,
            cost: None,
        }
    }

    pub fn icon(mut self, icon: CheckpointToolIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn parent(mut self, parent: impl Into<SharedString>) -> Self {
        self.parent = Some(parent.into());
        self
    }

    pub fn status(mut self, status: CheckpointStatus) -> Self {
        self.status = status;
        self
    }

    pub fn at(mut self, ms: f64) -> Self {
        self.at = Some(ms);
        self
    }

    pub fn files(mut self, count: u32) -> Self {
        self.files = Some(count);
        self
    }

    pub fn cost(mut self, usd: f64) -> Self {
        self.cost = Some(usd);
        self
    }
}

pub type RewindHandler = Rc<dyn Fn(&Checkpoint, &mut Window, &mut App) + 'static>;
pub type TimeFormatter = Rc<dyn Fn(f64) -> String + 'static>;
pub type CostFormatter = Rc<dyn Fn(f64) -> String + 'static>;

/// Formats elapsed milliseconds as `m:ss` or `h:mm:ss`.
pub fn format_time(ms: f64) -> String {
    let clamped = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
    let t = (clamped / 1000.0).round() as u64;
    if t >= 3600 {
        let h = t / 3600;
        let m = (t % 3600) / 60;
        let s = t % 60;
        format!("{h}:{m:02}:{s:02}")
    } else {
        let m = t / 60;
        let s = t % 60;
        format!("{m}:{s:02}")
    }
}

/// Formats a USD cost (`<$0.01` for small non-zero amounts, else `$x.xx` with commas).
pub fn format_cost(v: f64) -> String {
    if !v.is_finite() {
        return "$0.00".to_owned();
    }
    let sign = if v < 0.0 { "-" } else { "" };
    let abs = v.abs();
    if v != 0.0 && abs < 0.005 {
        return format!("{sign}<$0.01");
    }
    let cents = (abs * 100.0).round() as u64;
    let whole = cents / 100;
    let frac = cents % 100;
    format!("{sign}${}.{frac:02}", format_grouped(whole))
}

/// Formats `"{n} {word}"` or `"{n} {word}s"`.
pub fn plural(n: usize, word: &str) -> String {
    if n == 1 {
        format!("{n} {word}")
    } else {
        format!("{n} {word}s")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LayoutNode {
    pub cp: Checkpoint,
    pub row: usize,
    pub lane: usize,
    pub from: Option<usize>,
    pub from_lane: Option<usize>,
    pub attempt: Option<usize>,
}

#[derive(Clone, Debug)]
pub(crate) struct LaneLayout {
    pub nodes: Vec<LayoutNode>,
    pub num_lanes: usize,
    pub attempts: usize,
}

/// Assigns each checkpoint to a rail lane and computes branch attempt numbers,
/// matching upstream `m(e)` verbatim.
pub(crate) fn layout_lanes(checkpoints: &[Checkpoint]) -> LaneLayout {
    if checkpoints.is_empty() {
        return LaneLayout {
            nodes: Vec::new(),
            num_lanes: 1,
            attempts: 0,
        };
    }

    let mut first_idx: HashMap<SharedString, usize> = HashMap::with_capacity(checkpoints.len());
    for (i, cp) in checkpoints.iter().enumerate() {
        first_idx.entry(cp.id.clone()).or_insert(i);
    }

    let mut lane_last_row: Vec<usize> = Vec::new();
    let mut branched_parents: HashSet<SharedString> = HashSet::new();
    let mut attempt_num: usize = 1;
    let mut nodes: Vec<LayoutNode> = Vec::with_capacity(checkpoints.len());

    let alloc_free_lane = |lane_last_row: &mut Vec<usize>, min_row: usize| -> usize {
        for (l, &last) in lane_last_row.iter().enumerate() {
            if last < min_row {
                return l;
            }
        }
        let l = lane_last_row.len();
        lane_last_row.push(0);
        l
    };

    for (s, cp) in checkpoints.iter().enumerate() {
        let parent_node = cp
            .parent
            .as_ref()
            .and_then(|pid| first_idx.get(pid).copied())
            .filter(|&pidx| pidx < s)
            .map(|pidx| &nodes[pidx]);

        let (lane, from, from_lane, attempt) = if let Some(p) = parent_node {
            let p_id = p.cp.id.clone();
            let p_row = p.row;
            let p_lane = p.lane;
            let (lane, attempt) =
                if !branched_parents.contains(&p_id) && lane_last_row[p_lane] == p_row {
                    (p_lane, None)
                } else {
                    let l = alloc_free_lane(&mut lane_last_row, p_row);
                    let att = if s > 0 {
                        attempt_num += 1;
                        Some(attempt_num)
                    } else {
                        None
                    };
                    (l, att)
                };
            branched_parents.insert(p_id);
            (lane, Some(p_row), Some(p_lane), attempt)
        } else {
            let l = alloc_free_lane(&mut lane_last_row, s);
            let att = if s > 0 {
                attempt_num += 1;
                Some(attempt_num)
            } else {
                None
            };
            (l, None, None, att)
        };

        lane_last_row[lane] = s;
        nodes.push(LayoutNode {
            cp: cp.clone(),
            row: s,
            lane,
            from,
            from_lane,
            attempt,
        });
    }

    LaneLayout {
        nodes,
        num_lanes: lane_last_row.len().max(1),
        attempts: attempt_num,
    }
}

pub(crate) fn compute_live_rows(
    nodes: &[LayoutNode],
    head: Option<&SharedString>,
) -> (Option<usize>, HashSet<usize>) {
    if nodes.is_empty() {
        return (None, HashSet::new());
    }
    let head_row = head
        .and_then(|h| nodes.iter().position(|n| &n.cp.id == h))
        .unwrap_or(nodes.len() - 1);
    let mut live = HashSet::new();
    let mut cur = Some(head_row);
    while let Some(r) = cur {
        if !live.insert(r) {
            break;
        }
        cur = nodes[r].from;
    }
    (Some(head_row), live)
}

pub(crate) fn gutter_width(num_lanes: usize) -> f32 {
    LANE_X0 + (num_lanes.saturating_sub(1) as f32) * LANE_STEP + 16.0
}

fn shared_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

struct CheckpointsState {
    hovered_row: Option<usize>,
    measured_width: Cell<Pixels>,
    focus_handles: Vec<FocusHandle>,
}

/// Branching agent checkpoint timeline with rewind support.
#[derive(IntoElement)]
pub struct AgentCheckpoints {
    id: ElementId,
    checkpoints: Vec<Checkpoint>,
    head: Option<SharedString>,
    on_rewind: Option<RewindHandler>,
    task: Option<SharedString>,
    format_time: Option<TimeFormatter>,
    format_cost: Option<CostFormatter>,
    title: SharedString,
    width: Option<Pixels>,
    freeze_at: Option<Duration>,
    pin_hover_row: Option<usize>,
}

impl AgentCheckpoints {
    pub fn new(
        id: impl Into<ElementId>,
        checkpoints: impl IntoIterator<Item = Checkpoint>,
    ) -> Self {
        Self {
            id: id.into(),
            checkpoints: checkpoints.into_iter().collect(),
            head: None,
            on_rewind: None,
            task: None,
            format_time: None,
            format_cost: None,
            title: "Checkpoints".into(),
            width: None,
            freeze_at: None,
            pin_hover_row: None,
        }
    }

    pub fn head(mut self, head: impl Into<SharedString>) -> Self {
        self.head = Some(head.into());
        self
    }

    pub fn on_rewind(
        mut self,
        handler: impl Fn(&Checkpoint, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_rewind = Some(Rc::new(handler));
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        self.task = Some(task.into());
        self
    }

    pub fn format_time(mut self, fmt: impl Fn(f64) -> String + 'static) -> Self {
        self.format_time = Some(Rc::new(fmt));
        self
    }

    pub fn format_cost(mut self, fmt: impl Fn(f64) -> String + 'static) -> Self {
        self.format_cost = Some(Rc::new(fmt));
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }

    #[doc(hidden)]
    pub fn pin_hover_row(mut self, row: usize) -> Self {
        self.pin_hover_row = Some(row);
        self
    }
}

impl RenderOnce for AgentCheckpoints {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_w = self.width.unwrap_or(px(580.));
        let count = self.checkpoints.len();

        let state: Entity<CheckpointsState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                CheckpointsState {
                    hovered_row: None,
                    measured_width: Cell::new(init_w),
                    focus_handles: Vec::new(),
                }
            });

        let (hovered_row, measured_width, focus_handles) = state.update(cx, |s, cx| {
            while s.focus_handles.len() < count {
                s.focus_handles.push(cx.focus_handle());
            }
            s.focus_handles.truncate(count);
            (
                s.hovered_row,
                s.measured_width.get(),
                s.focus_handles.clone(),
            )
        });

        let width_now = self.width.unwrap_or(measured_width);
        let narrow = width_now <= NARROW_BP;

        let layout = layout_lanes(&self.checkpoints);
        let (head_row, live_rows) = compute_live_rows(&layout.nodes, self.head.as_ref());
        let gutter = gutter_width(layout.num_lanes);

        let has_cost = self.checkpoints.iter().any(|c| c.cost.is_some());
        let total_cost: f64 = self.checkpoints.iter().filter_map(|c| c.cost).sum();
        let fmt_time = |ms: f64| -> String {
            if let Some(f) = &self.format_time {
                f(ms)
            } else {
                format_time(ms)
            }
        };
        let fmt_cost = |v: f64| -> String {
            if let Some(f) = &self.format_cost {
                f(v)
            } else {
                format_cost(v)
            }
        };

        let mut summary = plural(count, "checkpoint");
        if layout.attempts > 1 {
            summary.push_str(&format!(" · {} attempts", layout.attempts));
        }
        if has_cost {
            summary.push_str(&format!(" · {}", fmt_cost(total_cost)));
        }

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let any_running = self
            .checkpoints
            .iter()
            .any(|c| c.status == CheckpointStatus::Running);
        let reduce_motion = cx.reduce_motion();
        let shimmer_phase = if !any_running || reduce_motion {
            None
        } else if let Some(at) = self.freeze_at {
            if at == Duration::ZERO {
                None
            } else {
                Some(((at.as_secs_f32() * 1000.0) % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS)
            }
        } else {
            window.request_animation_frame();
            Some(
                ((shared_epoch().elapsed().as_secs_f32() * 1000.0) % SHIMMER_PERIOD_MS)
                    / SHIMMER_PERIOD_MS,
            )
        };

        let head_el = div()
            .w_full()
            .pt(px(8.))
            .px(px(10.))
            .pb(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon_branch_mark(look.accent))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .whitespace_nowrap()
                    .child(self.title.clone()),
            )
            .when(!narrow, |d| {
                d.when_some(self.task.clone(), |d, task| {
                    d.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(look.muted)
                            .child(task),
                    )
                })
            })
            .child(
                div()
                    .ml_auto()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(summary),
            );

        let body_el: AnyElement = if layout.nodes.is_empty() {
            div()
                .w_full()
                .rounded(look.list_radius)
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .py(px(28.))
                .px(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(look.muted)
                .child("No checkpoints yet")
                .into_any_element()
        } else {
            let total_h = LIST_PAD_Y + (layout.nodes.len() as f32) * ROW_H;
            let any_focused = focus_handles.iter().any(|fh| fh.is_focused(window));

            // Prepare rail painting data
            #[derive(Clone, Copy)]
            struct EdgeGeom {
                from_row: usize,
                from_lane: usize,
                to_row: usize,
                to_lane: usize,
                live: bool,
            }
            #[derive(Clone, Copy)]
            struct DotGeom {
                row: usize,
                lane: usize,
                is_head: bool,
                live: bool,
            }
            let mut edges = Vec::new();
            let mut dots = Vec::with_capacity(layout.nodes.len());
            for node in &layout.nodes {
                let is_live = live_rows.contains(&node.row);
                let is_head = head_row == Some(node.row);
                if let (Some(fr), Some(fl)) = (node.from, node.from_lane) {
                    edges.push(EdgeGeom {
                        from_row: fr,
                        from_lane: fl,
                        to_row: node.row,
                        to_lane: node.lane,
                        live: is_live && live_rows.contains(&fr),
                    });
                }
                dots.push(DotGeom {
                    row: node.row,
                    lane: node.lane,
                    is_head,
                    live: is_live,
                });
            }

            let rail_link = look.link;
            let rail_idle = look.rail;
            let rail_head = look.head;
            let rail_dot = look.dot;
            let rail_card = look.card;

            let rail_overlay = div()
                .absolute()
                .top_0()
                .left_0()
                .w(px(gutter))
                .h(px(total_h))
                .child(
                    canvas(
                        |_, _, _| {},
                        move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                            let lane_x =
                                |l: usize| b.origin.x + px(LANE_X0 + (l as f32) * LANE_STEP);
                            let row_y = |r: usize| {
                                b.origin.y + px(LIST_PAD_TOP + (r as f32) * ROW_H + ROW_H * 0.5)
                            };

                            // Paint inactive edges first, then live edges on top.
                            for pass_live in [false, true] {
                                for edge in &edges {
                                    if edge.live != pass_live {
                                        continue;
                                    }
                                    let col = if edge.live { rail_link } else { rail_idle };
                                    let x1 = lane_x(edge.from_lane);
                                    let y1 = row_y(edge.from_row);
                                    let x2 = lane_x(edge.to_lane);
                                    let y2 = row_y(edge.to_row);
                                    let mut pb = PathBuilder::stroke(px(1.5));
                                    pb.move_to(point(x1, y1));
                                    if edge.from_lane == edge.to_lane {
                                        pb.line_to(point(x2, y2));
                                    } else {
                                        let o = y1 + px(ROW_H * 0.85);
                                        pb.cubic_bezier_to(
                                            point(x2, o),
                                            point(x1, y1 + px(16.0)),
                                            point(x2, o - px(14.4)),
                                        );
                                        pb.line_to(point(x2, y2));
                                    }
                                    if let Ok(path) = pb.build() {
                                        window.paint_path(path, col);
                                    }
                                    paint_circle(point(x1, y1), px(0.75), col, window);
                                    paint_circle(point(x2, y2), px(0.75), col, window);
                                }
                            }

                            // Paint dots over rail paths.
                            for dot in &dots {
                                let center = point(lane_x(dot.lane), row_y(dot.row));
                                if dot.is_head {
                                    // r=4.5, stroke 1.5 card bg
                                    paint_circle(center, px(5.25), rail_card, window);
                                    paint_circle(center, px(3.75), rail_head, window);
                                } else if dot.live {
                                    // r=3.5, stroke 1.5 card bg
                                    paint_circle(center, px(4.25), rail_card, window);
                                    paint_circle(center, px(2.75), rail_dot, window);
                                } else {
                                    // r=3.5, fill card bg, stroke 1.5 rail
                                    paint_circle(center, px(4.25), rail_idle, window);
                                    paint_circle(center, px(2.75), rail_card, window);
                                }
                            }
                        },
                    )
                    .size_full(),
                );

            let mut rows_col = div()
                .relative()
                .w_full()
                .py(px(LIST_PAD_TOP))
                .flex()
                .flex_col();

            for node in &layout.nodes {
                let row_idx = node.row;
                let cp = &node.cp;
                let is_head = head_row == Some(row_idx);
                let is_live = live_rows.contains(&row_idx);
                let fh = focus_handles[row_idx].clone();
                let is_focused = fh.is_focused(window);
                let is_hovered =
                    hovered_row == Some(row_idx) || self.pin_hover_row == Some(row_idx);
                let row_active = is_hovered || is_focused;
                let can_rewind = self.on_rewind.is_some() && !is_head;
                let show_rewind = can_rewind && row_active;
                let dim_opacity = if !is_live {
                    if row_active { 0.8 } else { 0.5 }
                } else {
                    1.0
                };
                let is_tab_stop = if any_focused {
                    is_focused
                } else {
                    head_row.unwrap_or(0) == row_idx
                };

                let name_color = if cp.status == CheckpointStatus::Stopped {
                    look.muted
                } else {
                    look.ink
                };

                let name_el: AnyElement =
                    if cp.status == CheckpointStatus::Running && shimmer_phase.is_some() {
                        running_shimmer_title(
                            cp.title.clone(),
                            theme.font_family.clone(),
                            name_color,
                            look.shine,
                            shimmer_phase.unwrap_or(0.0),
                        )
                    } else {
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(name_color)
                            .child(cp.title.clone())
                            .into_any_element()
                    };

                let mut left_group = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when(dim_opacity < 1.0, |d| d.opacity(dim_opacity));

                if let Some(icon) = cp.icon {
                    left_group = left_group.child(
                        div()
                            .flex_none()
                            .w(px(20.))
                            .h(px(20.))
                            .mr(px(-1.))
                            .rounded(px(6.))
                            .bg(look.card)
                            .shadow(look.icon_shadow.clone())
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                img(ImageSource::Render(tool_icon_image(icon, look.dark)))
                                    .flex_none()
                                    .w(px(12.))
                                    .h(px(12.))
                                    .object_fit(ObjectFit::Contain),
                            ),
                    );
                }

                left_group = left_group.child(name_el);

                if let Some(att) = node.attempt {
                    left_group = left_group.child(
                        div()
                            .flex_none()
                            .h(px(20.))
                            .px(px(8.))
                            .rounded_full()
                            .bg(look.chip)
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(16.))
                            .text_color(look.text)
                            .whitespace_nowrap()
                            .child(format!("Attempt {att}")),
                    );
                }

                if cp.status == CheckpointStatus::Failed {
                    left_group = left_group.child(
                        div()
                            .flex_none()
                            .h(px(20.))
                            .px(px(8.))
                            .rounded_full()
                            .bg(look.failed_bg)
                            .flex()
                            .items_center()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(16.))
                            .text_color(look.failed_ink)
                            .whitespace_nowrap()
                            .child("Failed"),
                    );
                }

                let right_el: AnyElement = if show_rewind {
                    let cb_rw = self.on_rewind.clone();
                    let cp_rw = cp.clone();
                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("rewind-{}", cp.id),
                        )))
                        .role(Role::Button)
                        .aria_label(SharedString::from(format!("Rewind to {}", cp.title)))
                        .ml_auto()
                        .flex_none()
                        .h(px(22.))
                        .pl(px(8.))
                        .pr(px(10.))
                        .rounded_full()
                        .bg(look.card)
                        .shadow(look.rewind_shadow.clone())
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(16.))
                        .text_color(look.ink)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            if let Some(cb) = &cb_rw {
                                cb(&cp_rw, window, cx);
                            }
                        })
                        .child(icon_rewind(look.ink))
                        .child("Rewind")
                        .test_support()
                        .into_any_element()
                } else {
                    let mut meta = div()
                        .ml_auto()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .font(tnum_font.clone())
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .when(dim_opacity < 1.0, |d| d.opacity(dim_opacity));

                    if cp.status == CheckpointStatus::Stopped {
                        meta = meta.child(
                            div()
                                .text_color(look.faint)
                                .whitespace_nowrap()
                                .child("Stopped"),
                        );
                    }

                    if !narrow && let Some(files) = cp.files {
                        meta = meta.child(
                            div()
                                .w(px(62.))
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .text_color(look.faint)
                                .whitespace_nowrap()
                                .child(icon_folder(look.muted))
                                .child(plural(files as usize, "file")),
                        );
                    }

                    if let Some(at) = cp.at {
                        meta = meta.child(
                            div()
                                .min_w(px(30.))
                                .flex()
                                .justify_end()
                                .whitespace_nowrap()
                                .child(fmt_time(at)),
                        );
                    }

                    meta.into_any_element()
                };

                let st_hov = state.clone();
                let handles_key = focus_handles.clone();
                let fh_click = fh.clone();
                let cb_key = self.on_rewind.clone();
                let cp_key = cp.clone();
                let total_rows = layout.nodes.len();

                let row_el = div()
                    .id(ElementId::from((self.id.clone(), format!("row-{}", cp.id))))
                    .role(Role::ListItem)
                    .aria_label(cp.title.clone())
                    .relative()
                    .w_full()
                    .h(px(ROW_H))
                    .pl(px(gutter))
                    .pr(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .track_focus(&fh.tab_index(0).tab_stop(is_tab_stop))
                    .on_hover(move |over, _, cx| {
                        st_hov.update(cx, |s, cx| {
                            if *over {
                                if s.hovered_row != Some(row_idx) {
                                    s.hovered_row = Some(row_idx);
                                    cx.notify();
                                }
                            } else if s.hovered_row == Some(row_idx) {
                                s.hovered_row = None;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(move |_, window, cx| {
                        fh_click.focus(window, cx);
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        match ev.keystroke.key.as_str() {
                            "down" => {
                                cx.stop_propagation();
                                let next = (row_idx + 1).min(total_rows - 1);
                                handles_key[next].focus(window, cx);
                            }
                            "up" => {
                                cx.stop_propagation();
                                let prev = row_idx.saturating_sub(1);
                                handles_key[prev].focus(window, cx);
                            }
                            "home" => {
                                cx.stop_propagation();
                                handles_key[0].focus(window, cx);
                            }
                            "end" => {
                                cx.stop_propagation();
                                handles_key[total_rows - 1].focus(window, cx);
                            }
                            "enter" | "space" if can_rewind => {
                                cx.stop_propagation();
                                if let Some(cb) = &cb_key {
                                    cb(&cp_key, window, cx);
                                }
                            }
                            _ => {}
                        }
                    })
                    .when(row_active, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top(px(2.))
                                .bottom(px(2.))
                                .left(px(6.))
                                .right(px(6.))
                                .rounded(px(8.))
                                .bg(look.hover),
                        )
                    })
                    .child(left_group)
                    .child(right_el)
                    .test_support();

                rows_col = rows_col.child(row_el);
            }

            rows_col = rows_col.child(rail_overlay);

            div()
                .id(ElementId::from((self.id.clone(), "list")))
                .role(Role::List)
                .aria_label(self.title.clone())
                .w_full()
                .rounded(look.list_radius)
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .max_h(px(MAX_LIST_H))
                .when(total_h > MAX_LIST_H, |d| d.overflow_y_scroll())
                .child(rows_col)
                .into_any_element()
        };

        let st_m = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_m.update(cx, |s, _| s.measured_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(head_el)
            .child(body_el)
            .test_support()
    }
}

fn running_shimmer_title(
    text: SharedString,
    family: SharedString,
    base: Hsla,
    shine: Hsla,
    phase: f32,
) -> AnyElement {
    let text_paint = text.clone();
    div()
        .relative()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_color(base)
        .child(text)
        .child(
            div().absolute().inset_0().child(
                canvas(
                    move |_, window, _| {
                        let f = font(family.clone());
                        let make = |alpha: f32| {
                            let mut c = shine;
                            c.a *= alpha;
                            window.text_system().shape_line(
                                text_paint.clone(),
                                px(14.),
                                &[TextRun {
                                    len: text_paint.len(),
                                    font: f.clone(),
                                    color: c,
                                    ..Default::default()
                                }],
                                None,
                            )
                        };
                        (make(0.35), make(0.75))
                    },
                    move |bounds: Bounds<Pixels>,
                          (soft, core): (ShapedLine, ShapedLine),
                          window: &mut Window,
                          cx| {
                        let w = f32::from(bounds.size.width).max(1.0);
                        let center = -0.35 * w + 1.7 * w * phase;
                        for (line, half) in [(&soft, 0.24 * w), (&core, 0.11 * w)] {
                            let clip = Bounds::new(
                                point(bounds.origin.x + px(center - half), bounds.origin.y),
                                size(px(half * 2.0), bounds.size.height),
                            );
                            window.with_content_mask(
                                Some(ContentMask { bounds: clip }),
                                |window| {
                                    let _ = line.paint(
                                        bounds.origin,
                                        px(20.),
                                        gpui_kit::TextAlign::Left,
                                        None,
                                        window,
                                        cx,
                                    );
                                },
                            );
                        }
                    },
                )
                .size_full(),
            ),
        )
        .into_any_element()
}

fn p_box(b: Bounds<Pixels>, x: f32, y: f32, vb: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / vb),
        b.origin.y + b.size.height * (y / vb),
    )
}

/// 16×16 branch SVG in `--ui-ack-accent`.
fn icon_branch_mark(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 16.0);
                    let stem_col = Hsla {
                        a: color.a * 0.45,
                        ..color
                    };
                    let sw = b.size.width * (1.5 / 16.0);
                    let mut stem = PathBuilder::stroke(sw);
                    stem.move_to(pt(5.0, 2.5));
                    stem.line_to(pt(5.0, 13.5));
                    if let Ok(p) = stem.build() {
                        window.paint_path(p, stem_col);
                    }
                    paint_circle(pt(5.0, 2.5), sw * 0.5, stem_col, window);
                    paint_circle(pt(5.0, 13.5), sw * 0.5, stem_col, window);

                    let mut fork = PathBuilder::stroke(sw);
                    fork.move_to(pt(5.0, 8.0));
                    fork.cubic_bezier_to(pt(8.2, 10.6), pt(5.0, 10.0), pt(6.6, 10.6));
                    fork.line_to(pt(9.0, 10.6));
                    if let Ok(p) = fork.build() {
                        window.paint_path(p, stem_col);
                    }
                    paint_circle(pt(9.0, 10.6), sw * 0.5, stem_col, window);

                    paint_circle(pt(5.0, 5.0), b.size.width * (2.25 / 16.0), color, window);
                    paint_circle(pt(11.25, 10.6), b.size.width * (2.25 / 16.0), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// 12×12 folder icon for the files metadata column.
fn icon_folder(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let mut pb = PathBuilder::stroke(b.size.width * (1.15 / 12.0));
                    pb.move_to(pt(1.5, 3.2));
                    pb.line_to(pt(1.5, 9.5));
                    pb.line_to(pt(10.5, 9.5));
                    pb.line_to(pt(10.5, 4.2));
                    pb.line_to(pt(6.2, 4.2));
                    pb.line_to(pt(5.0, 2.7));
                    pb.line_to(pt(2.0, 2.7));
                    pb.line_to(pt(1.5, 3.2));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// 12×12 counter-clockwise rewind icon.
fn icon_rewind(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.3 / 12.0);
                    let mut arc = PathBuilder::stroke(sw);
                    let steps = 20;
                    // Counter-clockwise arc from 135° around to 225° (starting at top-left)
                    let a0 = -2.35_f32;
                    let a1 = 2.35_f32;
                    for i in 0..=steps {
                        let a = a0 + (a1 - a0) * (i as f32 / steps as f32);
                        let p = pt(6.2 + 3.6 * a.cos(), 6.0 + 3.6 * a.sin());
                        if i == 0 {
                            arc.move_to(p);
                        } else {
                            arc.line_to(p);
                        }
                    }
                    if let Ok(p) = arc.build() {
                        window.paint_path(p, color);
                    }
                    let mut arrow = PathBuilder::stroke(sw);
                    arrow.move_to(pt(2.3, 2.2));
                    arrow.line_to(pt(2.3, 4.9));
                    arrow.line_to(pt(5.0, 4.9));
                    if let Ok(p) = arrow.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
