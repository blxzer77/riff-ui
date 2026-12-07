//! riff-uiux `FlowBuilder`: interactive visual workflow builder with trigger,
//! action, agent, wait, and branching steps, inline `+` template insertion
//! menus, undoable removal, and live test-run execution indicators.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, Font,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, deferred,
    div, font, point, px, relative, size,
};

use crate::paint::{paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{CARD_W, CARD_W_NARROW, DEFAULT_HEIGHT, Look, NARROW_BP};

const DEFAULT_NAME: &str = "Untitled workflow";
const SPIN_PERIOD_MS: f32 = 900.0;
const SWEEP_PERIOD_MS: f32 = 1400.0;

pub type StepsChangeHandler = Rc<dyn Fn(&[FlowStep], &mut Window, &mut App) + 'static>;
pub type SelectHandler = Rc<dyn Fn(Option<&str>, &mut Window, &mut App) + 'static>;
pub type VoidHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Semantic category of a [`FlowStep`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlowStepKind {
    Trigger,
    #[default]
    Action,
    Agent,
    Branch,
    Wait,
}

impl FlowStepKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Trigger => "Trigger",
            Self::Action => "Action",
            Self::Agent => "Agent",
            Self::Branch => "Branch",
            Self::Wait => "Wait",
        }
    }
}

/// Icon glyph displayed in a step's 26×26 icon tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowIcon {
    Webhook,
    Schedule,
    Form,
    Mail,
    Message,
    Slack,
    Database,
    Http,
    Wait,
    Branch,
    User,
    Task,
    Flash,
}

impl FlowIcon {
    pub fn default_for_kind(kind: FlowStepKind) -> Self {
        match kind {
            FlowStepKind::Branch => Self::Branch,
            FlowStepKind::Wait => Self::Wait,
            FlowStepKind::Trigger => Self::Flash,
            FlowStepKind::Action | FlowStepKind::Agent => Self::Task,
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "webhook" => Some(Self::Webhook),
            "schedule" => Some(Self::Schedule),
            "form" => Some(Self::Form),
            "mail" => Some(Self::Mail),
            "message" => Some(Self::Message),
            "slack" => Some(Self::Slack),
            "database" => Some(Self::Database),
            "http" => Some(Self::Http),
            "wait" => Some(Self::Wait),
            "branch" => Some(Self::Branch),
            "user" => Some(Self::User),
            "task" => Some(Self::Task),
            "flash" => Some(Self::Flash),
            _ => None,
        }
    }
}

/// Execution state for a step or branch path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlowStepStatus {
    #[default]
    Idle,
    Running,
    Done,
    Failed,
    Skipped,
}

/// One labeled branch lane beneath a [`FlowStepKind::Branch`] step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowPath {
    pub id: SharedString,
    pub label: SharedString,
    pub steps: Vec<FlowStep>,
}

impl FlowPath {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            steps: Vec::new(),
        }
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = FlowStep>) -> Self {
        self.steps = steps.into_iter().collect();
        self
    }
}

/// One workflow step node inside [`FlowBuilder`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowStep {
    pub id: SharedString,
    pub kind: FlowStepKind,
    pub title: SharedString,
    pub detail: Option<SharedString>,
    pub note: Option<SharedString>,
    pub icon: Option<FlowIcon>,
    pub paths: Vec<FlowPath>,
}

impl FlowStep {
    pub fn new(
        id: impl Into<SharedString>,
        kind: FlowStepKind,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            title: title.into(),
            detail: None,
            note: None,
            icon: None,
            paths: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let n = note.into();
        self.note = (!n.is_empty()).then_some(n);
        self
    }

    pub fn icon(mut self, icon: FlowIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn paths(mut self, paths: impl IntoIterator<Item = FlowPath>) -> Self {
        self.paths = paths.into_iter().collect();
        self
    }
}

/// Template entry displayed in the `+` step picker or empty-state trigger menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowTemplate {
    pub kind: FlowStepKind,
    pub title: SharedString,
    pub detail: Option<SharedString>,
    pub note: Option<SharedString>,
    pub icon: Option<FlowIcon>,
    pub path_labels: Vec<SharedString>,
}

