//! riff-uiux `ApprovalGates`: an agent run's approval queue — summary strip
//! with live run status, stacked active gate cards with file diff / data
//! preview, inline edit / ask-for-changes flow, full context drawer, pager,
//! and an expandable newest-first decided tray.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::PI;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, CursorStyle, Edges, ElementId, Entity,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Window, canvas, div, point,
    prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{hex, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH, NARROW_BP, PEEK};

const PULSE_PERIOD_MS: f32 = 1600.0;

/// Category of an [`ApprovalGate`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GateKind {
    #[default]
    Tool,
    File,
    Agent,
    Message,
}

impl GateKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Tool => "Tool call",
            Self::File => "File change",
            Self::Agent => "Sub-agent",
            Self::Message => "Message",
        }
    }

    pub fn section_label(self) -> &'static str {
        match self {
            Self::Tool => "Arguments",
            Self::File => "Changes",
            Self::Agent => "Prompt",
            Self::Message => "Message",
        }
    }

    pub fn edit_button_label(self) -> &'static str {
        match self {
            Self::File => "Ask for changes",
            _ => "Edit",
        }
    }
}

/// Optional brand mark for an agent's 20×20 avatar tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateAgentAvatar {
    Claude,
    Gemini,
    Initials,
}

/// Lifecycle state of a single [`ApprovalGate`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GateStatus {
    #[default]
    Pending,
    Approved,
    Edited,
    Rejected,
}

/// Line kind inside a [`GateDiffFile`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffLineKind {
    Add,
    Del,
    #[default]
    Ctx,
}

/// One line inside a file diff block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub text: SharedString,
}

impl DiffLine {
    pub fn add(text: impl Into<SharedString>) -> Self {
        Self {
            kind: DiffLineKind::Add,
            text: text.into(),
        }
    }

    pub fn del(text: impl Into<SharedString>) -> Self {
        Self {
            kind: DiffLineKind::Del,
            text: text.into(),
        }
    }

    pub fn ctx(text: impl Into<SharedString>) -> Self {
        Self {
            kind: DiffLineKind::Ctx,
            text: text.into(),
        }
    }
}

/// One changed file rendered inside a file-change gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GateDiffFile {
    pub file: SharedString,
    pub lines: Vec<DiffLine>,
}

impl GateDiffFile {
    pub fn new(file: impl Into<SharedString>, lines: impl IntoIterator<Item = DiffLine>) -> Self {
        Self {
            file: file.into(),
            lines: lines.into_iter().collect(),
        }
    }
}

/// One approval gate in an [`ApprovalGates`] queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApprovalGate {
    pub id: SharedString,
    pub agent: SharedString,
    pub avatar: Option<GateAgentAvatar>,
    pub kind: GateKind,
    pub action: SharedString,
    pub reason: Option<SharedString>,
    pub at: Option<SharedString>,
    pub blocking: bool,
    pub input: Option<SharedString>,
    pub diff: Vec<GateDiffFile>,
    pub context: Vec<SharedString>,
    pub files: Vec<SharedString>,
    pub holds: Vec<SharedString>,
    pub status: GateStatus,
    pub note: Option<SharedString>,
}

impl ApprovalGate {
    pub fn new(
        id: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        kind: GateKind,
        action: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            agent: agent.into(),
            avatar: None,
            kind,
            action: action.into(),
            reason: None,
            at: None,
            blocking: true,
            input: None,
            diff: Vec::new(),
            context: Vec::new(),
            files: Vec::new(),
            holds: Vec::new(),
            status: GateStatus::Pending,
            note: None,
        }
    }

    pub fn avatar(mut self, avatar: GateAgentAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        let r = reason.into();
        self.reason = (!r.is_empty()).then_some(r);
        self
    }

    pub fn at(mut self, at: impl Into<SharedString>) -> Self {
        let a = at.into();
        self.at = (!a.is_empty()).then_some(a);
        self
    }

    pub fn blocking(mut self, blocking: bool) -> Self {
        self.blocking = blocking;
        self
    }

    pub fn input(mut self, input: impl Into<SharedString>) -> Self {
        let i = input.into();
        self.input = (!i.is_empty()).then_some(i);
        self
    }

    pub fn diff(mut self, diff: impl IntoIterator<Item = GateDiffFile>) -> Self {
        self.diff = diff.into_iter().collect();
        self
    }

    pub fn context(mut self, items: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.context = items.into_iter().map(Into::into).collect();
        self
    }

    pub fn files(mut self, files: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.files = files.into_iter().map(Into::into).collect();
        self
    }

    pub fn holds(mut self, holds: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.holds = holds.into_iter().map(Into::into).collect();
        self
    }

    pub fn status(mut self, status: GateStatus) -> Self {
        self.status = status;
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let n = note.into();
        self.note = (!n.is_empty()).then_some(n);
        self
    }

    fn resolved_avatar(&self) -> GateAgentAvatar {
        if let Some(a) = self.avatar {
            return a;
        }
        let lower = self.agent.to_lowercase();
        if lower.contains("claude") {
            GateAgentAvatar::Claude
        } else if lower.contains("gemini") {
            GateAgentAvatar::Gemini
        } else {
            GateAgentAvatar::Initials
        }
    }
}

/// User decision emitted by [`ApprovalGates::on_decide`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GateDecision {
    Approve,
    ApproveWithChanges(SharedString),
    Reject,
}

pub type GateDecideHandler = Rc<dyn Fn(&str, GateDecision, &mut Window, &mut App) + 'static>;

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct ApprovalGatesPin {
    pub freeze: Option<Duration>,
    pub expanded_context: Option<bool>,
    pub editing: Option<bool>,
    pub expanded_decided: Vec<SharedString>,
}

/// Overall run status derived from the approval queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunPhase {
    Waiting,
    Running,
    Done,
    Stopped,
}

