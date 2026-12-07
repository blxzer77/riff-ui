//! riff-uiux `AgentSequence`: multi-participant sequence diagram for an agent
//! run, showing lifelines, activation busy bars, labelled parallel/retry frames,
//! solid calls, dashed replies, self-call U-loops, and interactive detail cards.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, Font,
    FontWeight, Hsla, ImageSource, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ObjectFit, ParentElement as _, PathBuilder, Pixels, Point, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, TextRun, Window, canvas, deferred, div, font, img, point, px, relative,
    size,
};

use crate::paint::{mix, paint_circle, paint_rounded, tabular_figures, tracked_text_el};
use crate::theme::RiffTheme;
use style::{
    ARROW_Y, BOT_PAD, CARD_WIDTH, FRAME_FOOT, FRAME_HEAD, Look, NARROW_BP, ROW_H, SELF_H, TOP_PAD,
    agent_palette, logo_image,
};

pub type MessageSelectHandler = Rc<dyn Fn(Option<&SeqMessage>, &mut Window, &mut App) + 'static>;

/// Role category of a sequence diagram participant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeqParticipantKind {
    Person,
    #[default]
    Agent,
    Tool,
}

impl SeqParticipantKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Agent => "Agent",
            Self::Tool => "Tool",
        }
    }
}

/// Optional brand or custom logo for a tool participant.
#[derive(Clone)]
pub enum SeqLogo {
    GitHub,
    Vercel,
    Image(Arc<RenderImage>),
}

impl SeqLogo {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "github" => Some(Self::GitHub),
            "vercel" => Some(Self::Vercel),
            _ => None,
        }
    }
}

impl std::fmt::Debug for SeqLogo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GitHub => write!(f, "SeqLogo::GitHub"),
            Self::Vercel => write!(f, "SeqLogo::Vercel"),
            Self::Image(_) => write!(f, "SeqLogo::Image(..)"),
        }
    }
}

impl PartialEq for SeqLogo {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::GitHub, Self::GitHub) | (Self::Vercel, Self::Vercel) => true,
            (Self::Image(a), Self::Image(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

/// One vertical column participant in [`AgentSequence`].
#[derive(Clone, Debug, PartialEq)]
pub struct SeqParticipant {
    pub id: SharedString,
    pub name: SharedString,
    pub kind: SeqParticipantKind,
    pub logo: Option<SeqLogo>,
    pub color: Option<Hsla>,
    pub model: Option<SharedString>,
    pub description: Option<SharedString>,
}

impl SeqParticipant {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: SeqParticipantKind::Agent,
            logo: None,
            color: None,
            model: None,
            description: None,
        }
    }

    pub fn kind(mut self, kind: SeqParticipantKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn person(mut self) -> Self {
        self.kind = SeqParticipantKind::Person;
        self
    }

    pub fn agent(mut self) -> Self {
        self.kind = SeqParticipantKind::Agent;
        self
    }

    pub fn tool(mut self) -> Self {
        self.kind = SeqParticipantKind::Tool;
        self
    }

    pub fn logo(mut self, logo: SeqLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        let d = description.into();
        self.description = (!d.is_empty()).then_some(d);
        self
    }
}

/// Whether a [`SeqMessage`] is a solid call or dashed reply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeqMessageKind {
    #[default]
    Call,
    Reply,
}

/// Optional exceptional status of a [`SeqMessage`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeqMessageStatus {
    Failed,
    Waiting,
}

/// One directed message arrow between two participants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeqMessage {
    pub id: SharedString,
    pub from: SharedString,
    pub to: SharedString,
    pub label: SharedString,
    pub kind: SeqMessageKind,
    pub reply_to: Option<SharedString>,
    pub status: Option<SeqMessageStatus>,
    pub at: Option<u64>,
    pub frame: Option<SharedString>,
    pub detail: Option<SharedString>,
}

impl SeqMessage {
    pub fn new(
        id: impl Into<SharedString>,
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            from: from.into(),
            to: to.into(),
            label: label.into(),
            kind: SeqMessageKind::Call,
            reply_to: None,
            status: None,
            at: None,
            frame: None,
            detail: None,
        }
    }

    pub fn kind(mut self, kind: SeqMessageKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn reply(mut self) -> Self {
        self.kind = SeqMessageKind::Reply;
        self
    }

    pub fn reply_to(mut self, call_id: impl Into<SharedString>) -> Self {
        let r = call_id.into();
        self.reply_to = (!r.is_empty()).then_some(r);
        self
    }

    pub fn status(mut self, status: SeqMessageStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn failed(mut self) -> Self {
        self.status = Some(SeqMessageStatus::Failed);
        self
    }

    pub fn waiting(mut self) -> Self {
        self.status = Some(SeqMessageStatus::Waiting);
        self
    }

    pub fn at(mut self, ms: u64) -> Self {
        self.at = Some(ms);
        self
    }

    pub fn frame(mut self, frame: impl Into<SharedString>) -> Self {
        let f = frame.into();
        self.frame = (!f.is_empty()).then_some(f);
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }
}

/// Deterministic overrides for stories and snapshot tests.
#[derive(Clone, Debug, Default)]
pub struct AgentSequencePin {
    pub freeze: Option<Duration>,
    pub selected_message: Option<SharedString>,
    pub selected_participant: Option<SharedString>,
}

/// Formats elapsed milliseconds as `m:ss` or `h:mm:ss`.
pub fn format_time(ms: u64) -> String {
    let total = (ms as f64 / 1000.0).round() as u64;
    if total >= 3_600 {
        format!(
            "{}:{:02}:{:02}",
            total / 3_600,
            (total % 3_600) / 60,
            total % 60
        )
    } else {
        format!("{}:{:02}", total / 60, total % 60)
    }
}

/// Formats a duration in milliseconds (`420ms`, `1.8s`, `2m 05s`).
pub fn format_duration(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        let s = ((ms as f64 / 1000.0) * 10.0).round() / 10.0;
        let out = format!("{s:.1}");
        format!("{}s", out.strip_suffix(".0").unwrap_or(&out))
    } else {
        let total = ms / 1_000;
        format!("{}m {:02}s", total / 60, total % 60)
    }
}