impl FlowTemplate {
    pub fn new(kind: FlowStepKind, title: impl Into<SharedString>) -> Self {
        Self {
            kind,
            title: title.into(),
            detail: None,
            note: None,
            icon: None,
            path_labels: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn icon(mut self, icon: FlowIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn path_labels(
        mut self,
        labels: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.path_labels = labels.into_iter().map(Into::into).collect();
        self
    }

    fn instantiate(&self, seq: usize) -> FlowStep {
        let id: SharedString = format!("step-{seq}").into();
        let paths = self
            .path_labels
            .iter()
            .enumerate()
            .map(|(i, label)| FlowPath::new(format!("{id}-path-{i}"), label.clone()))
            .collect();
        FlowStep {
            id,
            kind: self.kind,
            title: self.title.clone(),
            detail: self.detail.clone(),
            note: self.note.clone(),
            icon: self.icon,
            paths,
        }
    }
}

/// Default 7 step templates matching upstream `flow-builder.tsx`.
pub fn default_templates() -> Vec<FlowTemplate> {
    vec![
        FlowTemplate::new(FlowStepKind::Agent, "Ask an agent")
            .detail("Agent")
            .note("Reads, decides, writes"),
        FlowTemplate::new(FlowStepKind::Action, "Send email")
            .detail("Mail")
            .icon(FlowIcon::Mail),
        FlowTemplate::new(FlowStepKind::Action, "Post message")
            .detail("Slack")
            .icon(FlowIcon::Message),
        FlowTemplate::new(FlowStepKind::Action, "Update record")
            .detail("Database")
            .icon(FlowIcon::Database),
        FlowTemplate::new(FlowStepKind::Action, "HTTP request")
            .detail("POST")
            .icon(FlowIcon::Http),
        FlowTemplate::new(FlowStepKind::Branch, "If / else")
            .detail("Condition")
            .icon(FlowIcon::Branch)
            .path_labels(["Yes", "No"]),
        FlowTemplate::new(FlowStepKind::Wait, "Wait")
            .detail("Delay")
            .icon(FlowIcon::Wait),
    ]
}

/// Default 3 trigger templates matching upstream `flow-builder.tsx`.
pub fn default_triggers() -> Vec<FlowTemplate> {
    vec![
        FlowTemplate::new(FlowStepKind::Trigger, "Webhook")
            .detail("POST /hook")
            .icon(FlowIcon::Webhook),
        FlowTemplate::new(FlowStepKind::Trigger, "Schedule")
            .detail("Every day at 9:00")
            .icon(FlowIcon::Schedule),
        FlowTemplate::new(FlowStepKind::Trigger, "Form submitted")
            .detail("Contact form")
            .icon(FlowIcon::Form),
    ]
}

/// Deterministic overrides for stories and snapshot tests.
#[derive(Clone, Debug, Default)]
pub struct FlowBuilderPin {
    pub freeze: Option<Duration>,
}

/// Recursively counts all steps across root and nested branch paths.
pub fn count_steps(steps: &[FlowStep]) -> usize {
    steps
        .iter()
        .map(|s| 1 + s.paths.iter().map(|p| count_steps(&p.steps)).sum::<usize>())
        .sum()
}

/// Finds a step by ID anywhere in the workflow tree.
pub fn find_step<'a>(steps: &'a [FlowStep], id: &str) -> Option<&'a FlowStep> {
    for step in steps {
        if step.id.as_ref() == id {
            return Some(step);
        }
        for path in &step.paths {
            if let Some(found) = find_step(&path.steps, id) {
                return Some(found);
            }
        }
    }
    None
}

/// Returns whether a step may be removed (root trigger cannot be removed when `total > 1`).
pub fn can_remove_step(steps: &[FlowStep], id: &str) -> bool {
    if find_step(steps, id).is_none() {
        return false;
    }
    let is_root_trigger = steps.first().is_some_and(|s| s.id.as_ref() == id);
    !(is_root_trigger && count_steps(steps) > 1)
}

/// Inserts `step` at `index` inside the root lane (`parent_path_id == None`) or a branch path.
pub fn insert_step_at(
    steps: &[FlowStep],
    parent_path_id: Option<&str>,
    index: usize,
    step: FlowStep,
) -> Vec<FlowStep> {
    if parent_path_id.is_none() {
        let mut next = steps.to_vec();
        let at = index.min(next.len());
        next.insert(at, step);
        return next;
    }
    let target = parent_path_id.unwrap();
    let mut slot = Some(step);
    insert_into_path(steps, target, index, &mut slot)
}

fn insert_into_path(
    steps: &[FlowStep],
    target_path: &str,
    index: usize,
    pending: &mut Option<FlowStep>,
) -> Vec<FlowStep> {
    steps
        .iter()
        .map(|s| {
            let mut copy = s.clone();
            copy.paths = s
                .paths
                .iter()
                .map(|p| {
                    let mut p_copy = p.clone();
                    if p.id.as_ref() == target_path {
                        if let Some(item) = pending.take() {
                            let at = index.min(p_copy.steps.len());
                            p_copy.steps.insert(at, item);
                        }
                    } else if pending.is_some() {
                        p_copy.steps = insert_into_path(&p.steps, target_path, index, pending);
                    }
                    p_copy
                })
                .collect();
            copy
        })
        .collect()
}

/// Removes the step matching `id` anywhere in the workflow tree.
pub fn remove_step_by_id(steps: &[FlowStep], id: &str) -> (Vec<FlowStep>, Option<FlowStep>) {
    let mut out = Vec::with_capacity(steps.len());
    let mut removed = None;
    for s in steps {
        if s.id.as_ref() == id && removed.is_none() {
            removed = Some(s.clone());
            continue;
        }
        let mut copy = s.clone();
        if removed.is_none() && !s.paths.is_empty() {
            copy.paths = s
                .paths
                .iter()
                .map(|p| {
                    let mut p_copy = p.clone();
                    if removed.is_none() {
                        let (next_steps, found) = remove_step_by_id(&p.steps, id);
                        p_copy.steps = next_steps;
                        if found.is_some() {
                            removed = found;
                        }
                    }
                    p_copy
                })
                .collect();
        }
        out.push(copy);
    }
    (out, removed)
}

/// Moves step `id` by `delta` (`-1` up, `+1` down) within its lane, preserving the root trigger.
pub fn move_step_by_id(steps: &[FlowStep], id: &str, delta: isize) -> Option<Vec<FlowStep>> {
    move_in_lane(steps, id, delta, true)
}

fn move_in_lane(
    steps: &[FlowStep],
    id: &str,
    delta: isize,
    is_root: bool,
) -> Option<Vec<FlowStep>> {
    if let Some(idx) = steps.iter().position(|s| s.id.as_ref() == id) {
        if is_root && idx == 0 {
            return None;
        }
        let min_idx: isize = if is_root { 1 } else { 0 };
        let target = idx as isize + delta;
        if target < min_idx || target >= steps.len() as isize {
            return None;
        }
        let mut next = steps.to_vec();
        let item = next.remove(idx);
        next.insert(target as usize, item);
        return Some(next);
    }

    for (si, s) in steps.iter().enumerate() {
        for (pi, p) in s.paths.iter().enumerate() {
            if let Some(updated_lane) = move_in_lane(&p.steps, id, delta, false) {
                let mut next = steps.to_vec();
                next[si].paths[pi].steps = updated_lane;
                return Some(next);
            }
        }
    }
    None
}

fn collect_step_ids(steps: &[FlowStep], out: &mut Vec<SharedString>) {
    for s in steps {
        out.push(s.id.clone());
        for p in &s.paths {
            collect_step_ids(&p.steps, out);
        }
    }
}

/// Deterministic 3×3 symmetric pixel mark for agent steps (`l(id)`).
pub fn pixel_mark(id: &str) -> [bool; 9] {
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

/// Formats a step duration in milliseconds (`420ms`, `1.4s`, `2m 05s`).
pub fn format_step_duration(ms: u64) -> String {
    if ms < 1_000 {
        format!("{ms}ms")
    } else if ms < 60_000 {
        let secs = ((ms as f64 / 1000.0) * 10.0).round() / 10.0;
        let s = format!("{secs:.1}");
        format!("{}s", s.strip_suffix(".0").unwrap_or(&s))
    } else {
        let total = ms / 1_000;
        format!("{}m {:02}s", total / 60, total % 60)
    }
}

fn default_activity_note(step: &FlowStep, is_root_trigger: bool) -> SharedString {
    if let Some(note) = &step.note {
        return note.clone();
    }
    if is_root_trigger || step.kind == FlowStepKind::Trigger {
        return "Starts the flow".into();
    }
    match step.kind {
        FlowStepKind::Trigger => "Starts the flow".into(),
        FlowStepKind::Branch => match step.paths.as_slice() {
            [a, b, ..] => format!("Goes on as {} or {}", a.label, b.label).into(),
            [a] => format!("Goes on as {}", a.label).into(),
            [] => "Branches the flow".into(),
        },
        FlowStepKind::Wait => "Holds, then carries on".into(),
        FlowStepKind::Agent => "Reads, decides, writes".into(),
        FlowStepKind::Action => "Runs one action".into(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct MenuAnchor {
    parent_path_id: Option<SharedString>,
    index: usize,
    is_trigger: bool,
}

#[derive(Clone, Debug)]
struct UndoSnapshot {
    title: SharedString,
    previous_steps: Vec<FlowStep>,
    previous_selected: Option<SharedString>,
}

struct FlowState {
    steps: Vec<FlowStep>,
    selected: Option<SharedString>,
    menu: Option<MenuAnchor>,
    undo: Option<UndoSnapshot>,
    next_seq: usize,
    root_width: Cell<Pixels>,
    focus: FocusHandle,
    started: Instant,
}

impl FlowState {
    fn new(steps: Vec<FlowStep>, selected: Option<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            steps,
            selected,
            menu: None,
            undo: None,
            next_seq: 1,
            root_width: Cell::new(px(640.)),
            focus: cx.focus_handle(),
            started: Instant::now(),
        }
    }
}

struct RenderCtx<'a> {
    root_id: &'a ElementId,
    look: &'a Look,
    tnum_font: &'a Font,
    state: Entity<FlowState>,
    focus: FocusHandle,
    all_steps: &'a [FlowStep],
    controlled_steps: bool,
    controlled_selected: bool,
    selected: Option<&'a str>,
    open_menu: Option<&'a MenuAnchor>,
    templates: &'a [FlowTemplate],
    status: &'a HashMap<SharedString, FlowStepStatus>,
    durations_ms: &'a HashMap<SharedString, u64>,
    is_running: bool,
    card_w: Pixels,
    outer_r: Pixels,
    inner_r: Pixels,
    spin_angle: f32,
    sweep_pos: f32,
    on_steps_change: Option<StepsChangeHandler>,
    on_select: Option<SelectHandler>,
}

/// Interactive visual workflow builder matching riff-uiux `FlowBuilder`.
#[derive(IntoElement)]
pub struct FlowBuilder {
    id: ElementId,
    name: SharedString,
    steps: Option<Vec<FlowStep>>,
    default_steps: Vec<FlowStep>,
    on_steps_change: Option<StepsChangeHandler>,
    templates: Vec<FlowTemplate>,
    triggers: Vec<FlowTemplate>,
    status: HashMap<SharedString, FlowStepStatus>,
    durations_ms: HashMap<SharedString, u64>,
    selected: Option<Option<SharedString>>,
    default_selected: Option<SharedString>,
    on_select: Option<SelectHandler>,
    on_run: Option<VoidHandler>,
    on_stop: Option<VoidHandler>,
    height: Pixels,
    width: Option<Pixels>,
    pin: Option<FlowBuilderPin>,
}

impl FlowBuilder {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: DEFAULT_NAME.into(),
            steps: None,
            default_steps: Vec::new(),
            on_steps_change: None,
            templates: default_templates(),
            triggers: default_triggers(),
            status: HashMap::new(),
            durations_ms: HashMap::new(),
            selected: None,
            default_selected: None,
            on_select: None,
            on_run: None,
            on_stop: None,
            height: DEFAULT_HEIGHT,
            width: None,
            pin: None,
        }
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = name.into();
        self
    }

    pub fn steps(mut self, steps: impl IntoIterator<Item = FlowStep>) -> Self {
        self.steps = Some(steps.into_iter().collect());
        self
    }

    pub fn default_steps(mut self, steps: impl IntoIterator<Item = FlowStep>) -> Self {
        self.default_steps = steps.into_iter().collect();
        self
    }

    pub fn on_steps_change(
        mut self,
        handler: impl Fn(&[FlowStep], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_steps_change = Some(Rc::new(handler));
        self
    }

    pub fn templates(mut self, templates: impl IntoIterator<Item = FlowTemplate>) -> Self {
        self.templates = templates.into_iter().collect();
        self
    }

    pub fn triggers(mut self, triggers: impl IntoIterator<Item = FlowTemplate>) -> Self {
        self.triggers = triggers.into_iter().collect();
        self
    }

    pub fn status(
        mut self,
        status: impl IntoIterator<Item = (impl Into<SharedString>, FlowStepStatus)>,
    ) -> Self {
        self.status = status.into_iter().map(|(k, v)| (k.into(), v)).collect();
        self
    }

    pub fn durations_ms(
        mut self,
        durations: impl IntoIterator<Item = (impl Into<SharedString>, u64)>,
    ) -> Self {
        self.durations_ms = durations.into_iter().map(|(k, v)| (k.into(), v)).collect();
        self
    }

    pub fn selected(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.selected = Some(id.map(Into::into));
        self
    }

    pub fn default_selected(mut self, id: impl Into<SharedString>) -> Self {
        self.default_selected = Some(id.into());
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&str>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn on_run(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_run = Some(Rc::new(handler));
        self
    }

    pub fn on_stop(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(handler));
        self
    }

    pub fn height(mut self, height: Pixels) -> Self {
        self.height = height;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: FlowBuilderPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for FlowBuilder {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let init_steps = self.default_steps.clone();
        let init_selected = self.default_selected.clone();
        let state: Entity<FlowState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                FlowState::new(init_steps, init_selected, cx)
            });

        let (state_steps, state_selected, open_menu, undo_snap, measured_w, focus, started) = {
            let s = state.read(cx);
            (
                s.steps.clone(),
                s.selected.clone(),
                s.menu.clone(),
                s.undo.clone(),
                self.width.unwrap_or_else(|| s.root_width.get()),
                s.focus.clone(),
                s.started,
            )
        };

        let controlled_steps = self.steps.is_some();
        let controlled_selected = self.selected.is_some();
        let active_steps: Vec<FlowStep> = self.steps.unwrap_or(state_steps);
        let active_selected: Option<SharedString> = match self.selected {
            Some(sel) => sel,
            None => state_selected,
        };

        let narrow = measured_w <= NARROW_BP;
        let card_w = if narrow { CARD_W_NARROW } else { CARD_W };
        let outer_r = theme.radius_lg;
        let inner_r = (theme.radius_lg - px(4.)).max(px(4.));

        let total_steps = count_steps(&active_steps);
        let is_running = self.status.values().any(|s| *s == FlowStepStatus::Running);

        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.0)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.0);
        if is_running && !is_frozen {
            window.request_animation_frame();
        }
        let spin_angle = if is_running && !is_frozen {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        } else {
            0.0
        };
        let sweep_pos = if is_running && !is_frozen {
            let p = (anim_ms % SWEEP_PERIOD_MS) / SWEEP_PERIOD_MS;
            -0.35 + p * 1.35
        } else {
            0.29
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // --- Header ---
        let step_count_str = if total_steps == 1 {
            "1 step".to_owned()
        } else {
            format!("{total_steps} steps")
        };

        let action_btn: AnyElement = if is_running && self.on_stop.is_some() {
            let cb = self.on_stop.clone();
            div()
                .id(ElementId::from((self.id.clone(), "stop")))
                .role(Role::Button)
                .aria_label("Stop")
                .test_support()
                .flex_none()
                .h(px(32.))
                .pl(px(11.))
                .pr(px(14.))
                .rounded_full()
                .bg(look.danger_bg)
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor(CursorStyle::PointingHand)
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.danger_fg)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if let Some(f) = &cb {
                        f(window, cx);
                    }
                })
                .child(icon_stop(look.danger_fg))
                .child("Stop")
                .into_any_element()
        } else {
            let disabled = is_running || total_steps < 2 || self.on_run.is_none();
            let cb = self.on_run.clone();
            div()
                .id(ElementId::from((self.id.clone(), "run")))
                .role(Role::Button)
                .aria_label("Run test")
                .test_support()
                .flex_none()
                .h(px(32.))
                .pl(px(11.))
                .pr(px(14.))
                .rounded_full()
                .bg(look.solid)
                .flex()
                .items_center()
                .gap(px(6.))
                .when(disabled, |d| d.opacity(0.4))
                .when(!disabled, |d| d.cursor(CursorStyle::PointingHand))
                .text_size(px(13.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.on_solid)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if !disabled && let Some(f) = &cb {
                        f(window, cx);
                    }
                })
                .child(icon_play(look.on_solid))
                .child("Run test")
                .into_any_element()
        };

        let header = div()
            .w_full()
            .min_h(px(32.))
            .mb(px(4.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.strong)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(self.name.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(step_count_str),
                    ),
            )
            .child(action_btn);

        // --- Canvas Body ---
        let rctx = RenderCtx {
            root_id: &self.id,
            look: &look,
            tnum_font: &tnum_font,
            state: state.clone(),
            focus: focus.clone(),
            all_steps: &active_steps,
            controlled_steps,
            controlled_selected,
            selected: if is_running {
                None
            } else {
                active_selected.as_deref()
            },
            open_menu: if is_running { None } else { open_menu.as_ref() },
            templates: &self.templates,
            status: &self.status,
            durations_ms: &self.durations_ms,
            is_running,
            card_w,
            outer_r,
            inner_r,
            spin_angle,
            sweep_pos,
            on_steps_change: self.on_steps_change.clone(),
            on_select: self.on_select.clone(),
        };

        let canvas_inner: AnyElement = if active_steps.is_empty() {
            render_empty_trigger(&rctx, &self.triggers)
        } else {
            render_lane(&rctx, &active_steps, None, None, true, false)
        };

        let st_bg = state.clone();
        let on_sel_bg = self.on_select.clone();
        let canvas_el = div()
            .id(ElementId::from((self.id.clone(), "canvas")))
            .role(Role::Group)
            .aria_label("Workflow canvas")
            .w_full()
            .h(self.height)
            .overflow_scroll()
            .pt(if narrow { px(20.) } else { px(24.) })
            .px(if narrow { px(8.) } else { px(16.) })
            .pb(if narrow { px(24.) } else { px(28.) })
            .flex()
            .flex_col()
            .items_center()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                let mut cleared_sel = false;
                st_bg.update(cx, |s, cx| {
                    let mut dirty = false;
                    if s.menu.is_some() {
                        s.menu = None;
                        dirty = true;
                    }
                    if !controlled_selected && s.selected.is_some() {
                        s.selected = None;
                        cleared_sel = true;
                        dirty = true;
                    }
                    if dirty {
                        cx.notify();
                    }
                });
                if cleared_sel && let Some(cb) = &on_sel_bg {
                    cb(None, window, cx);
                }
            })
            .child(canvas_inner);

        // --- Footer ---
        let footer = render_footer(
            &self.id,
            &look,
            &active_steps,
            &self.status,
            active_selected.as_deref(),
            is_running,
            undo_snap.as_ref(),
            state.clone(),
            controlled_steps,
            controlled_selected,
            self.on_steps_change.clone(),
            self.on_select.clone(),
        );

        // Keyboard shortcuts on root container
        let st_key = state.clone();
        let steps_key = active_steps.clone();
        let selected_key = active_selected.clone();
        let on_steps_key = self.on_steps_change.clone();
        let on_sel_key = self.on_select.clone();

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
            .aria_label(SharedString::from(format!("Workflow: {}", self.name)))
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
                if is_running {
                    return;
                }
                match ev.keystroke.key.as_str() {
                    "escape" => {
                        let had_menu = st_key.read(cx).menu.is_some();
                        if had_menu {
                            st_key.update(cx, |s, cx| {
                                s.menu = None;
                                cx.notify();
                            });
                            cx.stop_propagation();
                        } else if selected_key.is_some() {
                            if !controlled_selected {
                                st_key.update(cx, |s, cx| {
                                    s.selected = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_sel_key {
                                cb(None, window, cx);
                            }
                            cx.stop_propagation();
                        }
                    }
                    "backspace" | "delete" => {
                        if let Some(sel_id) = &selected_key
                            && can_remove_step(&steps_key, sel_id)
                        {
                            let (next_steps, removed) = remove_step_by_id(&steps_key, sel_id);
                            if let Some(rem) = removed {
                                st_key.update(cx, |s, cx| {
                                    s.undo = Some(UndoSnapshot {
                                        title: rem.title.clone(),
                                        previous_steps: steps_key.clone(),
                                        previous_selected: Some(sel_id.clone()),
                                    });
                                    s.menu = None;
                                    if !controlled_steps {
                                        s.steps = next_steps.clone();
                                    }
                                    if !controlled_selected {
                                        s.selected = None;
                                    }
                                    cx.notify();
                                });
                                if let Some(cb) = &on_steps_key {
                                    cb(&next_steps, window, cx);
                                }
                                if let Some(cb) = &on_sel_key {
                                    cb(None, window, cx);
                                }
                                cx.stop_propagation();
                            }
                        }
                    }
                    "up" | "down" => {
                        let delta: isize = if ev.keystroke.key == "up" { -1 } else { 1 };
                        if ev.keystroke.modifiers.alt
                            && let Some(sel_id) = &selected_key
                            && let Some(moved) = move_step_by_id(&steps_key, sel_id, delta)
                        {
                            if !controlled_steps {
                                st_key.update(cx, |s, cx| {
                                    s.steps = moved.clone();
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_steps_key {
                                cb(&moved, window, cx);
                            }
                            cx.stop_propagation();
                            return;
                        }
                        let mut ids = Vec::new();
                        collect_step_ids(&steps_key, &mut ids);
                        if ids.is_empty() {
                            return;
                        }
                        let next_id = match &selected_key {
                            Some(cur) => {
                                let pos = ids.iter().position(|x| x == cur).unwrap_or(0);
                                let next_pos = (pos as isize + delta)
                                    .clamp(0, ids.len() as isize - 1)
                                    as usize;
                                ids[next_pos].clone()
                            }
                            None => ids[0].clone(),
                        };
                        if !controlled_selected {
                            st_key.update(cx, |s, cx| {
                                s.selected = Some(next_id.clone());
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_sel_key {
                            cb(Some(next_id.as_ref()), window, cx);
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
            .child(header)
            .child(canvas_el)
            .child(footer)
    }
}

fn render_empty_trigger(ctx: &RenderCtx<'_>, triggers: &[FlowTemplate]) -> AnyElement {
    let anchor = MenuAnchor {
        parent_path_id: None,
        index: 0,
        is_trigger: true,
    };
    let is_open = ctx.open_menu == Some(&anchor);
    let st_btn = ctx.state.clone();
    let anchor_btn = anchor.clone();
    let hair_col = ctx.look.hair;
    let outer_r = ctx.outer_r;

    let dashed_border = canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            paint_dashed_rect(b, outer_r, px(1.5), 4.0, 4.0, hair_col, window);
        },
    )
    .size_full();

    let mut wrap = div().relative().flex().flex_col().items_center().child(
        div()
            .id(ElementId::from((ctx.root_id.clone(), "empty-trigger")))
            .role(Role::Button)
            .aria_label("Add a trigger")
            .test_support()
            .relative()
            .w(ctx.card_w)
            .h(px(72.))
            .rounded(ctx.outer_r)
            .bg(ctx.look.card)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_btn.update(cx, |s, cx| {
                    s.menu = if s.menu.as_ref() == Some(&anchor_btn) {
                        None
                    } else {
                        Some(anchor_btn.clone())
                    };
                    cx.notify();
                });
            })
            .child(div().absolute().inset_0().child(dashed_border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(13.5))
                    .line_height(px(18.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ctx.look.strong)
                    .child(icon_plus(ctx.look.faint))
                    .child("Add a trigger"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(ctx.look.muted)
                    .child("What starts this workflow"),
            ),
    );

    if is_open {
        wrap = wrap.child(render_template_menu(ctx, &anchor, triggers, px(78.)));
    }

    wrap.into_any_element()
}

fn render_lane(
    ctx: &RenderCtx<'_>,
    steps: &[FlowStep],
    path_id: Option<&SharedString>,
    path_label: Option<&SharedString>,
    is_root: bool,
    lane_skipped: bool,
) -> AnyElement {
    let mut col = div().flex().flex_col().items_center();

    if !is_root {
        let anchor = MenuAnchor {
            parent_path_id: path_id.cloned(),
            index: 0,
            is_trigger: false,
        };
        let label = path_label
            .map(|l| format!("Insert step at start of {l}"))
            .unwrap_or_else(|| "Insert step at start".to_owned());
        col = col.child(render_connector(
            ctx,
            px(36.),
            if lane_skipped {
                FlowStepStatus::Skipped
            } else {
                FlowStepStatus::Idle
            },
            anchor,
            label,
        ));
    }

    for (idx, step) in steps.iter().enumerate() {
        let is_root_trigger = is_root && idx == 0;
        let is_last = idx + 1 == steps.len();
        let step_status = ctx
            .status
            .get(&step.id)
            .copied()
            .unwrap_or(if lane_skipped {
                FlowStepStatus::Skipped
            } else {
                FlowStepStatus::Idle
            });

        col = col.child(render_step_card(ctx, step, step_status, is_root_trigger));

        if step.kind == FlowStepKind::Branch && !step.paths.is_empty() {
            col = col.child(render_fork(ctx, step, step_status, lane_skipped));
        }

        if !is_last || step.kind != FlowStepKind::Branch || step.paths.is_empty() {
            let link_h = if is_last { px(40.) } else { px(48.) };
            let anchor = MenuAnchor {
                parent_path_id: path_id.cloned(),
                index: idx + 1,
                is_trigger: false,
            };
            let aria = format!("Insert step after {}", step.title);
            col = col.child(render_connector(ctx, link_h, step_status, anchor, aria));
        }
    }

    col.into_any_element()
}

fn render_step_card(
    ctx: &RenderCtx<'_>,
    step: &FlowStep,
    status: FlowStepStatus,
    is_root_trigger: bool,
) -> AnyElement {
    let look = ctx.look;
    let is_selected = ctx.selected == Some(step.id.as_ref());
    let is_dimmed = ctx.selected.is_some() && !is_selected && !ctx.is_running;
    let is_skipped = status == FlowStepStatus::Skipped;
    let is_trigger_tile = is_root_trigger || step.kind == FlowStepKind::Trigger;
    let removable = is_selected && !ctx.is_running && can_remove_step(ctx.all_steps, &step.id);

    // 26×26 icon tile
    let icon_inner: AnyElement = if step.kind == FlowStepKind::Agent {
        pixel_mark_el(pixel_mark(&step.id), look.mark)
    } else {
        let icon = step
            .icon
            .unwrap_or_else(|| FlowIcon::default_for_kind(step.kind));
        let fg = if is_trigger_tile {
            look.on_solid
        } else {
            look.ink
        };
        icon_flow_glyph(icon, fg)
    };

    let icon_tile = div()
        .flex_none()
        .size(px(26.))
        .rounded(px(8.))
        .when(is_trigger_tile, |d| d.bg(look.solid))
        .when(!is_trigger_tile, |d| {
            d.bg(look.card).shadow(look.card_shadow.clone())
        })
        .flex()
        .items_center()
        .justify_center()
        .child(icon_inner);

    // Status / kind pill
    let status_pill: AnyElement = match status {
        FlowStepStatus::Running => div()
            .flex_none()
            .h(px(18.))
            .px(px(7.))
            .rounded_full()
            .bg(look.brand_bg)
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.brand_fg)
            .whitespace_nowrap()
            .child(icon_spinner_sm(look.brand_fg, ctx.spin_angle))
            .child("Running")
            .into_any_element(),
        FlowStepStatus::Done => div()
            .flex_none()
            .h(px(18.))
            .px(px(7.))
            .rounded_full()
            .bg(look.ok_bg)
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.ok_fg)
            .whitespace_nowrap()
            .child(icon_check_sm(look.ok))
            .child("Passed")
            .into_any_element(),
        FlowStepStatus::Failed => div()
            .flex_none()
            .h(px(18.))
            .px(px(7.))
            .rounded_full()
            .bg(look.danger_bg)
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.danger_fg)
            .whitespace_nowrap()
            .child(icon_x_sm(look.danger))
            .child("Failed")
            .into_any_element(),
        FlowStepStatus::Skipped => div()
            .flex_none()
            .h(px(18.))
            .px(px(7.))
            .rounded_full()
            .bg(look.fill)
            .flex()
            .items_center()
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.muted)
            .whitespace_nowrap()
            .child("Skipped")
            .into_any_element(),
        FlowStepStatus::Idle => div()
            .flex_none()
            .h(px(18.))
            .px(px(7.))
            .rounded_full()
            .bg(look.fill)
            .flex()
            .items_center()
            .text_size(px(11.))
            .line_height(px(14.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.muted)
            .whitespace_nowrap()
            .child(step.kind.label())
            .into_any_element(),
    };

    let top_row = div()
        .w_full()
        .h(px(30.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(icon_tile)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(17.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(step.title.clone()),
                )
                .when_some(step.detail.clone(), |d, det| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(15.))
                            .text_color(look.muted)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(det),
                    )
                }),
        )
        .child(status_pill);

    let act_text = default_activity_note(step, is_root_trigger);
    let act_row = div()
        .w_full()
        .text_size(px(12.5))
        .line_height(px(17.))
        .text_color(if status == FlowStepStatus::Failed {
            look.danger_fg
        } else {
            look.text
        })
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(act_text);

    // 3px progress meter + right-aligned duration
    let meter_bar = match status {
        FlowStepStatus::Done => div()
            .flex_1()
            .h(px(3.))
            .rounded_full()
            .bg(look.fill)
            .overflow_hidden()
            .child(div().size_full().rounded_full().bg(look.link)),
        FlowStepStatus::Failed => div()
            .flex_1()
            .h(px(3.))
            .rounded_full()
            .bg(look.fill)
            .overflow_hidden()
            .child(div().size_full().rounded_full().bg(look.danger)),
        FlowStepStatus::Running => div()
            .relative()
            .flex_1()
            .h(px(3.))
            .rounded_full()
            .bg(look.fill)
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(relative(ctx.sweep_pos))
                    .w(relative(0.42))
                    .rounded_full()
                    .bg(look.light),
            ),
        FlowStepStatus::Idle | FlowStepStatus::Skipped => {
            div().flex_1().h(px(3.)).rounded_full().bg(look.fill)
        }
    };

    let dur_text: SharedString = match status {
        FlowStepStatus::Idle | FlowStepStatus::Skipped => "\u{2013}".into(),
        FlowStepStatus::Done | FlowStepStatus::Failed | FlowStepStatus::Running => ctx
            .durations_ms
            .get(&step.id)
            .map(|&ms| format_step_duration(ms).into())
            .unwrap_or_else(|| "\u{2013}".into()),
    };

    let meter_row = div()
        .w_full()
        .h(px(14.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(meter_bar)
        .child(
            div()
                .flex_none()
                .font(ctx.tnum_font.clone())
                .text_size(px(11.5))
                .line_height(px(14.))
                .text_color(
                    if matches!(status, FlowStepStatus::Idle | FlowStepStatus::Skipped) {
                        look.faint
                    } else {
                        look.muted
                    },
                )
                .whitespace_nowrap()
                .child(dur_text),
        );

    let face = div()
        .w_full()
        .h(px(96.))
        .pt(px(9.))
        .px(px(10.))
        .pb(px(10.))
        .rounded(ctx.inner_r)
        .when(is_skipped, |d| d.border_1().border_color(look.line))
        .when(!is_skipped, |d| {
            d.bg(look.card).shadow(look.card_shadow.clone())
        })
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(6.))
        .child(top_row)
        .child(act_row)
        .child(meter_row);

    let st_sel = ctx.state.clone();
    let focus_sel = ctx.focus.clone();
    let sid_click = step.id.clone();
    let on_sel = ctx.on_select.clone();
    let controlled_sel = ctx.controlled_selected;
    let running_click = ctx.is_running;

    let remove_btn = removable.then(|| {
        let st_rm = ctx.state.clone();
        let all_steps = ctx.all_steps.to_vec();
        let sid_rm = step.id.clone();
        let on_steps = ctx.on_steps_change.clone();
        let on_sel_rm = ctx.on_select.clone();
        let ctrl_steps = ctx.controlled_steps;
        let ctrl_sel = ctx.controlled_selected;

        div()
            .id(ElementId::from((
                ctx.root_id.clone(),
                format!("rm-{}", step.id),
            )))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Remove {}", step.title)))
            .test_support()
            .absolute()
            .top(px(-8.))
            .right(px(-8.))
            .size(px(22.))
            .rounded_full()
            .bg(look.card)
            .border_1()
            .border_color(look.hair)
            .shadow(look.card_shadow.clone())
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                let (next_steps, removed) = remove_step_by_id(&all_steps, &sid_rm);
                if let Some(rem) = removed {
                    st_rm.update(cx, |s, cx| {
                        s.undo = Some(UndoSnapshot {
                            title: rem.title.clone(),
                            previous_steps: all_steps.clone(),
                            previous_selected: Some(sid_rm.clone()),
                        });
                        s.menu = None;
                        if !ctrl_steps {
                            s.steps = next_steps.clone();
                        }
                        if !ctrl_sel {
                            s.selected = None;
                        }
                        cx.notify();
                    });
                    if let Some(cb) = &on_steps {
                        cb(&next_steps, window, cx);
                    }
                    if let Some(cb) = &on_sel_rm {
                        cb(None, window, cx);
                    }
                }
            })
            .child(icon_trash(look.danger_fg))
    });

    div()
        .id(ElementId::from((
            ctx.root_id.clone(),
            format!("step-{}", step.id),
        )))
        .role(Role::Button)
        .aria_label(step.title.clone())
        .test_support()
        .relative()
        .w(ctx.card_w)
        .p(px(4.))
        .rounded(ctx.outer_r)
        .when(is_skipped, |d| d.border_1().border_color(look.line))
        .when(!is_skipped, |d| d.bg(look.tray))
        .when(is_selected && !ctx.is_running, |d| {
            d.border_1().border_color(look.focus)
        })
        .when(is_dimmed, |d| d.opacity(0.5))
        .when(!ctx.is_running, |d| d.cursor(CursorStyle::PointingHand))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            if running_click {
                return;
            }
            focus_sel.focus(window, cx);
            let next = if is_selected {
                None
            } else {
                Some(sid_click.clone())
            };
            st_sel.update(cx, |s, cx| {
                s.menu = None;
                if !controlled_sel {
                    s.selected = next.clone();
                }
                cx.notify();
            });
            if let Some(cb) = &on_sel {
                cb(next.as_deref(), window, cx);
            }
        })
        .child(face)
        .when_some(remove_btn, |d, btn| d.child(btn))
        .into_any_element()
}