/// Two-letter uppercase initials for an agent tile without a brand logo.
pub(crate) fn agent_initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    if words.len() >= 2 {
        let mut out = String::new();
        for w in words.iter().take(2) {
            if let Some(c) = w.chars().find(|c| c.is_alphanumeric()) {
                for u in c.to_uppercase() {
                    out.push(u);
                }
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// Formats the `RUN` summary sentence matching `approval-gates.tsx`.
pub(crate) fn run_summary_sentence(
    phase: RunPhase,
    total: usize,
    open_count: usize,
    holds_count: usize,
    stopped_action: Option<&str>,
) -> String {
    match phase {
        RunPhase::Stopped => format!(
            "Stopped at \u{201c}{}\u{201d}",
            stopped_action.unwrap_or("gate")
        ),
        RunPhase::Waiting => {
            let gate_word = if open_count == 1 { "gate" } else { "gates" };
            if holds_count > 0 {
                let wait_word = if holds_count == 1 { "waits" } else { "wait" };
                format!("Paused \u{2013} {holds_count} {wait_word} on {open_count} {gate_word}")
            } else {
                format!("Paused \u{2013} the run waits on {open_count} {gate_word}")
            }
        }
        RunPhase::Running => "Running \u{2013} nothing waits".to_owned(),
        RunPhase::Done => {
            if total == 0 {
                "No approvals in this run".to_owned()
            } else {
                "Every gate is through".to_owned()
            }
        }
    }
}

#[derive(Clone, Debug)]
struct LocalOverride {
    status: GateStatus,
    note: Option<SharedString>,
    rank: usize,
}

#[derive(Clone, PartialEq, Eq)]
enum Hovered {
    Edit,
    Reject,
    Approve,
    CancelEdit,
    SaveEdit,
    ContextToggle,
    PagerPrev,
    PagerNext,
    DecidedRow(SharedString),
    BackCard(SharedString),
}

struct GatesState {
    overrides: BTreeMap<SharedString, LocalOverride>,
    next_rank: usize,
    front_id: Option<SharedString>,
    editing: bool,
    edit_draft: String,
    expanded_context: bool,
    expanded_decided: BTreeSet<SharedString>,
    hovered: Option<Hovered>,
    editor: Entity<TextareaState>,
    last_dark: bool,
    started: Instant,
    measured_width: Cell<Pixels>,
    _sub: Subscription,
}

impl GatesState {
    fn new(
        initial_decided: usize,
        look: &Look,
        dark: bool,
        init_width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let style = InputEditorStyle {
            foreground: look.ink,
            muted_foreground: look.muted,
            caret: look.ink,
            selection: look.focus.opacity(0.22),
            ..Default::default()
        };
        let editor = cx.new(|cx| {
            let mut st = TextareaState::new(window, cx)
                .soft_wrap(true)
                .auto_grow(3, 6);
            st.set_accessibility(
                InputAccessibility::new(Some(Role::TextInput))
                    .with_label(Some("Edit gate input".into()))
                    .with_value_exposed(true),
            );
            st.set_editor_style(style);
            st.set_editor_paddings(Edges::all(px(0.)));
            st
        });
        let sub = cx.subscribe(&editor, |this: &mut Self, ed, ev, cx| {
            if matches!(ev, InputEvent::Change) {
                this.edit_draft = ed.read(cx).value().to_string();
                cx.notify();
            }
        });
        Self {
            overrides: BTreeMap::new(),
            next_rank: initial_decided,
            front_id: None,
            editing: false,
            edit_draft: String::new(),
            expanded_context: false,
            expanded_decided: BTreeSet::new(),
            hovered: None,
            editor,
            last_dark: dark,
            started: Instant::now(),
            measured_width: Cell::new(init_width),
            _sub: sub,
        }
    }

    fn record_decision(
        &mut self,
        id: SharedString,
        status: GateStatus,
        note: Option<SharedString>,
        cx: &mut Context<Self>,
    ) {
        self.next_rank += 1;
        let rank = self.next_rank;
        self.overrides
            .insert(id.clone(), LocalOverride { status, note, rank });
        if self.front_id.as_ref() == Some(&id) {
            self.front_id = None;
        }
        self.editing = false;
        self.edit_draft.clear();
        self.expanded_context = false;
        cx.notify();
    }

    fn begin_edit(
        &mut self,
        initial: String,
        placeholder: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editing = true;
        self.edit_draft = initial.clone();
        self.editor.update(cx, |ed, cx| {
            ed.set_placeholder(placeholder, window, cx);
            ed.set_value(SharedString::from(initial), window, cx);
            ed.focus(window, cx);
        });
        cx.notify();
    }
}

/// Agent run approval queue with summary stats, stacked blocking cards, inline
/// change requests, and expandable decided log.
#[derive(IntoElement)]
pub struct ApprovalGates {
    id: ElementId,
    title: SharedString,
    task: Option<SharedString>,
    live: bool,
    gates: Vec<ApprovalGate>,
    width: Option<Pixels>,
    on_decide: Option<GateDecideHandler>,
    pin: ApprovalGatesPin,
}

impl ApprovalGates {
    pub fn new(id: impl Into<ElementId>, gates: impl IntoIterator<Item = ApprovalGate>) -> Self {
        Self {
            id: id.into(),
            title: "Approvals".into(),
            task: None,
            live: true,
            gates: gates.into_iter().collect(),
            width: None,
            on_decide: None,
            pin: ApprovalGatesPin::default(),
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        if !t.is_empty() {
            self.title = t;
        }
        self
    }

    pub fn task(mut self, task: impl Into<SharedString>) -> Self {
        let t = task.into();
        self.task = (!t.is_empty()).then_some(t);
        self
    }

    pub fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_decide(
        mut self,
        handler: impl Fn(&str, GateDecision, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_decide = Some(Rc::new(handler));
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.pin.freeze = Some(at);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ApprovalGatesPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for ApprovalGates {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = theme.mode.is_dark();
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.freeze.is_some();
        let init_w = self.width.unwrap_or(px(600.));
        let initial_decided = self
            .gates
            .iter()
            .filter(|g| g.status != GateStatus::Pending)
            .count();

        let state = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| GatesState::new(initial_decided, &look, dark, init_w, window, cx),
        );

        let (
            overrides,
            front_id,
            editing_live,
            edit_draft,
            expanded_context_live,
            expanded_decided_live,
            hovered,
            editor_entity,
            elapsed_ms,
            measured_width,
        ) = state.update(cx, |s, cx| {
            if s.last_dark != dark {
                s.last_dark = dark;
                let style = InputEditorStyle {
                    foreground: look.ink,
                    muted_foreground: look.muted,
                    caret: look.ink,
                    selection: look.focus.opacity(0.22),
                    ..Default::default()
                };
                s.editor.update(cx, |ed, _| ed.set_editor_style(style));
            }
            (
                s.overrides.clone(),
                s.front_id.clone(),
                s.editing,
                s.edit_draft.clone(),
                s.expanded_context,
                s.expanded_decided.clone(),
                s.hovered.clone(),
                s.editor.clone(),
                Instant::now()
                    .saturating_duration_since(s.started)
                    .as_secs_f32()
                    * 1000.0,
                s.measured_width.get(),
            )
        });

        let editing = self.pin.editing.unwrap_or(editing_live);
        let expanded_context = self.pin.expanded_context.unwrap_or(expanded_context_live);
        let pulse_ms = self
            .pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or(elapsed_ms);

        let width_now = self.width.unwrap_or(measured_width);
        let narrow = width_now <= NARROW_BP;

        // Resolve effective gate statuses with local interactive decisions + rank.
        let mut effective: Vec<(ApprovalGate, usize)> = Vec::with_capacity(self.gates.len());
        let mut init_decided_rank = 0usize;
        for gate in self.gates {
            let mut g = gate;
            let rank = if let Some(ov) = overrides.get(&g.id) {
                g.status = ov.status;
                if ov.note.is_some() {
                    g.note = ov.note.clone();
                }
                ov.rank
            } else if g.status != GateStatus::Pending {
                init_decided_rank += 1;
                init_decided_rank
            } else {
                0
            };
            effective.push((g, rank));
        }

        let total_count = effective.len();
        let mut decided_list: Vec<(ApprovalGate, usize)> = effective
            .iter()
            .filter(|(g, _)| g.status != GateStatus::Pending)
            .cloned()
            .collect();
        decided_list.sort_by_key(|a| std::cmp::Reverse(a.1));

        let stopped_gate = decided_list
            .iter()
            .find(|(g, _)| g.status == GateStatus::Rejected)
            .map(|(g, _)| g.clone());

        let open_list: Vec<ApprovalGate> = if stopped_gate.is_some() {
            Vec::new()
        } else {
            effective
                .iter()
                .filter(|(g, _)| g.status == GateStatus::Pending)
                .map(|(g, _)| g.clone())
                .collect()
        };

        let phase = if stopped_gate.is_some() {
            RunPhase::Stopped
        } else if !open_list.is_empty() {
            RunPhase::Waiting
        } else if self.live && total_count > 0 {
            RunPhase::Running
        } else {
            RunPhase::Done
        };

        let holds_total: usize = open_list.iter().map(|g| g.holds.len()).sum();
        let run_sentence = run_summary_sentence(
            phase,
            total_count,
            open_list.len(),
            holds_total,
            stopped_gate.as_ref().map(|g| g.action.as_ref()),
        );

        // --- 1. Summary block ------------------------------------------------
        let (pill_bg, pill_fg, pill_text, pill_pulse) = match phase {
            RunPhase::Waiting => (look.wait_bg, look.wait_fg, "Waiting on you", true),
            RunPhase::Running => (look.brand_bg, look.brand_fg, "Running", true),
            RunPhase::Done => (look.ok_bg, look.ok_fg, "Done", false),
            RunPhase::Stopped => (look.danger_bg, look.danger_fg, "Stopped", false),
        };

        let pill = div()
            .id(ElementId::from((self.id.clone(), "status-pill")))
            .role(Role::Status)
            .flex_none()
            .h(px(22.))
            .px(px(8.))
            .rounded_full()
            .bg(pill_bg)
            .flex()
            .items_center()
            .gap(px(5.))
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(pill_fg)
            .when(pill_pulse, |d| {
                d.child(pulse_dot(pill_fg, pulse_ms, frozen, reduce_motion))
            })
            .child(pill_text);

        let bar = div()
            .pt(px(5.))
            .pr(px(6.))
            .pb(px(8.))
            .pl(px(8.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon_stacked_cards(look.muted))
            .child(
                div()
                    .flex_none()
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .when(!narrow && self.task.is_some(), |d| {
                let task = self.task.clone().unwrap_or_default();
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child(task),
                )
            })
            .child(div().ml_auto().flex_none().child(pill));

        let stat_cell = |label: &'static str, value: String, tabular: bool| {
            div()
                .min_w_0()
                .px(px(12.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child(label),
                )
                .child(
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(tabular, |d| d.font_features(tabular_figures()))
                        .text_color(look.strong)
                        .child(value),
                )
        };

        let waiting_stat = stat_cell("WAITING ON YOU", open_list.len().to_string(), true);
        let decided_stat = stat_cell(
            "DECIDED",
            format!("{}/{total_count}", decided_list.len()),
            true,
        );
        let run_stat = stat_cell("RUN", run_sentence, false);

        let stats_card = if narrow {
            div()
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .child(
                    div()
                        .pt(px(9.))
                        .pb(px(9.))
                        .flex()
                        .items_stretch()
                        .child(div().flex_1().min_w_0().child(waiting_stat))
                        .child(div().w(px(1.)).bg(look.line))
                        .child(div().flex_1().min_w_0().child(decided_stat)),
                )
                .child(
                    div()
                        .border_t_1()
                        .border_color(look.line)
                        .pt(px(9.))
                        .pb(px(10.))
                        .child(run_stat),
                )
        } else {
            // 0.8fr : 0.6fr : 2fr -> flex-basis percentages (23.5% / 17.6% / 58.9%)
            div()
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .pt(px(9.))
                .pb(px(10.))
                .flex()
                .items_stretch()
                .child(div().w(relative(0.24)).min_w_0().child(waiting_stat))
                .child(div().w(px(1.)).bg(look.line))
                .child(div().w(relative(0.18)).min_w_0().child(decided_stat))
                .child(div().w(px(1.)).bg(look.line))
                .child(div().flex_1().min_w_0().child(run_stat))
        };

        let summary_block = div()
            .w_full()
            .max_w(MAX_WIDTH)
            .mx_auto()
            .mb(px(14.))
            .p(px(4.))
            .rounded(px(16.))
            .bg(look.tray)
            .flex()
            .flex_col()
            .child(bar)
            .child(stats_card);

        // --- 2. Active Card Stack + 3. After Bar -----------------------------
        let active_idx = front_id
            .as_ref()
            .and_then(|fid| open_list.iter().position(|g| &g.id == fid))
            .unwrap_or(0);

        let (stack_block, after_block): (AnyElement, Option<AnyElement>) = if !open_list.is_empty()
        {
            let active_gate = &open_list[active_idx];
            let open_len = open_list.len();

            // Up to 2 peeking cards behind the active card.
            let mut back_cards: Vec<AnyElement> = Vec::new();
            let behind_count = (open_len - 1).min(2);
            for k in (1..=behind_count).rev() {
                let idx = (active_idx + k) % open_len;
                let back_gate = &open_list[idx];
                let back_id = back_gate.id.clone();
                let back_id_h = back_id.clone();
                let back_id_c = back_id.clone();
                let st_bh = state.clone();
                let st_bc = state.clone();
                let inset_frac = if k == 2 { 0.05 } else { 0.025 };
                let top_px = if k == 2 { px(0.) } else { PEEK };
                let base_opacity = if k == 2 { 0.56 } else { 0.78 };
                let is_hov = hovered == Some(Hovered::BackCard(back_id.clone()));

                back_cards.push(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("back-{k}"))))
                        .role(Role::Button)
                        .aria_label(format!("Switch to {}", back_gate.action))
                        .test_support()
                        .absolute()
                        .top(top_px)
                        .left(relative(inset_frac))
                        .right(relative(inset_frac))
                        .h(px(56.))
                        .rounded(px(16.))
                        .bg(look.tray)
                        .border_1()
                        .border_color(look.line)
                        .opacity(if is_hov {
                            (base_opacity + 0.14_f32).min(1.0)
                        } else {
                            base_opacity
                        })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_bh.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(Hovered::BackCard(back_id_h.clone()))
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_bc.update(cx, |s, cx| {
                                s.front_id = Some(back_id_c.clone());
                                s.editing = false;
                                s.expanded_context = false;
                                cx.notify();
                            });
                        })
                        .into_any_element(),
                );
            }

            // Card top strip
            let mut who_parts = format!(" · {}", active_gate.kind.label());
            if let Some(at) = &active_gate.at {
                who_parts.push_str(" · ");
                who_parts.push_str(at);
            }

            let card_top = div()
                .pt(px(4.))
                .pr(px(4.))
                .pb(px(8.))
                .pl(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(render_avatar_tile(active_gate, &look))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .text_color(look.text)
                                .font_weight(FontWeight::MEDIUM)
                                .child(active_gate.agent.clone()),
                        )
                        .child(who_parts),
                )
                .when(active_gate.blocking, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .h(px(20.))
                            .px(px(7.))
                            .rounded_full()
                            .bg(look.wait_bg)
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.wait_fg)
                            .child(icon_lock(look.wait_fg))
                            .child("Blocking"),
                    )
                });

            // Data / Diff / Edit section
            let has_data = editing || !active_gate.diff.is_empty() || active_gate.input.is_some();
            let section_label = if editing && active_gate.kind == GateKind::File {
                "WHAT SHOULD CHANGE?"
            } else {
                match active_gate.kind {
                    GateKind::Tool => "ARGUMENTS",
                    GateKind::File => "CHANGES",
                    GateKind::Agent => "PROMPT",
                    GateKind::Message => "MESSAGE",
                }
            };

            let data_section = has_data.then(|| {
                let content: AnyElement = if editing {
                    div()
                        .w_full()
                        .min_h(px(76.))
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(look.well)
                        .border_1()
                        .border_color(look.focus)
                        .when(active_gate.kind == GateKind::Tool, |d| {
                            d.font_family(theme.font_mono.clone())
                        })
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .text_color(look.ink)
                        .child(Textarea::new(&editor_entity))
                        .into_any_element()
                } else if !active_gate.diff.is_empty() {
                    render_diff_well(&active_gate.diff, &theme, &look)
                } else {
                    render_input_well(
                        active_gate.input.as_deref().unwrap_or(""),
                        active_gate.kind == GateKind::Tool,
                        &theme,
                        &look,
                    )
                };

                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_height(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child(section_label),
                    )
                    .child(content)
            });

            // Optional extra context toggle + drawer
            let has_extra = !active_gate.context.is_empty() || !active_gate.files.is_empty();
            let extra_section = has_extra.then(|| {
                let st_ch = state.clone();
                let st_cc = state.clone();
                let ctx_hov = hovered == Some(Hovered::ContextToggle);
                let toggle_label = if expanded_context {
                    "Less context"
                } else {
                    "Full context"
                };

                let mut wrap = div().flex().flex_col().gap(px(8.)).child(
                    div()
                        .id(ElementId::from((self.id.clone(), "context-toggle")))
                        .role(Role::Button)
                        .aria_label(toggle_label)
                        .test_support()
                        .self_start()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if ctx_hov { look.ink } else { look.muted })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_ch.update(cx, |s, cx| {
                                s.hovered = if *h {
                                    Some(Hovered::ContextToggle)
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_cc.update(cx, |s, cx| {
                                s.expanded_context = !s.expanded_context;
                                cx.notify();
                            });
                        })
                        .child(toggle_label)
                        .child(icon_chevron(
                            if ctx_hov { look.ink } else { look.muted },
                            expanded_context,
                        )),
                );

                if expanded_context {
                    let mut drawer = div()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(look.line)
                        .flex()
                        .flex_col()
                        .gap(px(10.));

                    if !active_gate.context.is_empty() {
                        let mut list = div().flex().flex_col().gap(px(4.)).child(
                            div()
                                .text_size(px(10.))
                                .line_height(px(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.muted)
                                .child("BEFORE THIS"),
                        );
                        for (i, step) in active_gate.context.iter().enumerate() {
                            list = list.child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(6.))
                                    .text_size(px(12.))
                                    .line_height(px(17.))
                                    .text_color(look.text)
                                    .child(
                                        div()
                                            .flex_none()
                                            .font_features(tabular_figures())
                                            .text_color(look.muted)
                                            .child(format!("{}.", i + 1)),
                                    )
                                    .child(div().flex_1().min_w_0().child(step.clone())),
                            );
                        }
                        drawer = drawer.child(list);
                    }

                    if !active_gate.files.is_empty() {
                        let mut chips = div().flex().flex_wrap().gap(px(5.));
                        for f in &active_gate.files {
                            chips = chips.child(
                                div()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(look.well)
                                    .border_1()
                                    .border_color(look.line)
                                    .font_family(theme.font_mono.clone())
                                    .text_size(px(11.))
                                    .line_height(px(15.))
                                    .text_color(look.text)
                                    .child(f.clone()),
                            );
                        }
                        drawer = drawer.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .line_height(px(14.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(look.muted)
                                        .child("TOUCHES"),
                                )
                                .child(chips),
                        );
                    }

                    wrap = wrap.child(drawer);
                }

                wrap
            });

            // Inner white/dark card body
            let card_body = div()
                .p(if narrow { px(10.) } else { px(12.) })
                .rounded(px(12.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .child(active_gate.action.clone()),
                )
                .when_some(active_gate.reason.clone(), |d, reason| {
                    d.child(
                        div()
                            .mt(px(-6.))
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .text_color(look.text)
                            .child(reason),
                    )
                })
                .when_some(data_section, |d, el| d.child(el))
                .when_some(extra_section, |d, el| d.child(el));

            // Bottom actions bar
            let actions_bar: AnyElement = if editing {
                let st_ch = state.clone();
                let st_cc = state.clone();
                let cancel_hov = hovered == Some(Hovered::CancelEdit);

                let can_save = !edit_draft.trim().is_empty();
                let st_sh = state.clone();
                let st_sc = state.clone();
                let save_hov = can_save && hovered == Some(Hovered::SaveEdit);
                let gate_id_save = active_gate.id.clone();
                let draft_save = edit_draft.clone();
                let on_decide_save = self.on_decide.clone();

                div()
                    .pt(px(6.))
                    .px(px(2.))
                    .pb(px(2.))
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(px(6.))
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "edit-cancel")))
                            .role(Role::Button)
                            .aria_label("Cancel")
                            .test_support()
                            .h(px(30.))
                            .px(px(10.))
                            .rounded(px(8.))
                            .when(cancel_hov, |d| d.bg(look.fill))
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if cancel_hov { look.ink } else { look.text })
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_ch.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::CancelEdit) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_cc.update(cx, |s, cx| {
                                    s.editing = false;
                                    cx.notify();
                                });
                            })
                            .child("Cancel"),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "edit-save")))
                            .role(Role::Button)
                            .aria_label("Approve with changes")
                            .test_support()
                            .h(px(30.))
                            .px(px(12.))
                            .rounded(px(8.))
                            .bg(look.solid)
                            .opacity(if !can_save {
                                0.38
                            } else if save_hov {
                                0.88
                            } else {
                                1.0
                            })
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.on_solid)
                            .when(can_save, |d| {
                                d.cursor(CursorStyle::PointingHand)
                                    .on_hover(move |h, _, cx| {
                                        st_sh.update(cx, |s, cx| {
                                            s.hovered =
                                                if *h { Some(Hovered::SaveEdit) } else { None };
                                            cx.notify();
                                        });
                                    })
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation()
                                    })
                                    .on_click(move |_, window, cx| {
                                        let note = SharedString::from(draft_save.trim().to_owned());
                                        st_sc.update(cx, |s, cx| {
                                            s.record_decision(
                                                gate_id_save.clone(),
                                                GateStatus::Edited,
                                                Some(note.clone()),
                                                cx,
                                            );
                                        });
                                        if let Some(cb) = &on_decide_save {
                                            cb(
                                                &gate_id_save,
                                                GateDecision::ApproveWithChanges(note),
                                                window,
                                                cx,
                                            );
                                        }
                                    })
                            })
                            .child("Approve with changes"),
                    )
                    .into_any_element()
            } else {
                let edit_label = active_gate.kind.edit_button_label();
                let st_eh = state.clone();
                let st_ec = state.clone();
                let edit_hov = hovered == Some(Hovered::Edit);
                let initial_edit_text = if active_gate.kind == GateKind::File {
                    String::new()
                } else {
                    active_gate.input.as_deref().unwrap_or("").to_owned()
                };
                let edit_placeholder = if active_gate.kind == GateKind::File {
                    "e.g. Keep the old price for existing customers"
                } else {
                    "Edit input..."
                };

                let st_rh = state.clone();
                let st_rc = state.clone();
                let rej_hov = hovered == Some(Hovered::Reject);
                let gate_id_rej = active_gate.id.clone();
                let on_decide_rej = self.on_decide.clone();

                let st_ah = state.clone();
                let st_ac = state.clone();
                let app_hov = hovered == Some(Hovered::Approve);
                let gate_id_app = active_gate.id.clone();
                let on_decide_app = self.on_decide.clone();

                div()
                    .pt(px(6.))
                    .px(px(2.))
                    .pb(px(2.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "edit")))
                            .role(Role::Button)
                            .aria_label(edit_label)
                            .test_support()
                            .h(px(30.))
                            .px(px(9.))
                            .rounded(px(8.))
                            .when(edit_hov, |d| d.bg(look.fill))
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if edit_hov { look.ink } else { look.text })
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_eh.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::Edit) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_ec.update(cx, |s, cx| {
                                    s.begin_edit(
                                        initial_edit_text.clone(),
                                        edit_placeholder,
                                        window,
                                        cx,
                                    );
                                });
                            })
                            .child(icon_pencil(if edit_hov { look.ink } else { look.muted }))
                            .child(edit_label),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "reject")))
                            .role(Role::Button)
                            .aria_label("Reject")
                            .test_support()
                            .h(px(30.))
                            .px(px(12.))
                            .rounded(px(8.))
                            .bg(if rej_hov { look.fill } else { look.card })
                            .shadow(look.btn_shadow.clone())
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_rh.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::Reject) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_rc.update(cx, |s, cx| {
                                    s.record_decision(
                                        gate_id_rej.clone(),
                                        GateStatus::Rejected,
                                        None,
                                        cx,
                                    );
                                });
                                if let Some(cb) = &on_decide_rej {
                                    cb(&gate_id_rej, GateDecision::Reject, window, cx);
                                }
                            })
                            .child("Reject"),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "approve")))
                            .role(Role::Button)
                            .aria_label("Approve")
                            .test_support()
                            .h(px(30.))
                            .px(px(12.))
                            .rounded(px(8.))
                            .bg(look.solid)
                            .opacity(if app_hov { 0.88 } else { 1.0 })
                            .flex()
                            .items_center()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.on_solid)
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_ah.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::Approve) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_ac.update(cx, |s, cx| {
                                    s.record_decision(
                                        gate_id_app.clone(),
                                        GateStatus::Approved,
                                        None,
                                        cx,
                                    );
                                });
                                if let Some(cb) = &on_decide_app {
                                    cb(&gate_id_app, GateDecision::Approve, window, cx);
                                }
                            })
                            .child("Approve"),
                    )
                    .into_any_element()
            };

            let front_card = div()
                .relative()
                .w_full()
                .p(px(4.))
                .rounded(px(16.))
                .bg(look.tray)
                .shadow(look.float_shadow.clone())
                .flex()
                .flex_col()
                .child(card_top)
                .child(card_body)
                .child(actions_bar);

            let stack = div()
                .relative()
                .w_full()
                .max_w(MAX_WIDTH)
                .mx_auto()
                .pt(PEEK * 2.0)
                .children(back_cards)
                .child(front_card)
                .into_any_element();

            // After bar: holds info + pager
            let holds_el = (!active_gate.holds.is_empty()).then(|| {
                let n = active_gate.holds.len();
                let list_str = active_gate
                    .holds
                    .iter()
                    .map(|s| s.as_ref())
                    .collect::<Vec<_>>()
                    .join(", ");
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child(icon_lock(look.wait_fg))
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.wait_fg)
                            .child(format!(
                                "Holds {n} {}:",
                                if n == 1 { "step" } else { "steps" }
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_color(look.muted)
                            .child(list_str),
                    )
            });

            let pager_el = (open_len > 1).then(|| {
                let prev_id = open_list[(active_idx + open_len - 1) % open_len].id.clone();
                let next_id = open_list[(active_idx + 1) % open_len].id.clone();
                let st_ph = state.clone();
                let st_pc = state.clone();
                let st_nh = state.clone();
                let st_nc = state.clone();
                let prev_hov = hovered == Some(Hovered::PagerPrev);
                let next_hov = hovered == Some(Hovered::PagerNext);

                div()
                    .ml_auto()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "pager-prev")))
                            .role(Role::Button)
                            .aria_label("Previous gate")
                            .test_support()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(6.))
                            .when(prev_hov, |d| d.bg(look.fill))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_ph.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::PagerPrev) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_pc.update(cx, |s, cx| {
                                    s.front_id = Some(prev_id.clone());
                                    s.editing = false;
                                    s.expanded_context = false;
                                    cx.notify();
                                });
                            })
                            .child(icon_arrow_h(
                                if prev_hov { look.ink } else { look.muted },
                                true,
                            )),
                    )
                    .child(
                        div()
                            .px(px(4.))
                            .text_size(px(12.))
                            .font_features(tabular_figures())
                            .text_color(look.muted)
                            .child(format!("{} of {open_len}", active_idx + 1)),
                    )
                    .child(
                        div()
                            .id(ElementId::from((self.id.clone(), "pager-next")))
                            .role(Role::Button)
                            .aria_label("Next gate")
                            .test_support()
                            .w(px(24.))
                            .h(px(24.))
                            .rounded(px(6.))
                            .when(next_hov, |d| d.bg(look.fill))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_nh.update(cx, |s, cx| {
                                    s.hovered = if *h { Some(Hovered::PagerNext) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, _, cx| {
                                st_nc.update(cx, |s, cx| {
                                    s.front_id = Some(next_id.clone());
                                    s.editing = false;
                                    s.expanded_context = false;
                                    cx.notify();
                                });
                            })
                            .child(icon_arrow_h(
                                if next_hov { look.ink } else { look.muted },
                                false,
                            )),
                    )
            });

            let after = div()
                .w_full()
                .max_w(MAX_WIDTH)
                .mx_auto()
                .min_h(px(36.))
                .pt(px(10.))
                .px(px(2.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .when_some(holds_el, |d, el| d.child(el))
                .when_some(pager_el, |d, el| d.child(el))
                .into_any_element();

            (stack, Some(after))
        } else {
            // Empty stack card
            let (is_stopped, empty_title, empty_sub) = match phase {
                RunPhase::Stopped => (
                    true,
                    "The run stopped",
                    format!(
                        "Rejected \u{201c}{}\u{201d}",
                        stopped_gate
                            .as_ref()
                            .map(|g| g.action.as_ref())
                            .unwrap_or("gate")
                    ),
                ),
                RunPhase::Running => (
                    false,
                    "Nothing waits for you",
                    "New gates will appear here if the agent hits one.".to_owned(),
                ),
                RunPhase::Done => {
                    if total_count == 0 {
                        (
                            false,
                            "No approvals in this run",
                            "Nothing in this run requires your sign-off.".to_owned(),
                        )
                    } else {
                        let n = decided_list.len();
                        (
                            false,
                            "Every gate is through",
                            format!("{n} {} decided.", if n == 1 { "gate" } else { "gates" }),
                        )
                    }
                }
                RunPhase::Waiting => (false, "Nothing waits for you", String::new()),
            };

            let badge_circle = div()
                .w(px(26.))
                .h(px(26.))
                .rounded_full()
                .bg(if is_stopped {
                    look.danger_bg
                } else {
                    look.ok_bg
                })
                .flex()
                .items_center()
                .justify_center()
                .child(if is_stopped {
                    icon_x_mark(look.danger_fg, px(12.))
                } else {
                    icon_check_mark(look.ok_fg, px(12.))
                });

            let empty_card = div()
                .w_full()
                .max_w(MAX_WIDTH)
                .mx_auto()
                .p(px(4.))
                .rounded(px(16.))
                .bg(look.tray)
                .child(
                    div()
                        .py(px(22.))
                        .px(px(16.))
                        .rounded(px(12.))
                        .bg(look.well)
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.))
                        .child(badge_circle)
                        .child(
                            div()
                                .mt(px(2.))
                                .text_size(px(13.5))
                                .line_height(px(19.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.strong)
                                .child(empty_title),
                        )
                        .when(!empty_sub.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .text_color(look.muted)
                                    .child(empty_sub),
                            )
                        }),
                )
                .into_any_element();

            (empty_card, None)
        };

        // --- 4. Decided tray -------------------------------------------------
        let decided_tray = (!decided_list.is_empty()).then(|| {
            let mut rows = div().flex().flex_col().gap(px(3.));

            for (gate, _) in &decided_list {
                let gid = gate.id.clone();
                let is_open = expanded_decided_live.contains(&gid)
                    || self.pin.expanded_decided.contains(&gid);
                let is_hov = hovered == Some(Hovered::DecidedRow(gid.clone()));
                let is_rejected = gate.status == GateStatus::Rejected;

                let mark = div()
                    .flex_none()
                    .w(px(14.))
                    .h(px(14.))
                    .rounded_full()
                    .bg(if is_rejected {
                        look.danger_bg
                    } else {
                        look.ok_bg
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if is_rejected {
                        icon_x_mark(look.danger_fg, px(8.))
                    } else {
                        icon_check_mark(look.ok_fg, px(8.))
                    });

                let outcome_el: AnyElement = match gate.status {
                    GateStatus::Rejected => div()
                        .flex_none()
                        .px(px(6.))
                        .py(px(1.))
                        .rounded(px(5.))
                        .bg(look.danger_bg)
                        .text_size(px(11.))
                        .line_height(px(15.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.danger_fg)
                        .child("Stopped the run")
                        .into_any_element(),
                    GateStatus::Edited => div()
                        .flex_none()
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child("Approved with changes")
                        .into_any_element(),
                    GateStatus::Approved | GateStatus::Pending => div()
                        .flex_none()
                        .text_size(px(11.5))
                        .text_color(look.muted)
                        .child("Approved")
                        .into_any_element(),
                };

                let st_rh = state.clone();
                let st_rc = state.clone();
                let gid_h = gid.clone();
                let gid_c = gid.clone();

                let head_btn = div()
                    .id(ElementId::from((self.id.clone(), format!("decided-{gid}"))))
                    .role(Role::Button)
                    .aria_label(gate.action.clone())
                    .test_support()
                    .w_full()
                    .min_h(px(32.))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_rh.update(cx, |s, cx| {
                            s.hovered = if *h {
                                Some(Hovered::DecidedRow(gid_h.clone()))
                            } else {
                                None
                            };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_rc.update(cx, |s, cx| {
                            if !s.expanded_decided.remove(&gid_c) {
                                s.expanded_decided.insert(gid_c.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(mark)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(gate.action.clone()),
                    )
                    .when(!narrow, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .text_color(look.muted)
                                .child(gate.agent.clone()),
                        )
                    })
                    .child(outcome_el)
                    .when_some(gate.at.clone(), |d, at| {
                        d.child(
                            div()
                                .flex_none()
                                .text_size(px(11.5))
                                .text_color(look.faint)
                                .child(format!("· {at}")),
                        )
                    })
                    .child(icon_chevron(
                        if is_hov { look.ink } else { look.muted },
                        is_open,
                    ));

                let mut row_card = div()
                    .rounded(px(9.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .flex_col()
                    .child(head_btn);

                if is_open {
                    let mut body = div()
                        .border_t_1()
                        .border_color(look.line)
                        .p(px(10.))
                        .flex()
                        .flex_col()
                        .gap(px(8.));

                    if let Some(reason) = &gate.reason {
                        body = body.child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(look.text)
                                .child(reason.clone()),
                        );
                    }
                    if let Some(note) = &gate.note {
                        body = body.child(
                            div()
                                .px(px(9.))
                                .py(px(6.))
                                .rounded(px(7.))
                                .bg(if is_rejected {
                                    look.danger_bg
                                } else {
                                    look.well
                                })
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(if is_rejected {
                                    look.danger_fg
                                } else {
                                    look.ink
                                })
                                .child(note.clone()),
                        );
                    }
                    if !gate.diff.is_empty() {
                        body = body.child(render_diff_well(&gate.diff, &theme, &look));
                    } else if let Some(input) = &gate.input {
                        body = body.child(render_input_well(
                            input,
                            gate.kind == GateKind::Tool,
                            &theme,
                            &look,
                        ));
                    }

                    row_card = row_card.child(body);
                }

                rows = rows.child(row_card);
            }

            div()
                .w_full()
                .max_w(MAX_WIDTH)
                .mx_auto()
                .mt(px(6.))
                .p(px(4.))
                .rounded(px(14.))
                .bg(look.tray)
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .pt(px(2.))
                        .px(px(8.))
                        .text_size(px(10.))
                        .line_height(px(14.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.muted)
                        .child("DECIDED"),
                )
                .child(rows)
        });

        let st_measure = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_measure.update(cx, |s, _| s.measured_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(summary_block)
            .child(stack_block)
            .when_some(after_block, |d, el| d.child(el))
            .when_some(decided_tray, |d, el| d.child(el))
    }
}

// --- Sub-renderers & vector icons --------------------------------------------

fn render_avatar_tile(gate: &ApprovalGate, look: &Look) -> AnyElement {
    let inner: AnyElement = match gate.resolved_avatar() {
        GateAgentAvatar::Claude => icon_claude(),
        GateAgentAvatar::Gemini => icon_gemini(),
        GateAgentAvatar::Initials => div()
            .text_size(px(9.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.text)
            .child(agent_initials(&gate.agent))
            .into_any_element(),
    };

    div()
        .flex_none()
        .w(px(20.))
        .h(px(20.))
        .rounded(px(5.))
        .bg(look.card)
        .shadow(look.tile_shadow.clone())
        .flex()
        .items_center()
        .justify_center()
        .child(inner)
        .into_any_element()
}

fn render_diff_well(files: &[GateDiffFile], theme: &RiffTheme, look: &Look) -> AnyElement {
    let mut wrap = div()
        .w_full()
        .max_h(px(128.))
        .overflow_hidden()
        .py(px(6.))
        .rounded(px(8.))
        .bg(look.well)
        .border_1()
        .border_color(look.line)
        .flex()
        .flex_col()
        .gap(px(4.));

    for (fi, file) in files.iter().enumerate() {
        let mut file_box = div().flex().flex_col().child(
            div()
                .px(px(10.))
                .when(fi > 0, |d| d.pt(px(4.)))
                .pb(px(2.))
                .font_family(theme.font_mono.clone())
                .text_size(px(11.))
                .line_height(px(16.))
                .text_color(look.muted)
                .child(file.file.clone()),
        );
        for line in &file.lines {
            let (sigil, bg, fg) = match line.kind {
                DiffLineKind::Add => ("+", Some(look.add_bg), look.add_fg),
                DiffLineKind::Del => ("\u{2212}", Some(look.del_bg), look.del_fg),
                DiffLineKind::Ctx => (" ", None, look.ink),
            };
            file_box = file_box.child(
                div()
                    .w_full()
                    .px(px(10.))
                    .when_some(bg, |d, c| d.bg(c))
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .font_family(theme.font_mono.clone())
                    .text_size(px(11.5))
                    .line_height(px(17.))
                    .text_color(fg)
                    .child(div().flex_none().w(px(8.)).child(sigil))
                    .child(div().flex_1().min_w_0().child(line.text.clone())),
            );
        }
        wrap = wrap.child(file_box);
    }

    wrap.into_any_element()
}

fn render_input_well(text: &str, mono: bool, theme: &RiffTheme, look: &Look) -> AnyElement {
    div()
        .w_full()
        .max_h(px(128.))
        .overflow_hidden()
        .py(px(8.))
        .px(px(10.))
        .rounded(px(8.))
        .bg(look.well)
        .border_1()
        .border_color(look.line)
        .when(mono, |d| d.font_family(theme.font_mono.clone()))
        .text_size(if mono { px(11.5) } else { px(12.5) })
        .line_height(if mono { px(17.) } else { px(18.) })
        .text_color(look.ink)
        .child(text.to_owned())
        .into_any_element()
}

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn pulse_dot(color: Hsla, elapsed_ms: f32, frozen: bool, reduce_motion: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(6.))
        .h(px(6.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    if !frozen && !reduce_motion {
                        window.request_animation_frame();
                    }
                    let phase = (elapsed_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;
                    let alpha = if reduce_motion || frozen {
                        1.0
                    } else {
                        0.45 + 0.55 * (0.5 + 0.5 * (phase * 2.0 * PI).cos())
                    };
                    let col = Hsla {
                        a: color.a * alpha,
                        ..color
                    };
                    paint_circle(b.center(), b.size.width * 0.5, col, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_stacked_cards(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.3 / 16.0);
                    let mut pb = PathBuilder::stroke(sw);
                    // Back card top peek
                    pb.move_to(p16(b, 4.5, 4.5));
                    pb.line_to(p16(b, 11.5, 4.5));
                    // Front rounded box outline
                    pb.move_to(p16(b, 3.0, 6.8));
                    pb.line_to(p16(b, 13.0, 6.8));
                    pb.line_to(p16(b, 13.0, 13.0));
                    pb.line_to(p16(b, 3.0, 13.0));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_lock(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(11.))
        .h(px(11.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let sw = b.size.width * (1.5 / 16.0);
                    let mut pb = PathBuilder::stroke(sw);
                    // Shackle
                    pb.move_to(p16(b, 5.2, 7.2));
                    pb.line_to(p16(b, 5.2, 5.2));
                    pb.cubic_bezier_to(p16(b, 10.8, 5.2), p16(b, 5.2, 2.5), p16(b, 10.8, 2.5));
                    pb.line_to(p16(b, 10.8, 7.2));
                    // Body
                    pb.move_to(p16(b, 3.5, 7.2));
                    pb.line_to(p16(b, 12.5, 7.2));
                    pb.line_to(p16(b, 12.5, 13.5));
                    pb.line_to(p16(b, 3.5, 13.5));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_pencil(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 16.0));
                    pb.move_to(p16(b, 11.2, 2.8));
                    pb.line_to(p16(b, 13.2, 4.8));
                    pb.line_to(p16(b, 5.4, 12.6));
                    pb.line_to(p16(b, 2.8, 13.2));
                    pb.line_to(p16(b, 3.4, 10.6));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_chevron(color: Hsla, open: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
                    if open {
                        pb.move_to(p16(b, 4.5, 10.0));
                        pb.line_to(p16(b, 8.0, 6.2));
                        pb.line_to(p16(b, 11.5, 10.0));
                    } else {
                        pb.move_to(p16(b, 4.5, 6.2));
                        pb.line_to(p16(b, 8.0, 10.0));
                        pb.line_to(p16(b, 11.5, 6.2));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_arrow_h(color: Hsla, left: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 16.0));
                    if left {
                        pb.move_to(p16(b, 9.8, 4.2));
                        pb.line_to(p16(b, 6.0, 8.0));
                        pb.line_to(p16(b, 9.8, 11.8));
                    } else {
                        pb.move_to(p16(b, 6.2, 4.2));
                        pb.line_to(p16(b, 10.0, 8.0));
                        pb.line_to(p16(b, 6.2, 11.8));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check_mark(color: Hsla, sz: Pixels) -> AnyElement {
    div()
        .flex_none()
        .w(sz)
        .h(sz)
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.9 / 16.0));
                    pb.move_to(p16(b, 3.8, 8.4));
                    pb.line_to(p16(b, 6.8, 11.4));
                    pb.line_to(p16(b, 12.4, 5.2));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_x_mark(color: Hsla, sz: Pixels) -> AnyElement {
    div()
        .flex_none()
        .w(sz)
        .h(sz)
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.9 / 16.0));
                    pb.move_to(p16(b, 4.5, 4.5));
                    pb.line_to(p16(b, 11.5, 11.5));
                    pb.move_to(p16(b, 11.5, 4.5));
                    pb.line_to(p16(b, 4.5, 11.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_claude() -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let w = b.size.width;
                    let cx = b.origin.x + w * 0.5;
                    let cy = b.origin.y + b.size.height * 0.5;
                    let r_out = w * 0.46;
                    let r_in = w * 0.14;
                    let mut pb = PathBuilder::stroke(w * 0.095);
                    for i in 0..12 {
                        let a = (i as f32) * (PI / 6.0) - 0.15;
                        let len = if i % 2 == 0 { r_out } else { r_out * 0.88 };
                        pb.move_to(point(cx + r_in * a.cos(), cy + r_in * a.sin()));
                        pb.line_to(point(cx + len * a.cos(), cy + len * a.sin()));
                    }
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, hex(0xd97757));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_gemini() -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b, _, window, _| {
                    let mut pb = PathBuilder::fill();
                    pb.move_to(p16(b, 8.0, 1.5));
                    pb.cubic_bezier_to(p16(b, 14.5, 8.0), p16(b, 8.8, 5.8), p16(b, 10.2, 7.2));
                    pb.cubic_bezier_to(p16(b, 8.0, 14.5), p16(b, 10.2, 8.8), p16(b, 8.8, 10.2));
                    pb.cubic_bezier_to(p16(b, 1.5, 8.0), p16(b, 7.2, 10.2), p16(b, 5.8, 8.8));
                    pb.cubic_bezier_to(p16(b, 8.0, 1.5), p16(b, 5.8, 7.2), p16(b, 7.2, 5.8));
                    pb.close();
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, hex(0x4285f4));
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