/// Deterministic 3×3 participant pixel mark (all 9 lit for `Person`; symmetric 5+ lit for agents/tools).
pub fn pixel_mark(id: &str, kind: SeqParticipantKind) -> [bool; 9] {
    if kind == SeqParticipantKind::Person {
        return [true; 9];
    }
    let mut t: u32 = 0;
    for unit in id.encode_utf16() {
        t = t.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    for _ in 0..32 {
        t = t.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let bits = (t >> 16) & 0x3f;
        let mut grid = [false; 9];
        let mut lit = 0usize;
        for row in 0..3 {
            let side = ((bits >> (row * 2)) & 1) != 0;
            let mid = ((bits >> (row * 2 + 1)) & 1) != 0;
            grid[row * 3] = side;
            grid[row * 3 + 1] = mid;
            grid[row * 3 + 2] = side;
            lit += usize::from(side) * 2 + usize::from(mid);
        }
        if lit >= 5 {
            return grid;
        }
    }
    [true, false, true, false, true, false, true, false, true]
}

#[derive(Clone, Debug)]
pub(crate) struct RowLayout {
    pub msg_idx: usize,
    pub from_col: usize,
    pub to_col: usize,
    pub is_self: bool,
    pub top: f32,
    pub height: f32,
    pub arrow_y: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct FrameLayout {
    pub label: SharedString,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct BusyBar {
    pub col: usize,
    pub start_y: f32,
    pub end_y: f32,
    pub depth: usize,
    pub open: bool,
    pub duration_ms: Option<u64>,
}

#[derive(Clone, Debug)]
pub(crate) struct SequenceLayout {
    pub rows: Vec<RowLayout>,
    pub frames: Vec<FrameLayout>,
    pub busy_bars: Vec<BusyBar>,
    pub body_height: f32,
    pub reply_for_call: HashMap<SharedString, usize>,
    pub call_by_id: HashMap<SharedString, usize>,
}

/// Computes message row geometry, grouped frames, and nested busy bars.
pub(crate) fn compute_layout(
    participants: &[SeqParticipant],
    messages: &[SeqMessage],
) -> SequenceLayout {
    let col_by_id: HashMap<&str, usize> = participants
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.as_ref(), i))
        .collect();

    let valid_indices: Vec<(usize, usize, usize)> = messages
        .iter()
        .enumerate()
        .filter_map(|(i, m)| {
            let fc = *col_by_id.get(m.from.as_ref())?;
            let tc = *col_by_id.get(m.to.as_ref())?;
            Some((i, fc, tc))
        })
        .collect();

    let mut rows = Vec::with_capacity(valid_indices.len());
    let mut frames: Vec<FrameLayout> = Vec::new();
    let mut open_frame: Option<(SharedString, f32)> = None;
    let mut y = TOP_PAD;

    for (msg_idx, from_col, to_col) in valid_indices {
        let msg = &messages[msg_idx];
        let cur_frame = msg.frame.as_ref().filter(|s| !s.is_empty());

        let same_as_open = match (&open_frame, cur_frame) {
            (Some((open_lbl, _)), Some(cur)) => open_lbl == cur,
            _ => false,
        };

        if !same_as_open {
            if let Some((lbl, ftop)) = open_frame.take() {
                y += FRAME_FOOT;
                frames.push(FrameLayout {
                    label: lbl,
                    top: ftop,
                    bottom: y,
                });
            }
            if let Some(cur) = cur_frame {
                let ftop = y;
                y += FRAME_HEAD;
                open_frame = Some((cur.clone(), ftop));
            }
        }

        let is_self = from_col == to_col;
        let height = if is_self { SELF_H } else { ROW_H };
        rows.push(RowLayout {
            msg_idx,
            from_col,
            to_col,
            is_self,
            top: y,
            height,
            arrow_y: y + ARROW_Y,
        });
        y += height;
    }

    if let Some((lbl, ftop)) = open_frame.take() {
        y += FRAME_FOOT;
        frames.push(FrameLayout {
            label: lbl,
            top: ftop,
            bottom: y,
        });
    }

    let body_height = if rows.is_empty() {
        116.0
    } else {
        (y + BOT_PAD).max(80.0)
    };

    let mut call_by_id: HashMap<SharedString, usize> = HashMap::new();
    let mut reply_for_call: HashMap<SharedString, usize> = HashMap::new();
    for (ri, r) in rows.iter().enumerate() {
        let m = &messages[r.msg_idx];
        call_by_id.insert(m.id.clone(), ri);
        if let Some(target) = &m.reply_to {
            reply_for_call.entry(target.clone()).or_insert(ri);
        }
    }

    let mut busy_bars: Vec<BusyBar> = Vec::new();
    for r in &rows {
        let m = &messages[r.msg_idx];
        if m.kind == SeqMessageKind::Reply || r.is_self {
            continue;
        }
        let col = r.to_col;
        let start_y = r.arrow_y;
        let (end_y, open, duration_ms) = if let Some(&reply_ri) = reply_for_call.get(&m.id) {
            let reply_row = &rows[reply_ri];
            let reply_msg = &messages[reply_row.msg_idx];
            let dur = match (m.at, reply_msg.at) {
                (Some(a), Some(b)) if b >= a => Some(b - a),
                _ => None,
            };
            (reply_row.arrow_y.max(start_y + 6.0), false, dur)
        } else {
            (body_height.max(r.top + 20.0) + 4.0, true, None)
        };

        let depth = busy_bars
            .iter()
            .filter(|b| b.col == col && b.start_y <= start_y && b.end_y > start_y)
            .count()
            .min(3);

        busy_bars.push(BusyBar {
            col,
            start_y,
            end_y,
            depth,
            open,
            duration_ms,
        });
    }

    SequenceLayout {
        rows,
        frames,
        busy_bars,
        body_height,
        reply_for_call,
        call_by_id,
    }
}

struct SequenceState {
    selected_message: Option<SharedString>,
    selected_participant: Option<SharedString>,
    focused_row: Option<usize>,
    root_width: Cell<Pixels>,
    focus: FocusHandle,
}

impl SequenceState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            selected_message: None,
            selected_participant: None,
            focused_row: None,
            root_width: Cell::new(px(640.)),
            focus: cx.focus_handle(),
        }
    }
}