fn render_connector(
    ctx: &RenderCtx<'_>,
    height: Pixels,
    prev_status: FlowStepStatus,
    anchor: MenuAnchor,
    aria_label: String,
) -> AnyElement {
    let look = ctx.look;
    let dashed = prev_status == FlowStepStatus::Skipped;
    let line_col = match prev_status {
        FlowStepStatus::Done | FlowStepStatus::Running | FlowStepStatus::Failed => look.light,
        FlowStepStatus::Skipped => look.hair,
        FlowStepStatus::Idle => look.link,
    };
    let card_bg = look.card;

    let line_canvas = canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let cx = b.center().x;
            if dashed {
                paint_dashed_segment(
                    point(cx, b.top()),
                    point(cx, b.bottom()),
                    px(1.5),
                    3.0,
                    3.0,
                    line_col,
                    window,
                );
            } else {
                let mut pb = PathBuilder::stroke(px(1.5));
                pb.move_to(point(cx, b.top()));
                pb.line_to(point(cx, b.bottom()));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, line_col);
                }
            }
            // 7×7 hollow dot at top (`top: -3.5px` centered -> center at `b.top()`)
            let dot_c = point(cx, b.top());
            paint_circle(dot_c, px(3.5), line_col, window);
            paint_circle(dot_c, px(2.0), card_bg, window);
        },
    )
    .size_full();

    let is_open = ctx.open_menu == Some(&anchor);
    let st_plus = ctx.state.clone();
    let anchor_click = anchor.clone();
    let slot_key = format!(
        "plus-{}-{}",
        anchor.parent_path_id.as_deref().unwrap_or("root"),
        anchor.index
    );

    let plus_btn = (!ctx.is_running).then(|| {
        let hover_border = look.light;
        div()
            .id(ElementId::from((ctx.root_id.clone(), slot_key)))
            .role(Role::Button)
            .aria_label(SharedString::from(aria_label))
            .test_support()
            .size(px(22.))
            .rounded_full()
            .bg(look.card)
            .border_1()
            .border_color(if is_open { look.light } else { look.hair })
            .shadow(look.card_shadow.clone())
            .hover(move |s| s.border_color(hover_border))
            .flex()
            .items_center()
            .justify_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| {
                st_plus.update(cx, |s, cx| {
                    s.menu = if s.menu.as_ref() == Some(&anchor_click) {
                        None
                    } else {
                        Some(anchor_click.clone())
                    };
                    cx.notify();
                });
            })
            .child(icon_plus(if is_open { look.strong } else { look.text }))
    });

    let mut wrap = div()
        .relative()
        .w(px(36.))
        .h(height)
        .flex()
        .items_center()
        .justify_center()
        .child(div().absolute().inset_0().child(line_canvas))
        .when_some(plus_btn, |d, btn| d.child(btn));

    if is_open {
        wrap = wrap.child(render_template_menu(
            ctx,
            &anchor,
            ctx.templates,
            height * 0.5 + px(15.),
        ));
    }

    wrap.into_any_element()
}

fn render_template_menu(
    ctx: &RenderCtx<'_>,
    anchor: &MenuAnchor,
    items: &[FlowTemplate],
    top_offset: Pixels,
) -> AnyElement {
    let look = ctx.look;
    let hover_bg = look.fill;

    let mut menu = div()
        .id(ElementId::from((ctx.root_id.clone(), "tpl-menu")))
        .role(Role::Menu)
        .aria_label(if anchor.is_trigger {
            "Trigger templates"
        } else {
            "Step templates"
        })
        .w(px(224.))
        .p(px(4.))
        .rounded(px(12.))
        .bg(look.pop)
        .border_1()
        .border_color(look.line)
        .shadow(look.pop_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(2.));

    for (idx, tpl) in items.iter().enumerate() {
        let tpl_clone = tpl.clone();
        let anchor_clone = anchor.clone();
        let st_item = ctx.state.clone();
        let all_steps = ctx.all_steps.to_vec();
        let ctrl_steps = ctx.controlled_steps;
        let ctrl_sel = ctx.controlled_selected;
        let on_steps = ctx.on_steps_change.clone();
        let on_sel = ctx.on_select.clone();

        let glyph: AnyElement = if tpl.kind == FlowStepKind::Agent {
            pixel_mark_el(pixel_mark(&tpl.title), look.mark)
        } else {
            icon_flow_glyph(
                tpl.icon
                    .unwrap_or_else(|| FlowIcon::default_for_kind(tpl.kind)),
                look.ink,
            )
        };

        menu = menu.child(
            div()
                .id(ElementId::from((
                    ctx.root_id.clone(),
                    format!("tpl-item-{idx}"),
                )))
                .role(Role::MenuItem)
                .aria_label(tpl.title.clone())
                .test_support()
                .w_full()
                .px(px(8.))
                .py(px(6.))
                .rounded(px(8.))
                .hover(move |s| s.bg(hover_bg))
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let seq = st_item.update(cx, |s, _| {
                        let cur = s.next_seq;
                        s.next_seq += 1;
                        cur
                    });
                    let new_step = tpl_clone.instantiate(seq);
                    let new_id = new_step.id.clone();
                    let next_steps = insert_step_at(
                        &all_steps,
                        anchor_clone.parent_path_id.as_deref(),
                        anchor_clone.index,
                        new_step,
                    );
                    st_item.update(cx, |s, cx| {
                        s.menu = None;
                        s.undo = None;
                        if !ctrl_steps {
                            s.steps = next_steps.clone();
                        }
                        if !ctrl_sel {
                            s.selected = Some(new_id.clone());
                        }
                        cx.notify();
                    });
                    if let Some(cb) = &on_steps {
                        cb(&next_steps, window, cx);
                    }
                    if let Some(cb) = &on_sel {
                        cb(Some(new_id.as_ref()), window, cx);
                    }
                })
                .child(
                    div()
                        .flex_none()
                        .size(px(22.))
                        .rounded(px(6.))
                        .bg(look.fill)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(glyph),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(tpl.title.clone()),
                )
                .when_some(tpl.detail.clone(), |d, det| {
                    d.child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(det),
                    )
                }),
        );
    }

    let anchor_box = div().absolute().top(top_offset).left(px(-94.)).child(menu);

    deferred(anchor_box).with_priority(3).into_any_element()
}