/// Interactive agent sequence diagram matching riff-uiux `AgentSequence`.
#[derive(IntoElement)]
pub struct AgentSequence {
    id: ElementId,
    participants: Vec<SeqParticipant>,
    messages: Vec<SeqMessage>,
    title: Option<SharedString>,
    running: bool,
    times: Option<bool>,
    width: Option<Pixels>,
    on_select: Option<MessageSelectHandler>,
    pin: Option<AgentSequencePin>,
}

impl AgentSequence {
    pub fn new(
        id: impl Into<ElementId>,
        participants: impl IntoIterator<Item = SeqParticipant>,
        messages: impl IntoIterator<Item = SeqMessage>,
    ) -> Self {
        Self {
            id: id.into(),
            participants: participants.into_iter().collect(),
            messages: messages.into_iter().collect(),
            title: None,
            running: true,
            times: None,
            width: None,
            on_select: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        self.title = (!t.is_empty()).then_some(t);
        self
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    pub fn times(mut self, times: bool) -> Self {
        self.times = Some(times);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&SeqMessage>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: AgentSequencePin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for AgentSequence {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = theme.mode.is_dark();
        let pin = self.pin.clone().unwrap_or_default();
        let _ = pin.freeze;

        let state: Entity<SequenceState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                SequenceState::new(cx)
            });

        let (st_msg, st_part, focused_row, measured_w, focus) = {
            let s = state.read(cx);
            (
                s.selected_message.clone(),
                s.selected_participant.clone(),
                s.focused_row,
                self.width.unwrap_or_else(|| s.root_width.get()),
                s.focus.clone(),
            )
        };

        let narrow = measured_w <= NARROW_BP;
        let selected_msg_id = pin.selected_message.or(st_msg);
        let selected_part_id = pin.selected_participant.or(st_part);

        let layout = compute_layout(&self.participants, &self.messages);
        let n_parts = self.participants.len();

        // Resolve participant colors
        let palette = agent_palette();
        let mut agent_seq = 0usize;
        let p_colors: Vec<Hsla> = self
            .participants
            .iter()
            .map(|p| match p.kind {
                SeqParticipantKind::Person => p.color.unwrap_or(look.person),
                SeqParticipantKind::Tool => p.color.unwrap_or(look.tool),
                SeqParticipantKind::Agent => {
                    let idx = agent_seq;
                    agent_seq += 1;
                    p.color.unwrap_or_else(|| {
                        if idx == 0 {
                            look.blue
                        } else {
                            palette[(idx - 1) % palette.len()]
                        }
                    })
                }
            })
            .collect();

        let max_at = layout
            .rows
            .iter()
            .filter_map(|r| self.messages[r.msg_idx].at)
            .max();
        let show_times = self
            .times
            .unwrap_or_else(|| layout.rows.is_empty() || max_at.is_some());
        let gutter_w = if !show_times {
            px(0.)
        } else if max_at.unwrap_or(0) >= 3_600_000 {
            if narrow { px(48.) } else { px(54.) }
        } else if narrow {
            px(34.)
        } else {
            px(40.)
        };

        // Summary metrics
        let working_cols: HashSet<usize> = layout
            .busy_bars
            .iter()
            .filter(|b| b.open)
            .map(|b| b.col)
            .collect();
        let working_count = working_cols.len();
        let failure_count = layout
            .rows
            .iter()
            .filter(|r| self.messages[r.msg_idx].status == Some(SeqMessageStatus::Failed))
            .count();

        // Related message IDs when one message is selected
        let related_ids: HashSet<SharedString> = if let Some(sel_id) = &selected_msg_id {
            let mut set = HashSet::new();
            set.insert(sel_id.clone());
            if let Some(&ri) = layout.call_by_id.get(sel_id) {
                let m = &self.messages[layout.rows[ri].msg_idx];
                if let Some(parent) = &m.reply_to {
                    set.insert(parent.clone());
                }
            }
            for r in &layout.rows {
                let m = &self.messages[r.msg_idx];
                if m.reply_to.as_ref() == Some(sel_id) {
                    set.insert(m.id.clone());
                }
            }
            set
        } else {
            HashSet::new()
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // --- Top Bar ---
        let msg_count = layout.rows.len();
        let show_bar = self.title.is_some() || msg_count > 0;
        let bar_el = show_bar.then(|| {
            let msg_noun = if msg_count == 1 {
                "message"
            } else {
                "messages"
            };
            let fail_noun = if failure_count == 1 {
                "failure"
            } else {
                "failures"
            };

            div()
                .w_full()
                .pb(px(12.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(self.title.clone().unwrap_or_default()),
                )
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .when(self.running && working_count > 0, |d| {
                            d.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.brand_fg)
                                    .child(dot_el(look.blue, px(6.)))
                                    .child(format!("{working_count} working")),
                            )
                        })
                        .when(!self.running && failure_count > 0, |d| {
                            d.child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.red)
                                    .child(format!("{failure_count} {fail_noun}")),
                            )
                        })
                        .child(format!("{msg_count} {msg_noun}"))
                        .when_some(max_at, |d, t| d.child(format_time(t))),
                )
        });

        // --- Participant Headers ---
        let mut heads_row = div().flex_1().min_w_0().flex().items_center();

        for (col, p) in self.participants.iter().enumerate() {
            let p_col = p_colors[col];
            let is_sel = selected_part_id.as_ref() == Some(&p.id);
            let is_working = self.running && working_cols.contains(&col);

            let mark: AnyElement = if let Some(logo) = &p.logo {
                img(ImageSource::Render(logo_image(logo, dark)))
                    .flex_none()
                    .size(px(14.))
                    .object_fit(ObjectFit::Contain)
                    .into_any_element()
            } else {
                pixel_mark_el(pixel_mark(&p.id, p.kind), p_col)
            };

            let st_p = state.clone();
            let focus_p = focus.clone();
            let pid = p.id.clone();
            let on_sel_p = self.on_select.clone();

            let mut col_wrap = div()
                .relative()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .px(px(4.))
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("part-{}", p.id))))
                        .role(Role::Button)
                        .aria_label(p.name.clone())
                        .test_support()
                        .h(px(30.))
                        .max_w_full()
                        .px(px(10.))
                        .rounded_full()
                        .bg(look.card)
                        .border_1()
                        .border_color(if is_sel { look.focus } else { look.line })
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            focus_p.focus(window, cx);
                            let mut cleared_msg = false;
                            st_p.update(cx, |s, cx| {
                                if s.selected_message.is_some() {
                                    s.selected_message = None;
                                    cleared_msg = true;
                                }
                                s.selected_participant =
                                    if s.selected_participant.as_ref() == Some(&pid) {
                                        None
                                    } else {
                                        Some(pid.clone())
                                    };
                                cx.notify();
                            });
                            if cleared_msg && let Some(cb) = &on_sel_p {
                                cb(None, window, cx);
                            }
                        })
                        .child(mark)
                        .child(
                            div()
                                .min_w_0()
                                .text_size(px(12.5))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(p.name.clone()),
                        ),
                );

            if is_sel {
                let sent = layout.rows.iter().filter(|r| r.from_col == col).count();
                let received = layout.rows.iter().filter(|r| r.to_col == col).count();
                let tasks = layout
                    .rows
                    .iter()
                    .filter(|r| {
                        r.to_col == col && self.messages[r.msg_idx].kind != SeqMessageKind::Reply
                    })
                    .count();
                let busy_total: u64 = layout
                    .busy_bars
                    .iter()
                    .filter(|b| b.col == col)
                    .filter_map(|b| b.duration_ms)
                    .sum();
                let has_busy_ms = layout
                    .busy_bars
                    .iter()
                    .any(|b| b.col == col && b.duration_ms.is_some());

                let card = render_participant_card(
                    &self.id,
                    p,
                    p_col,
                    dark,
                    is_working,
                    (sent, received, tasks, has_busy_ms.then_some(busy_total)),
                    &look,
                    &tnum_font,
                    state.clone(),
                );
                let anchor = if col + 1 == n_parts && n_parts > 1 {
                    div().absolute().top(px(36.)).right(px(4.)).child(card)
                } else if col == 0 {
                    div().absolute().top(px(36.)).left(px(4.)).child(card)
                } else {
                    div().absolute().top(px(36.)).left(px(-64.)).child(card)
                };
                col_wrap = col_wrap.child(deferred(anchor).with_priority(3));
            }

            heads_row = heads_row.child(col_wrap);
        }

        let header_strip = div()
            .w_full()
            .pb(px(6.))
            .flex()
            .items_center()
            .when(show_times, |d| d.child(div().flex_none().w(gutter_w)))
            .child(heads_row);

        // --- Time Gutter ---
        let body_h = px(layout.body_height);
        let time_gutter = show_times.then(|| {
            let mut g = div()
                .relative()
                .flex_none()
                .w(gutter_w)
                .h(body_h)
                .font(tnum_font.clone())
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(look.faint);

            for r in &layout.rows {
                if let Some(ms) = self.messages[r.msg_idx].at {
                    g = g.child(
                        div()
                            .absolute()
                            .top(px(r.arrow_y - 7.0))
                            .right_0()
                            .pr(px(8.))
                            .whitespace_nowrap()
                            .child(format_time(ms)),
                    );
                }
            }
            g
        });

        // --- Diagram Layer 1: Frames, Lifelines & Busy Bars ---
        let bg_frames = layout.frames.clone();
        let bg_bars = layout.busy_bars.clone();
        let bg_colors = p_colors.clone();
        let bg_card = look.card;
        let bg_line = look.line;
        let bg_life = look.life;

        let diagram_bg = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, (), window, _| {
                if b.size.width <= px(0.) || n_parts == 0 {
                    return;
                }
                let col_x = |col: usize| -> Pixels {
                    b.origin.x + b.size.width * ((col as f32 + 0.5) / n_parts as f32)
                };

                // Frames
                for f in &bg_frames {
                    let rect = Bounds::new(
                        point(b.left(), b.top() + px(f.top)),
                        size(b.size.width, px((f.bottom - f.top).max(1.0))),
                    );
                    paint_rounded(rect, px(12.), bg_card, window);
                    paint_rounded_stroke(rect, px(12.), px(1.), bg_line, window);
                }

                // Vertical dashed lifelines broken around active busy bars
                for col in 0..n_parts {
                    let x = col_x(col);
                    let mut cuts: Vec<(f32, f32)> = bg_bars
                        .iter()
                        .filter(|bar| bar.col == col && bar.depth == 0)
                        .map(|bar| (bar.start_y, bar.end_y))
                        .collect();
                    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));

                    let mut cur = 0.0_f32;
                    let total_h = b.size.height.as_f32();
                    for (s, e) in cuts {
                        let s = s.clamp(0.0, total_h);
                        let e = e.clamp(0.0, total_h);
                        if s > cur + 1.0 {
                            paint_dashed_line(
                                point(x, b.top() + px(cur)),
                                point(x, b.top() + px(s)),
                                px(1.),
                                3.0,
                                4.0,
                                bg_life,
                                window,
                            );
                        }
                        cur = cur.max(e);
                    }
                    if total_h > cur + 1.0 {
                        paint_dashed_line(
                            point(x, b.top() + px(cur)),
                            point(x, b.bottom()),
                            px(1.),
                            3.0,
                            4.0,
                            bg_life,
                            window,
                        );
                    }
                }

                // Busy activation bars (`6px` wide, shifted right by `depth * 4px`)
                for bar in &bg_bars {
                    let x = col_x(bar.col) + px(bar.depth as f32 * 4.0) - px(3.0);
                    let y0 = b.top() + px(bar.start_y);
                    let h = px((bar.end_y - bar.start_y).max(6.0));
                    let rect = Bounds::new(point(x, y0), size(px(6.), h));
                    let c = bg_colors[bar.col];
                    paint_rounded(rect, px(3.), c.opacity(0.14), window);
                    paint_rounded_stroke(rect, px(3.), px(0.5), c.opacity(0.55), window);
                }
            },
        )
        .size_full();

        let mut diagram = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h(body_h)
            .child(div().absolute().inset_0().child(diagram_bg));

        // --- Diagram Layer 2: Frame Pills ---
        for f in &layout.frames {
            let label_upper = f.label.to_uppercase();
            let pill = div()
                .absolute()
                .top(px(f.top + 3.0))
                .left(px(8.))
                .h(px(16.))
                .px(px(7.))
                .rounded_full()
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .child(tracked_text_el(
                    label_upper,
                    theme.font_family.clone(),
                    px(10.),
                    px(14.),
                    FontWeight::SEMIBOLD,
                    px(0.5),
                    look.muted,
                    window,
                ));
            diagram = diagram.child(pill);
        }

        // --- Diagram Layer 3: Message Rows & Detail Popovers ---
        if layout.rows.is_empty() {
            diagram = diagram.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .px(px(12.))
                            .py(px(4.))
                            .rounded_full()
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line)
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .child("No messages yet"),
                    ),
            );
        } else {
            let mut tag_font = font(theme.font_family.clone());
            tag_font.weight = FontWeight::MEDIUM;

            for (ri, r) in layout.rows.iter().enumerate() {
                let msg = &self.messages[r.msg_idx];
                let from_p = &self.participants[r.from_col];
                let to_p = &self.participants[r.to_col];
                let is_selected = selected_msg_id.as_ref() == Some(&msg.id);
                let is_kb_focus = focused_row == Some(ri);
                let dimmed = selected_msg_id.is_some() && !related_ids.contains(&msg.id);

                let msg_col = match msg.status {
                    Some(SeqMessageStatus::Failed) => look.red,
                    Some(SeqMessageStatus::Waiting) => look.amber,
                    None => p_colors[r.from_col],
                };
                let tag_bg = mix(look.card, msg_col, 0.11);
                let tag_fg = mix(look.strong, msg_col, 0.72);
                let is_reply = msg.kind == SeqMessageKind::Reply;
                let is_failed = msg.status == Some(SeqMessageStatus::Failed);

                let from_col = r.from_col;
                let to_col = r.to_col;
                let is_self = r.is_self;

                let arrow_canvas = canvas(
                    |_, _, _| {},
                    move |b: Bounds<Pixels>, (), window, _| {
                        if b.size.width <= px(0.) || n_parts == 0 {
                            return;
                        }
                        let col_x = |col: usize| -> Pixels {
                            b.origin.x + b.size.width * ((col as f32 + 0.5) / n_parts as f32)
                        };
                        if is_self {
                            paint_self_loop(
                                col_x(from_col),
                                b.top() + px(9.0),
                                msg_col,
                                is_failed,
                                window,
                            );
                        } else {
                            let x0 = col_x(from_col);
                            let x1 = col_x(to_col);
                            let dir = if x1 >= x0 { 1.0_f32 } else { -1.0_f32 };
                            let ax = x0 + px(dir * 4.0);
                            let bx = x1 - px(dir * 4.0);
                            let y = b.top() + px(24.5);
                            paint_gradient_arrow(ax, bx, y, msg_col, is_reply, is_failed, window);
                        }
                    },
                )
                .size_full();

                let shaped = window.text_system().shape_line(
                    msg.label.clone(),
                    px(12.),
                    &[TextRun {
                        len: msg.label.len(),
                        font: tag_font.clone(),
                        color: tag_fg,
                        ..Default::default()
                    }],
                    None,
                );
                let tag_pill_w = shaped.width + px(16.);

                let tag_pill = div()
                    .px(px(8.))
                    .h(px(18.))
                    .rounded_full()
                    .bg(tag_bg)
                    .when(is_selected || is_kb_focus, |d| {
                        d.border_1().border_color(look.focus)
                    })
                    .flex()
                    .items_center()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(tag_fg)
                    .whitespace_nowrap()
                    .child(msg.label.clone());

                let tag_positioned = if is_self {
                    let col_frac = (from_col as f32 + 0.5) / n_parts as f32;
                    if from_col + 1 == n_parts && n_parts > 1 {
                        div()
                            .absolute()
                            .top(px(13.))
                            .right(relative(1.0 - col_frac))
                            .mr(px(10.))
                            .child(tag_pill)
                    } else {
                        div()
                            .absolute()
                            .top(px(13.))
                            .left(relative(col_frac))
                            .ml(px(30.))
                            .child(tag_pill)
                    }
                } else {
                    let mid_frac = (from_col as f32 + to_col as f32 + 1.0) / (2.0 * n_parts as f32);
                    div()
                        .absolute()
                        .top(px(2.))
                        .left(relative(mid_frac))
                        .ml(-tag_pill_w * 0.5)
                        .child(tag_pill)
                };

                let st_row = state.clone();
                let focus_row = focus.clone();
                let msg_clone = msg.clone();
                let on_sel_row = self.on_select.clone();
                let aria = format!("{}: {} to {}", msg.label, from_p.name, to_p.name);

                let mut row_el = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("msg-{}", msg.id),
                    )))
                    .role(Role::Button)
                    .aria_label(SharedString::from(aria))
                    .test_support()
                    .absolute()
                    .top(px(r.top))
                    .left_0()
                    .right_0()
                    .h(px(r.height))
                    .cursor(CursorStyle::PointingHand)
                    .when(dimmed, |d| d.opacity(0.28))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        focus_row.focus(window, cx);
                        let now_selected = st_row.update(cx, |s, cx| {
                            s.selected_participant = None;
                            s.focused_row = Some(ri);
                            let next = if s.selected_message.as_ref() == Some(&msg_clone.id) {
                                None
                            } else {
                                Some(msg_clone.id.clone())
                            };
                            let active = next.is_some();
                            s.selected_message = next;
                            cx.notify();
                            active
                        });
                        if let Some(cb) = &on_sel_row {
                            cb(now_selected.then_some(&msg_clone), window, cx);
                        }
                    })
                    .child(div().absolute().inset_0().child(arrow_canvas))
                    .child(tag_positioned);

                if is_selected {
                    let timing_note = compute_message_timing(
                        msg,
                        r.is_self,
                        self.running,
                        &layout,
                        &self.messages,
                    );
                    let card = render_message_card(
                        &self.id,
                        msg,
                        &from_p.name,
                        &to_p.name,
                        timing_note,
                        &theme.font_mono,
                        &look,
                        &tnum_font,
                        state.clone(),
                        self.on_select.clone(),
                    );
                    let mid_frac = (from_col as f32 + to_col as f32 + 1.0) / (2.0 * n_parts as f32);
                    let anchor = if mid_frac > 0.6 {
                        div()
                            .absolute()
                            .top(px(r.height + 2.0))
                            .right(px(8.))
                            .child(card)
                    } else {
                        div()
                            .absolute()
                            .top(px(r.height + 2.0))
                            .left(relative((mid_frac - 0.15).clamp(0.0, 0.55)))
                            .child(card)
                    };
                    row_el = row_el.child(deferred(anchor).with_priority(3));
                }

                diagram = diagram.child(row_el);
            }
        }

        let body_row = div()
            .w_full()
            .flex()
            .items_start()
            .when_some(time_gutter, |d, g| d.child(g))
            .child(diagram);

        // Keyboard navigation (`Up`/`Down`/`Home`/`End`, `Enter`/`Space`, `Escape`)
        let st_key = state.clone();
        let row_msgs: Vec<SeqMessage> = layout
            .rows
            .iter()
            .map(|r| self.messages[r.msg_idx].clone())
            .collect();
        let on_sel_key = self.on_select.clone();

        // Width probe for narrow breakpoint (`<= 480px`)
        let st_probe = state;
        let width_probe = canvas(
            move |b, window, cx| {
                let prev = st_probe.read(cx).root_width.get();
                if b.size.width > px(0.) && (prev - b.size.width).abs() > px(0.5) {
                    st_probe.read(cx).root_width.set(b.size.width);
                    window.refresh();
                }
            },
            |_, (), _, _| {},
        )
        .size_full();

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(
                self.title
                    .clone()
                    .unwrap_or_else(|| "Agent sequence diagram".into()),
            )
            .relative()
            .w_full()
            .track_focus(&focus)
            .flex()
            .flex_col()
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let count = row_msgs.len();
                match ev.keystroke.key.as_str() {
                    "escape" => {
                        let had_msg = st_key.update(cx, |s, cx| {
                            let hm = s.selected_message.is_some();
                            let hp = s.selected_participant.is_some();
                            s.selected_message = None;
                            s.selected_participant = None;
                            if hm || hp {
                                cx.notify();
                            }
                            hm
                        });
                        if had_msg && let Some(cb) = &on_sel_key {
                            cb(None, window, cx);
                        }
                        cx.stop_propagation();
                    }
                    "down" if count > 0 => {
                        st_key.update(cx, |s, cx| {
                            s.focused_row =
                                Some(s.focused_row.map(|i| (i + 1).min(count - 1)).unwrap_or(0));
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "up" if count > 0 => {
                        st_key.update(cx, |s, cx| {
                            s.focused_row = Some(
                                s.focused_row
                                    .map(|i| i.saturating_sub(1))
                                    .unwrap_or(count - 1),
                            );
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "home" if count > 0 => {
                        st_key.update(cx, |s, cx| {
                            s.focused_row = Some(0);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "end" if count > 0 => {
                        st_key.update(cx, |s, cx| {
                            s.focused_row = Some(count - 1);
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                    "enter" | "space" if count > 0 => {
                        let active_msg = st_key.update(cx, |s, cx| {
                            let idx = s.focused_row.unwrap_or(0).min(count - 1);
                            s.focused_row = Some(idx);
                            s.selected_participant = None;
                            let target_id = &row_msgs[idx].id;
                            let next = if s.selected_message.as_ref() == Some(target_id) {
                                None
                            } else {
                                Some(target_id.clone())
                            };
                            let open_idx = next.is_some().then_some(idx);
                            s.selected_message = next;
                            cx.notify();
                            open_idx
                        });
                        if let Some(cb) = &on_sel_key {
                            cb(active_msg.map(|i| &row_msgs[i]), window, cx);
                        }
                        cx.stop_propagation();
                    }
                    _ => {}
                }
            });

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(width_probe))
            .when_some(bar_el, |d, bar| d.child(bar))
            .child(header_strip)
            .child(body_row)
    }
}

fn compute_message_timing(
    msg: &SeqMessage,
    is_self: bool,
    running: bool,
    layout: &SequenceLayout,
    messages: &[SeqMessage],
) -> Option<String> {
    if msg.kind == SeqMessageKind::Reply {
        if let Some(parent_id) = &msg.reply_to
            && let Some(&parent_ri) = layout.call_by_id.get(parent_id)
        {
            let parent = &messages[layout.rows[parent_ri].msg_idx];
            if let (Some(a), Some(b)) = (parent.at, msg.at)
                && b >= a
            {
                return Some(format!("Answered in {}", format_duration(b - a)));
            }
        }
        return None;
    }
    if is_self {
        return None;
    }
    if let Some(&reply_ri) = layout.reply_for_call.get(&msg.id) {
        let reply = &messages[layout.rows[reply_ri].msg_idx];
        if let (Some(a), Some(b)) = (msg.at, reply.at)
            && b >= a
        {
            return Some(format!("Took {}", format_duration(b - a)));
        }
        None
    } else if running {
        Some("Waiting for the reply".to_owned())
    } else {
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn render_participant_card(
    root_id: &ElementId,
    p: &SeqParticipant,
    p_col: Hsla,
    dark: bool,
    is_working: bool,
    stats: (usize, usize, usize, Option<u64>),
    look: &Look,
    tnum_font: &Font,
    state: Entity<SequenceState>,
) -> AnyElement {
    let (sent, received, tasks, busy_ms) = stats;
    let mark: AnyElement = if let Some(logo) = &p.logo {
        img(ImageSource::Render(logo_image(logo, dark)))
            .flex_none()
            .size(px(14.))
            .object_fit(ObjectFit::Contain)
            .into_any_element()
    } else {
        pixel_mark_el(pixel_mark(&p.id, p.kind), p_col)
    };

    let st_close = state;
    let task_label = if p.kind == SeqParticipantKind::Tool {
        "Calls"
    } else {
        "Tasks"
    };
    let busy_str = busy_ms
        .map(format_duration)
        .unwrap_or_else(|| "\u{2013}".to_owned());

    div()
        .id(ElementId::from((root_id.clone(), "part-card")))
        .role(Role::Dialog)
        .aria_label(SharedString::from(format!("Participant card: {}", p.name)))
        .test_support()
        .w(CARD_WIDTH)
        .p(px(12.))
        .rounded(px(16.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .shadow(look.pop_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(8.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(mark)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.strong)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(p.name.clone()),
                )
                .child(close_card_btn(root_id, look, move |_, cx| {
                    st_close.update(cx, |s, cx| {
                        s.selected_participant = None;
                        cx.notify();
                    });
                })),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .child(chip_el(p.kind.label(), look.tag, look.text))
                .child(if is_working {
                    chip_el("Working", mix(look.card, look.blue, 0.14), look.brand_fg)
                } else {
                    chip_el("Idle", look.tag, look.muted)
                })
                .when_some(p.model.clone(), |d, m| {
                    d.child(chip_el(m, look.tag, look.text))
                }),
        )
        .when_some(p.description.clone(), |d, desc| {
            d.child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.text)
                    .child(desc),
            )
        })
        .child(
            div()
                .w_full()
                .pt(px(8.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .gap(px(8.))
                        .child(stat_cell("Sent", sent.to_string(), look, tnum_font))
                        .child(stat_cell("Received", received.to_string(), look, tnum_font)),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .gap(px(8.))
                        .child(stat_cell(task_label, tasks.to_string(), look, tnum_font))
                        .child(stat_cell("Busy", busy_str, look, tnum_font)),
                ),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_message_card(
    root_id: &ElementId,
    msg: &SeqMessage,
    from_name: &str,
    to_name: &str,
    timing_note: Option<String>,
    font_mono: &SharedString,
    look: &Look,
    tnum_font: &Font,
    state: Entity<SequenceState>,
    on_select: Option<MessageSelectHandler>,
) -> AnyElement {
    let is_self = msg.from == msg.to;
    let kind_label = if msg.kind == SeqMessageKind::Reply {
        "Reply"
    } else if is_self {
        "Note"
    } else {
        "Call"
    };

    let st_close = state;
    let on_sel_close = on_select;

    div()
        .id(ElementId::from((root_id.clone(), "msg-card")))
        .role(Role::Dialog)
        .aria_label(SharedString::from(format!("Message card: {}", msg.label)))
        .test_support()
        .w(CARD_WIDTH)
        .p(px(12.))
        .rounded(px(16.))
        .bg(look.card)
        .border_1()
        .border_color(look.line)
        .shadow(look.pop_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(8.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(format!("{from_name} \u{2192} {to_name}")),
                )
                .child(close_card_btn(root_id, look, move |window, cx| {
                    st_close.update(cx, |s, cx| {
                        s.selected_message = None;
                        cx.notify();
                    });
                    if let Some(cb) = &on_sel_close {
                        cb(None, window, cx);
                    }
                })),
        )
        .child(
            div()
                .text_size(px(13.5))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.strong)
                .child(msg.label.clone()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(4.))
                .child(chip_el(kind_label, look.tag, look.text))
                .when(msg.status == Some(SeqMessageStatus::Failed), |d| {
                    d.child(chip_el("Failed", mix(look.card, look.red, 0.14), look.red))
                })
                .when(msg.status == Some(SeqMessageStatus::Waiting), |d| {
                    d.child(chip_el(
                        "Needs you",
                        mix(look.card, look.amber, 0.14),
                        look.amber,
                    ))
                })
                .when_some(msg.frame.clone(), |d, fr| {
                    d.child(chip_el(fr.to_uppercase(), look.tag, look.muted))
                }),
        )
        .when_some(msg.detail.clone(), |d, det| {
            d.child(
                div()
                    .w_full()
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(8.))
                    .bg(look.tag)
                    .font_family(font_mono.clone())
                    .text_size(px(11.))
                    .line_height(px(15.))
                    .text_color(look.text)
                    .child(det),
            )
        })
        .when(msg.at.is_some() || timing_note.is_some(), |d| {
            d.child(
                div()
                    .w_full()
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.))
                    .font(tnum_font.clone())
                    .text_size(px(11.5))
                    .line_height(px(15.))
                    .text_color(look.muted)
                    .when_some(msg.at, |row, ms| {
                        row.child(format!("Sent {}", format_time(ms)))
                    })
                    .when_some(timing_note, |row, note| row.child(note)),
            )
        })
        .into_any_element()
}

fn chip_el(label: impl Into<SharedString>, bg: Hsla, fg: Hsla) -> AnyElement {
    div()
        .h(px(18.))
        .px(px(7.))
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .text_size(px(11.))
        .line_height(px(14.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .whitespace_nowrap()
        .child(label.into())
        .into_any_element()
}

fn stat_cell(label: &'static str, value: String, look: &Look, tnum_font: &Font) -> AnyElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(look.muted)
                .child(label),
        )
        .child(
            div()
                .font(tnum_font.clone())
                .text_size(px(13.))
                .line_height(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.strong)
                .child(value),
        )
        .into_any_element()
}

fn close_card_btn(
    root_id: &ElementId,
    look: &Look,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let hover_bg = look.tag;
    div()
        .id(ElementId::from((root_id.clone(), "close-card")))
        .role(Role::Button)
        .aria_label("Close card")
        .test_support()
        .flex_none()
        .size(px(22.))
        .rounded_full()
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .justify_center()
        .cursor(CursorStyle::PointingHand)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| on_close(window, cx))
        .child(icon_x(look.muted))
        .into_any_element()
}

fn dot_el(color: Hsla, diameter: Pixels) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_circle(b.center(), b.size.width * 0.5, color, window);
        },
    )
    .flex_none()
    .size(diameter)
    .into_any_element()
}

fn pixel_mark_el(grid: [bool; 9], color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let cell = 3.0_f32;
            let gap = 1.5_f32;
            let total = cell * 3.0 + gap * 2.0;
            let ox = b.origin.x.as_f32() + (b.size.width.as_f32() - total) * 0.5;
            let oy = b.origin.y.as_f32() + (b.size.height.as_f32() - total) * 0.5;
            for (idx, &lit) in grid.iter().enumerate() {
                if !lit {
                    continue;
                }
                let r = (idx / 3) as f32;
                let c = (idx % 3) as f32;
                let rect = Bounds::new(
                    point(px(ox + c * (cell + gap)), px(oy + r * (cell + gap))),
                    size(px(cell), px(cell)),
                );
                paint_rounded(rect, px(0.6), color, window);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_x(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| {
                point(
                    b.origin.x + b.size.width * (x / 12.0),
                    b.origin.y + b.size.height * (y / 12.0),
                )
            };
            let sw = b.size.width * (1.4 / 12.0);
            for (a, c) in [(p(3.2, 3.2), p(8.8, 8.8)), (p(8.8, 3.2), p(3.2, 8.8))] {
                let mut pb = PathBuilder::stroke(sw);
                pb.move_to(a);
                pb.line_to(c);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn paint_dashed_line(
    a: Point<Pixels>,
    b: Point<Pixels>,
    width: Pixels,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut Window,
) {
    let dx = (b.x - a.x).as_f32();
    let dy = (b.y - a.y).as_f32();
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        return;
    }
    let ux = dx / len;
    let uy = dy / len;
    let mut t = 0.0_f32;
    while t < len {
        let end = (t + dash).min(len);
        let mut pb = PathBuilder::stroke(width);
        pb.move_to(point(a.x + px(ux * t), a.y + px(uy * t)));
        pb.line_to(point(a.x + px(ux * end), a.y + px(uy * end)));
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
        t += dash + gap;
    }
}

fn paint_rounded_stroke(
    b: Bounds<Pixels>,
    radius: Pixels,
    width: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let r = radius
        .min(b.size.width * 0.5)
        .min(b.size.height * 0.5)
        .max(px(0.));
    let (l, t, rt, bt) = (b.left(), b.top(), b.right(), b.bottom());
    let radii = point(r, r);
    let mut pb = PathBuilder::stroke(width);
    pb.move_to(point(l + r, t));
    pb.line_to(point(rt - r, t));
    pb.arc_to(radii, px(0.), false, true, point(rt, t + r));
    pb.line_to(point(rt, bt - r));
    pb.arc_to(radii, px(0.), false, true, point(rt - r, bt));
    pb.line_to(point(l + r, bt));
    pb.arc_to(radii, px(0.), false, true, point(l, bt - r));
    pb.line_to(point(l, t + r));
    pb.arc_to(radii, px(0.), false, true, point(l + r, t));
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_gradient_arrow(
    ax: Pixels,
    bx: Pixels,
    y: Pixels,
    color: Hsla,
    dashed: bool,
    failed: bool,
    window: &mut Window,
) {
    let span = (bx - ax).as_f32();
    let len = span.abs();
    if len < 2.0 {
        return;
    }
    let dir = if span >= 0.0 { 1.0_f32 } else { -1.0_f32 };

    if dashed {
        let dash = 3.0_f32;
        let gap = 3.0_f32;
        let mut t = 0.0_f32;
        while t < len {
            let end = (t + dash).min(len);
            let frac = ((t + end) * 0.5 / len).clamp(0.0, 1.0);
            let alpha = 0.12 + 0.73 * frac;
            let mut pb = PathBuilder::stroke(px(1.5));
            pb.move_to(point(ax + px(dir * t), y));
            pb.line_to(point(ax + px(dir * end), y));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color.opacity(alpha));
            }
            t += dash + gap;
        }
    } else {
        const SEGS: usize = 16;
        for i in 0..SEGS {
            let f0 = i as f32 / SEGS as f32;
            let f1 = (i + 1) as f32 / SEGS as f32;
            let alpha = 0.12 + 0.73 * ((f0 + f1) * 0.5);
            let mut pb = PathBuilder::stroke(px(1.5));
            pb.move_to(point(ax + px(span * f0), y));
            pb.line_to(point(ax + px(span * f1), y));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color.opacity(alpha));
            }
        }
    }

    if failed {
        paint_cross_marker(point(bx, y), color, window);
    } else {
        let tip = point(bx, y);
        let mut head = PathBuilder::stroke(px(1.5));
        head.move_to(point(bx - px(dir * 5.0), y - px(3.5)));
        head.line_to(tip);
        head.line_to(point(bx - px(dir * 5.0), y + px(3.5)));
        if let Ok(path) = head.build() {
            window.paint_path(path, color.opacity(0.85));
        }
    }
}

fn paint_self_loop(col_x: Pixels, top_y: Pixels, color: Hsla, failed: bool, window: &mut Window) {
    // Path matching `M0 1 H10 a6 6 0 0 1 6 6 V19 a6 6 0 0 1 -6 6 H1`
    let ox = col_x.as_f32() + 3.0;
    let oy = top_y.as_f32();
    let mut pts: Vec<Point<Pixels>> = Vec::with_capacity(28);
    pts.push(point(px(ox), px(oy + 1.0)));
    pts.push(point(px(ox + 10.0), px(oy + 1.0)));
    for i in 1..=6 {
        let theta = -std::f32::consts::FRAC_PI_2 + (i as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
        pts.push(point(
            px(ox + 10.0 + 6.0 * theta.cos()),
            px(oy + 7.0 + 6.0 * theta.sin()),
        ));
    }
    pts.push(point(px(ox + 16.0), px(oy + 19.0)));
    for i in 1..=6 {
        let theta = (i as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
        pts.push(point(
            px(ox + 10.0 + 6.0 * theta.cos()),
            px(oy + 19.0 + 6.0 * theta.sin()),
        ));
    }
    pts.push(point(px(ox + 1.0), px(oy + 25.0)));

    let seg_count = pts.len().saturating_sub(1).max(1);
    for (i, pair) in pts.windows(2).enumerate() {
        let frac = (i as f32 + 0.5) / seg_count as f32;
        let alpha = 0.15 + 0.70 * frac;
        let mut pb = PathBuilder::stroke(px(1.5));
        pb.move_to(pair[0]);
        pb.line_to(pair[1]);
        if let Ok(path) = pb.build() {
            window.paint_path(path, color.opacity(alpha));
        }
    }

    let tip = point(px(ox + 1.0), px(oy + 25.0));
    if failed {
        paint_cross_marker(tip, color, window);
    } else {
        let mut head = PathBuilder::stroke(px(1.5));
        head.move_to(point(tip.x + px(4.5), tip.y - px(3.0)));
        head.line_to(tip);
        head.line_to(point(tip.x + px(4.5), tip.y + px(3.0)));
        if let Ok(path) = head.build() {
            window.paint_path(path, color.opacity(0.85));
        }
    }
}

fn paint_cross_marker(center: Point<Pixels>, color: Hsla, window: &mut Window) {
    let half = px(3.5);
    for (a, b) in [
        (
            point(center.x - half, center.y - half),
            point(center.x + half, center.y + half),
        ),
        (
            point(center.x + half, center.y - half),
            point(center.x - half, center.y + half),
        ),
    ] {
        let mut pb = PathBuilder::stroke(px(1.5));
        pb.move_to(a);
        pb.line_to(b);
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    }
}