fn render_fork(
    ctx: &RenderCtx<'_>,
    branch: &FlowStep,
    branch_status: FlowStepStatus,
    parent_skipped: bool,
) -> AnyElement {
    let look = ctx.look;
    let stem_col = match branch_status {
        FlowStepStatus::Done | FlowStepStatus::Running | FlowStepStatus::Failed => look.light,
        FlowStepStatus::Skipped => look.hair,
        FlowStepStatus::Idle => look.link,
    };
    let card_bg = look.card;

    // 18px vertical stem down from branch card + 7×7 hollow top dot
    let stem = div().w(px(24.)).h(px(18.)).child(
        canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, (), window, _| {
                let cx = b.center().x;
                let mut pb = PathBuilder::stroke(px(1.5));
                pb.move_to(point(cx, b.top()));
                pb.line_to(point(cx, b.bottom()));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, stem_col);
                }
                let dot_c = point(cx, b.top());
                paint_circle(dot_c, px(3.5), stem_col, window);
                paint_circle(dot_c, px(2.0), card_bg, window);
            },
        )
        .size_full(),
    );

    let lane_count = branch.paths.len();
    let mut lanes_row = div().flex().items_start();

    for (li, path) in branch.paths.iter().enumerate() {
        let p_status = ctx
            .status
            .get(&path.id)
            .copied()
            .unwrap_or(if parent_skipped {
                FlowStepStatus::Skipped
            } else {
                FlowStepStatus::Idle
            });
        let path_skipped = parent_skipped || p_status == FlowStepStatus::Skipped;
        let rail_col = if path_skipped {
            look.hair
        } else if matches!(
            branch_status,
            FlowStepStatus::Done | FlowStepStatus::Running | FlowStepStatus::Failed
        ) {
            look.light
        } else {
            look.link
        };

        let is_first = li == 0;
        let is_last = li + 1 == lane_count;

        let rail_canvas = canvas(
            |_, _, _| {},
            move |b: Bounds<Pixels>, (), window, _| {
                let cx = b.center().x;
                let top = b.top();
                let bot = b.bottom();
                let r = px(10.).min((bot - top) * 0.5).min(b.size.width * 0.25);

                if lane_count == 1 {
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(point(cx, top));
                    pb.line_to(point(cx, bot));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, rail_col);
                    }
                } else if is_first {
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(point(b.right(), top));
                    pb.line_to(point(cx + r, top));
                    pb.arc_to(point(r, r), px(0.), false, false, point(cx, top + r));
                    pb.line_to(point(cx, bot));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, rail_col);
                    }
                } else if is_last {
                    let mut pb = PathBuilder::stroke(px(1.5));
                    pb.move_to(point(b.left(), top));
                    pb.line_to(point(cx - r, top));
                    pb.arc_to(point(r, r), px(0.), false, true, point(cx, top + r));
                    pb.line_to(point(cx, bot));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, rail_col);
                    }
                } else {
                    let mut horiz = PathBuilder::stroke(px(1.5));
                    horiz.move_to(point(b.left(), top));
                    horiz.line_to(point(b.right(), top));
                    if let Ok(p) = horiz.build() {
                        window.paint_path(p, rail_col);
                    }
                    let mut drop = PathBuilder::stroke(px(1.5));
                    drop.move_to(point(cx, top));
                    drop.line_to(point(cx, bot));
                    if let Ok(p) = drop.build() {
                        window.paint_path(p, rail_col);
                    }
                }
            },
        )
        .size_full();

        let strike_col = look.muted;
        let path_pill = div()
            .px(px(9.))
            .py(px(1.))
            .rounded_full()
            .bg(if path_skipped {
                look.fill
            } else {
                look.brand_bg
            })
            .text_size(px(12.))
            .line_height(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(if path_skipped {
                look.muted
            } else {
                look.brand_fg
            })
            .child(
                div()
                    .relative()
                    .whitespace_nowrap()
                    .child(path.label.clone())
                    .when(path_skipped, |d| {
                        d.child(
                            div().absolute().inset_0().child(
                                canvas(
                                    |_, _, _| {},
                                    move |b: Bounds<Pixels>, (), window, _| {
                                        let y = b.center().y;
                                        let mut pb = PathBuilder::stroke(px(1.));
                                        pb.move_to(point(b.left(), y));
                                        pb.line_to(point(b.right(), y));
                                        if let Ok(p) = pb.build() {
                                            window.paint_path(p, strike_col);
                                        }
                                    },
                                )
                                .size_full(),
                            ),
                        )
                    }),
            );

        let lane = div()
            .relative()
            .pt(px(18.))
            .px(px(14.))
            .flex()
            .flex_col()
            .items_center()
            .when(path_skipped, |d| d.opacity(0.5))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(18.))
                    .child(rail_canvas),
            )
            .child(path_pill)
            .child(render_lane(
                ctx,
                &path.steps,
                Some(&path.id),
                Some(&path.label),
                false,
                path_skipped,
            ));

        lanes_row = lanes_row.child(lane);
    }

    div()
        .flex()
        .flex_col()
        .items_center()
        .child(stem)
        .child(lanes_row)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_footer(
    root_id: &ElementId,
    look: &Look,
    steps: &[FlowStep],
    status: &HashMap<SharedString, FlowStepStatus>,
    selected: Option<&str>,
    is_running: bool,
    undo: Option<&UndoSnapshot>,
    state: Entity<FlowState>,
    controlled_steps: bool,
    controlled_selected: bool,
    on_steps_change: Option<StepsChangeHandler>,
    on_select: Option<SelectHandler>,
) -> AnyElement {
    let base = div()
        .id(ElementId::from((root_id.clone(), "footer")))
        .role(Role::Status)
        .w_full()
        .h(px(32.))
        .mt(px(4.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(look.muted);

    if let Some(snap) = undo {
        let snap_clone = snap.clone();
        let st_undo = state;
        return base
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .child("Removed")
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.strong)
                                    .child(snap.title.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id(ElementId::from((root_id.clone(), "undo")))
                            .role(Role::Button)
                            .aria_label("Undo")
                            .test_support()
                            .h(px(24.))
                            .px(px(10.))
                            .rounded_full()
                            .bg(look.card)
                            .border_1()
                            .border_color(look.hair)
                            .flex()
                            .items_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.strong)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_undo.update(cx, |s, cx| {
                                    s.undo = None;
                                    if !controlled_steps {
                                        s.steps = snap_clone.previous_steps.clone();
                                    }
                                    if !controlled_selected {
                                        s.selected = snap_clone.previous_selected.clone();
                                    }
                                    cx.notify();
                                });
                                if let Some(cb) = &on_steps_change {
                                    cb(&snap_clone.previous_steps, window, cx);
                                }
                                if let Some(cb) = &on_select {
                                    cb(snap_clone.previous_selected.as_deref(), window, cx);
                                }
                            })
                            .child("Undo"),
                    ),
            )
            .into_any_element();
    }

    let mut all_ids = Vec::new();
    collect_step_ids(steps, &mut all_ids);
    let done_count = all_ids
        .iter()
        .filter(|id| status.get(*id) == Some(&FlowStepStatus::Done))
        .count();
    let failed_step = all_ids
        .iter()
        .find(|id| status.get(*id) == Some(&FlowStepStatus::Failed))
        .and_then(|id| find_step(steps, id));

    if is_running {
        return base
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(px(20.))
                            .px(px(8.))
                            .rounded_full()
                            .bg(look.brand_bg)
                            .text_color(look.brand_fg)
                            .font_weight(FontWeight::MEDIUM)
                            .flex()
                            .items_center()
                            .child("Running"),
                    )
                    .child(format!("{done_count} of {} steps completed", all_ids.len())),
            )
            .into_any_element();
    }

    if let Some(fail) = failed_step {
        return base
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(px(20.))
                            .px(px(8.))
                            .rounded_full()
                            .bg(look.danger_bg)
                            .text_color(look.danger_fg)
                            .font_weight(FontWeight::MEDIUM)
                            .flex()
                            .items_center()
                            .child("Failed"),
                    )
                    .child(format!("Stopped at {}", fail.title)),
            )
            .into_any_element();
    }

    if done_count > 0 {
        return base
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(px(20.))
                            .px(px(8.))
                            .rounded_full()
                            .bg(look.ok_bg)
                            .text_color(look.ok_fg)
                            .font_weight(FontWeight::MEDIUM)
                            .flex()
                            .items_center()
                            .child("Passed"),
                    )
                    .child(format!("{done_count} of {} steps passed", all_ids.len())),
            )
            .into_any_element();
    }

    if let Some(sel_id) = selected {
        let removable = can_remove_step(steps, sel_id);
        return base
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(kbd_hint("↑↓", "navigate", look))
                    .when(removable, |d| d.child(kbd_hint("Del", "remove", look)))
                    .child(kbd_hint("Esc", "deselect", look)),
            )
            .into_any_element();
    }

    let hint = if steps.is_empty() {
        "Start with what sets it off"
    } else {
        "Add steps with the + on each line"
    };
    base.child(hint).into_any_element()
}

fn kbd_hint(key: &'static str, label: &'static str, look: &Look) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(
            div()
                .h(px(18.))
                .px(px(5.))
                .rounded(px(5.))
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .flex()
                .items_center()
                .text_size(px(11.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.text)
                .child(key),
        )
        .child(label)
        .into_any_element()
}

fn paint_dashed_segment(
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

fn paint_dashed_rect(
    b: Bounds<Pixels>,
    radius: Pixels,
    width: Pixels,
    dash: f32,
    gap: f32,
    color: Hsla,
    window: &mut Window,
) {
    let inset = b.dilate(-width * 0.5);
    let r = radius
        .min(inset.size.width * 0.25)
        .min(inset.size.height * 0.25);
    paint_dashed_segment(
        point(inset.left() + r, inset.top()),
        point(inset.right() - r, inset.top()),
        width,
        dash,
        gap,
        color,
        window,
    );
    paint_dashed_segment(
        point(inset.right(), inset.top() + r),
        point(inset.right(), inset.bottom() - r),
        width,
        dash,
        gap,
        color,
        window,
    );
    paint_dashed_segment(
        point(inset.right() - r, inset.bottom()),
        point(inset.left() + r, inset.bottom()),
        width,
        dash,
        gap,
        color,
        window,
    );
    paint_dashed_segment(
        point(inset.left(), inset.bottom() - r),
        point(inset.left(), inset.top() + r),
        width,
        dash,
        gap,
        color,
        window,
    );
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

fn p_box(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

type LineSeg = ((f32, f32), (f32, f32));

fn stroke_segments(
    b: Bounds<Pixels>,
    grid: f32,
    sw_grid: f32,
    segs: &[LineSeg],
    color: Hsla,
    window: &mut Window,
) {
    let sw = b.size.width * (sw_grid / grid);
    for &((x0, y0), (x1, y1)) in segs {
        let mut pb = PathBuilder::stroke(sw);
        pb.move_to(p_box(b, grid, x0, y0));
        pb.line_to(p_box(b, grid, x1, y1));
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
    }
}

fn icon_flow_glyph(icon: FlowIcon, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 14., x, y);
            let sw = b.size.width * (1.3 / 14.0);
            match icon {
                FlowIcon::Flash => {
                    let mut pb = PathBuilder::fill();
                    pb.move_to(p(7.8, 1.4));
                    pb.line_to(p(3.0, 7.8));
                    pb.line_to(p(6.8, 7.8));
                    pb.line_to(p(6.0, 12.6));
                    pb.line_to(p(11.0, 6.2));
                    pb.line_to(p(7.2, 6.2));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                }
                FlowIcon::Webhook => {
                    for (x, y) in [(7.0, 3.2), (3.4, 10.2), (10.6, 10.2)] {
                        paint_circle(p(x, y), b.size.width * (1.4 / 14.0), color, window);
                    }
                    stroke_segments(
                        b,
                        14.,
                        1.3,
                        &[
                            ((7.0, 4.4), (4.2, 9.2)),
                            ((7.0, 4.4), (9.8, 9.2)),
                            ((4.8, 10.2), (9.2, 10.2)),
                        ],
                        color,
                        window,
                    );
                }
                FlowIcon::Schedule | FlowIcon::Wait => {
                    let r = b.size.width * (5.0 / 14.0);
                    let c = b.center();
                    let mut ring = PathBuilder::stroke(sw);
                    ring.move_to(point(c.x + r, c.y));
                    ring.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
                    ring.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
                    if let Ok(path) = ring.build() {
                        window.paint_path(path, color);
                    }
                    stroke_segments(
                        b,
                        14.,
                        1.3,
                        &[((7.0, 4.2), (7.0, 7.2)), ((7.0, 7.2), (9.4, 8.6))],
                        color,
                        window,
                    );
                }
                FlowIcon::Form => {
                    let mut frame = PathBuilder::stroke(sw);
                    frame.move_to(p(2.6, 2.0));
                    frame.line_to(p(11.4, 2.0));
                    frame.line_to(p(11.4, 12.0));
                    frame.line_to(p(2.6, 12.0));
                    frame.close();
                    if let Ok(path) = frame.build() {
                        window.paint_path(path, color);
                    }
                    stroke_segments(
                        b,
                        14.,
                        1.2,
                        &[
                            ((4.6, 5.2), (9.4, 5.2)),
                            ((4.6, 7.6), (9.4, 7.6)),
                            ((4.6, 9.8), (7.6, 9.8)),
                        ],
                        color,
                        window,
                    );
                }
                FlowIcon::Mail => {
                    let mut box_p = PathBuilder::stroke(sw);
                    box_p.move_to(p(1.8, 3.2));
                    box_p.line_to(p(12.2, 3.2));
                    box_p.line_to(p(12.2, 10.8));
                    box_p.line_to(p(1.8, 10.8));
                    box_p.close();
                    if let Ok(path) = box_p.build() {
                        window.paint_path(path, color);
                    }
                    let mut flap = PathBuilder::stroke(sw);
                    flap.move_to(p(2.0, 3.6));
                    flap.line_to(p(7.0, 7.4));
                    flap.line_to(p(12.0, 3.6));
                    if let Ok(path) = flap.build() {
                        window.paint_path(path, color);
                    }
                }
                FlowIcon::Message => {
                    let mut bubble = PathBuilder::stroke(sw);
                    bubble.move_to(p(2.2, 2.8));
                    bubble.line_to(p(11.8, 2.8));
                    bubble.line_to(p(11.8, 9.6));
                    bubble.line_to(p(5.8, 9.6));
                    bubble.line_to(p(3.0, 12.0));
                    bubble.line_to(p(3.0, 9.6));
                    bubble.line_to(p(2.2, 9.6));
                    bubble.close();
                    if let Ok(path) = bubble.build() {
                        window.paint_path(path, color);
                    }
                }
                FlowIcon::Slack => {
                    stroke_segments(
                        b,
                        14.,
                        1.4,
                        &[
                            ((5.0, 2.4), (4.2, 11.6)),
                            ((9.8, 2.4), (9.0, 11.6)),
                            ((2.4, 5.2), (11.6, 5.2)),
                            ((2.0, 8.8), (11.2, 8.8)),
                        ],
                        color,
                        window,
                    );
                }
                FlowIcon::Database => {
                    let mut frame = PathBuilder::stroke(sw);
                    frame.move_to(p(2.6, 3.0));
                    frame.line_to(p(11.4, 3.0));
                    frame.line_to(p(11.4, 11.0));
                    frame.line_to(p(2.6, 11.0));
                    frame.close();
                    if let Ok(path) = frame.build() {
                        window.paint_path(path, color);
                    }
                    stroke_segments(
                        b,
                        14.,
                        1.2,
                        &[((2.6, 5.8), (11.4, 5.8)), ((2.6, 8.4), (11.4, 8.4))],
                        color,
                        window,
                    );
                }
                FlowIcon::Http => {
                    let mut left = PathBuilder::stroke(sw);
                    left.move_to(p(4.8, 4.0));
                    left.line_to(p(2.0, 7.0));
                    left.line_to(p(4.8, 10.0));
                    if let Ok(path) = left.build() {
                        window.paint_path(path, color);
                    }
                    let mut right = PathBuilder::stroke(sw);
                    right.move_to(p(9.2, 4.0));
                    right.line_to(p(12.0, 7.0));
                    right.line_to(p(9.2, 10.0));
                    if let Ok(path) = right.build() {
                        window.paint_path(path, color);
                    }
                    stroke_segments(b, 14., 1.2, &[((8.0, 3.0), (6.0, 11.0))], color, window);
                }
                FlowIcon::Branch => {
                    stroke_segments(
                        b,
                        14.,
                        1.35,
                        &[
                            ((7.0, 2.2), (7.0, 6.8)),
                            ((7.0, 6.8), (3.8, 10.8)),
                            ((7.0, 6.8), (10.2, 10.8)),
                        ],
                        color,
                        window,
                    );
                    for (x, y) in [(7.0, 2.8), (3.8, 11.0), (10.2, 11.0)] {
                        paint_circle(p(x, y), b.size.width * (1.2 / 14.0), color, window);
                    }
                }
                FlowIcon::User => {
                    paint_circle(p(7.0, 4.4), b.size.width * (2.0 / 14.0), color, window);
                    let mut shoulders = PathBuilder::stroke(sw);
                    shoulders.move_to(p(2.6, 11.6));
                    shoulders.line_to(p(4.4, 8.8));
                    shoulders.line_to(p(9.6, 8.8));
                    shoulders.line_to(p(11.4, 11.6));
                    if let Ok(path) = shoulders.build() {
                        window.paint_path(path, color);
                    }
                }
                FlowIcon::Task => {
                    let mut box_p = PathBuilder::stroke(sw);
                    box_p.move_to(p(2.4, 2.4));
                    box_p.line_to(p(11.6, 2.4));
                    box_p.line_to(p(11.6, 11.6));
                    box_p.line_to(p(2.4, 11.6));
                    box_p.close();
                    if let Ok(path) = box_p.build() {
                        window.paint_path(path, color);
                    }
                    let mut chk = PathBuilder::stroke(sw);
                    chk.move_to(p(4.5, 7.2));
                    chk.line_to(p(6.4, 9.1));
                    chk.line_to(p(9.6, 5.2));
                    if let Ok(path) = chk.build() {
                        window.paint_path(path, color);
                    }
                }
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn icon_play(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 12., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(3.2, 2.0));
            pb.line_to(p(10.0, 6.0));
            pb.line_to(p(3.2, 10.0));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_stop(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let rect = b.dilate(px(-2.5));
            paint_rounded(rect, px(1.5), color, window);
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_plus(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            stroke_segments(
                b,
                12.,
                1.5,
                &[((6.0, 2.5), (6.0, 9.5)), ((2.5, 6.0), (9.5, 6.0))],
                color,
                window,
            );
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_trash(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            stroke_segments(
                b,
                12.,
                1.25,
                &[
                    ((2.4, 3.4), (9.6, 3.4)),
                    ((4.6, 2.0), (7.4, 2.0)),
                    ((3.6, 3.4), (4.0, 10.0)),
                    ((8.4, 3.4), (8.0, 10.0)),
                    ((4.0, 10.0), (8.0, 10.0)),
                ],
                color,
                window,
            );
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn icon_check_sm(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_box(b, 10., x, y);
            let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 10.0));
            pb.move_to(p(2.0, 5.3));
            pb.line_to(p(4.2, 7.5));
            pb.line_to(p(8.2, 3.0));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(10.))
    .into_any_element()
}

fn icon_x_sm(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            stroke_segments(
                b,
                10.,
                1.4,
                &[((2.6, 2.6), (7.4, 7.4)), ((7.4, 2.6), (2.6, 7.4))],
                color,
                window,
            );
        },
    )
    .flex_none()
    .size(px(10.))
    .into_any_element()
}

fn icon_spinner_sm(color: Hsla, angle: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * (3.6 / 10.0);
            let c = b.center();
            let sw = b.size.width * (1.4 / 10.0);
            let pt = |theta: f32| {
                let (s, cs) = theta.sin_cos();
                point(c.x + r * cs, c.y + r * s)
            };
            let start = -FRAC_PI_2 + angle;
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(start));
            let radii = point(r, r);
            pb.arc_to(radii, px(0.), false, true, pt(start + FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 2. * FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 3. * FRAC_PI_2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(10.))
    .into_any_element()
}
