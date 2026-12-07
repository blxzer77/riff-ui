//! riff-uiux `ScheduledRuns`: agent tasks sorted into a week of sessions with
//! left backlog stack, multi-session splitting, past-session dimming, red `now`
//! indicator, agent logo filter pills, Auto/Manual toggle, task info popover,
//! and interactive drag/click placement.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla, ImageSource,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, Window, anchored, canvas, deferred, div, font, img, point,
    prelude::FluentBuilder as _, px, relative, size,
};

use crate::paint::{paint_circle, tabular_figures, tracked_text_el};
use crate::theme::RiffTheme;
pub use style::ScheduleLogo;
use style::{
    CELL_HEIGHT, DAY_MIN_WIDTH, Look, NARROW_BP, POPOVER_WIDTH, STACK_MIN_HEIGHT, STACK_WIDTH,
    TILE_HEIGHT, TIME_COL_WIDTH, logo_image,
};

pub const DEFAULT_LIMIT: f64 = 100.0;
pub const DEFAULT_MIN_PIECE: f64 = 15.0;
pub const MAX_PER_CELL: usize = 2;

/// Scheduling mode in [`ScheduledRuns`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScheduleMode {
    #[default]
    Auto,
    Manual,
}

/// Stat icon rendered in the bottom row of a task tile and info popover.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TaskStatIcon {
    Files,
    Pr,
    Tests,
    Messages,
    Issues,
    Links,
}

impl TaskStatIcon {
    pub fn default_label(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Pr => "PRs",
            Self::Tests => "Tests",
            Self::Messages => "Messages",
            Self::Issues => "Issues",
            Self::Links => "Links",
        }
    }
}

/// One metric chip on a [`ScheduledTask`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskStat {
    pub icon: TaskStatIcon,
    pub value: SharedString,
    pub label: Option<SharedString>,
}

impl TaskStat {
    pub fn new(icon: TaskStatIcon, value: impl Into<SharedString>) -> Self {
        Self {
            icon,
            value: value.into(),
            label: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// Coordinates `(day, session)` inside the week grid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SessionSlot {
    pub day: usize,
    pub session: usize,
}

impl SessionSlot {
    pub const fn new(day: usize, session: usize) -> Self {
        Self { day, session }
    }
}

/// One agent task in [`ScheduledRuns`].
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledTask {
    pub id: SharedString,
    pub title: SharedString,
    pub usage: f64,
    pub agent: Option<SharedString>,
    pub detail: Option<SharedString>,
    pub logo: Option<ScheduleLogo>,
    pub stats: Vec<TaskStat>,
    pub at: Option<SessionSlot>,
}

impl ScheduledTask {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, usage: f64) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            usage,
            agent: None,
            detail: None,
            logo: None,
            stats: Vec::new(),
            at: None,
        }
    }

    pub fn agent(mut self, agent: impl Into<SharedString>) -> Self {
        self.agent = Some(agent.into());
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn logo(mut self, logo: ScheduleLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn stats(mut self, stats: impl IntoIterator<Item = TaskStat>) -> Self {
        self.stats = stats.into_iter().collect();
        self
    }

    pub fn stat(mut self, stat: TaskStat) -> Self {
        self.stats.push(stat);
        self
    }

    pub fn at(mut self, day: usize, session: usize) -> Self {
        self.at = Some(SessionSlot { day, session });
        self
    }
}

/// One day column header in [`ScheduledRuns`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleDay {
    pub name: SharedString,
    pub date: Option<SharedString>,
}

impl ScheduleDay {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            date: None,
        }
    }

    pub fn date(mut self, date: impl Into<SharedString>) -> Self {
        self.date = Some(date.into());
        self
    }
}

impl From<&str> for ScheduleDay {
    fn from(name: &str) -> Self {
        Self::new(name.to_owned())
    }
}

impl From<String> for ScheduleDay {
    fn from(name: String) -> Self {
        Self::new(name)
    }
}

impl From<SharedString> for ScheduleDay {
    fn from(name: SharedString) -> Self {
        Self::new(name)
    }
}

/// One agent entry in the header filter stack.
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduleAgent {
    pub name: SharedString,
    pub logo: Option<ScheduleLogo>,
}

impl ScheduleAgent {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            logo: None,
        }
    }

    pub fn logo(mut self, logo: ScheduleLogo) -> Self {
        self.logo = Some(logo);
        self
    }
}

/// One placed piece of a task in a session cell.
#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledPiece {
    pub task_id: SharedString,
    pub cell: usize,
    pub day: usize,
    pub session: usize,
    pub usage: f64,
    pub part: usize,
    pub parts: usize,
    pub booked: bool,
}

/// Result of [`plan_week`].
#[derive(Clone, Debug, PartialEq)]
pub struct WeekPlan {
    pub pieces: Vec<ScheduledPiece>,
    pub unplaced: Vec<SharedString>,
    pub cell_used: Vec<f64>,
    pub cell_count: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaceMode {
    Booked,
    Auto,
    Drop,
}

pub(crate) fn effective_usage(usage: f64) -> f64 {
    if usage.is_finite() {
        usage.max(1.0)
    } else {
        0.0
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_task(
    task: &ScheduledTask,
    start_cell: usize,
    mode: PlaceMode,
    days: usize,
    sessions: usize,
    now_cell: usize,
    limit: f64,
    min_piece: f64,
    used: &[f64],
    count: &[usize],
) -> Option<Vec<(usize, f64)>> {
    let total_cells = days.saturating_mul(sessions);
    if total_cells == 0 || start_cell >= total_cells {
        return None;
    }
    let mut c = effective_usage(task.usage);
    if c <= 0.0 {
        return None;
    }
    let limit = if limit.is_finite() && limit > 0.0 {
        limit
    } else {
        DEFAULT_LIMIT
    };
    let min_piece = if min_piece.is_finite() && min_piece > 0.0 {
        min_piece
    } else {
        DEFAULT_MIN_PIECE
    };

    let whole = c <= limit && mode != PlaceMode::Drop;
    let mut candidates: Vec<usize> = (start_cell..total_cells).collect();
    if mode == PlaceMode::Drop {
        let wrap_start = now_cell.min(start_cell);
        candidates.extend(wrap_start..start_cell);
    }

    let mut chunks: Vec<(usize, f64)> = Vec::new();
    for e in candidates {
        if c <= 1e-9 {
            break;
        }
        let rem = limit - used[e];
        let take = if mode == PlaceMode::Booked && e == start_cell {
            if whole { c } else { c.min(rem.max(min_piece)) }
        } else if count[e] < MAX_PER_CELL && rem > 0.0 {
            if whole {
                if rem >= c { c } else { 0.0 }
            } else if rem >= min_piece.min(c) {
                rem.min(c)
            } else {
                0.0
            }
        } else {
            0.0
        };

        if take <= 0.0 {
            if mode == PlaceMode::Drop && e == start_cell {
                return None;
            }
            continue;
        }

        chunks.push((e, take));
        c -= take;
    }

    if c > 1e-9 && mode != PlaceMode::Booked {
        return None;
    }
    if chunks.is_empty() {
        return None;
    }
    Some(chunks)
}

/// Places only tasks with explicit `at` slots, matching upstream initial booked state.
pub fn plan_booked(
    tasks: &[ScheduledTask],
    days: usize,
    sessions: usize,
    now: SessionSlot,
    limit: f64,
    min_piece: f64,
) -> WeekPlan {
    let total_cells = days.saturating_mul(sessions);
    let now_cell = if sessions > 0 {
        (now.day.saturating_mul(sessions) + now.session).min(total_cells.saturating_sub(1))
    } else {
        0
    };
    let mut used = vec![0.0f64; total_cells];
    let mut count = vec![0usize; total_cells];
    let mut pieces = Vec::new();
    let mut unplaced = Vec::new();

    for task in tasks {
        let Some(slot) = task.at else {
            unplaced.push(task.id.clone());
            continue;
        };
        if slot.day >= days || slot.session >= sessions {
            unplaced.push(task.id.clone());
            continue;
        }
        let start_cell = slot.day * sessions + slot.session;
        if let Some(chunks) = place_task(
            task,
            start_cell,
            PlaceMode::Booked,
            days,
            sessions,
            now_cell,
            limit,
            min_piece,
            &used,
            &count,
        ) {
            let parts = chunks.len();
            for (i, (cell, take)) in chunks.into_iter().enumerate() {
                used[cell] += take;
                count[cell] += 1;
                pieces.push(ScheduledPiece {
                    task_id: task.id.clone(),
                    cell,
                    day: cell / sessions,
                    session: cell % sessions,
                    usage: take,
                    part: i + 1,
                    parts,
                    booked: true,
                });
            }
        } else {
            unplaced.push(task.id.clone());
        }
    }

    WeekPlan {
        pieces,
        unplaced,
        cell_used: used,
        cell_count: count,
    }
}

/// Pure two-pass week planner matching upstream `planWeek`:
/// 1. Books all tasks with an `at` slot (splitting across sessions if needed).
/// 2. Places remaining tasks starting at `now` with up to 2 cards per cell and
///    capacity `limit`, splitting tasks larger than `limit` into pieces of at least `min_piece`.
pub fn plan_week(
    tasks: &[ScheduledTask],
    days: usize,
    sessions: usize,
    now: SessionSlot,
    limit: f64,
    min_piece: f64,
) -> WeekPlan {
    let total_cells = days.saturating_mul(sessions);
    let now_cell = if sessions > 0 {
        (now.day.saturating_mul(sessions) + now.session).min(total_cells.saturating_sub(1))
    } else {
        0
    };
    let mut plan = plan_booked(tasks, days, sessions, now, limit, min_piece);
    let mut remaining = Vec::new();

    for task_id in std::mem::take(&mut plan.unplaced) {
        let Some(task) = tasks.iter().find(|t| t.id == task_id) else {
            continue;
        };
        if let Some(chunks) = place_task(
            task,
            now_cell,
            PlaceMode::Auto,
            days,
            sessions,
            now_cell,
            limit,
            min_piece,
            &plan.cell_used,
            &plan.cell_count,
        ) {
            let parts = chunks.len();
            for (i, (cell, take)) in chunks.into_iter().enumerate() {
                plan.cell_used[cell] += take;
                plan.cell_count[cell] += 1;
                plan.pieces.push(ScheduledPiece {
                    task_id: task.id.clone(),
                    cell,
                    day: cell / sessions,
                    session: cell % sessions,
                    usage: take,
                    part: i + 1,
                    parts,
                    booked: false,
                });
            }
        } else {
            remaining.push(task_id);
        }
    }

    plan.unplaced = remaining;
    plan
}

/// Manually drops/moves `task_id` onto `target_cell`, returning the updated pieces if valid.
#[allow(clippy::too_many_arguments)]
pub fn drop_task_at(
    current: &[ScheduledPiece],
    tasks: &[ScheduledTask],
    task_id: &str,
    target_cell: usize,
    days: usize,
    sessions: usize,
    now: SessionSlot,
    limit: f64,
    min_piece: f64,
) -> Option<Vec<ScheduledPiece>> {
    let total_cells = days.saturating_mul(sessions);
    if total_cells == 0 || target_cell >= total_cells {
        return None;
    }
    let now_cell = (now.day.saturating_mul(sessions) + now.session).min(total_cells - 1);
    let task = tasks.iter().find(|t| t.id.as_ref() == task_id)?;

    let mut next: Vec<ScheduledPiece> = current
        .iter()
        .filter(|p| p.task_id.as_ref() != task_id)
        .cloned()
        .collect();

    let mut used = vec![0.0f64; total_cells];
    let mut count = vec![0usize; total_cells];
    for p in &next {
        if p.cell < total_cells {
            used[p.cell] += p.usage;
            count[p.cell] += 1;
        }
    }

    let chunks = place_task(
        task,
        target_cell,
        PlaceMode::Drop,
        days,
        sessions,
        now_cell,
        limit,
        min_piece,
        &used,
        &count,
    )?;

    let parts = chunks.len();
    for (i, (cell, take)) in chunks.into_iter().enumerate() {
        next.push(ScheduledPiece {
            task_id: task.id.clone(),
            cell,
            day: cell / sessions,
            session: cell % sessions,
            usage: take,
            part: i + 1,
            parts,
            booked: true,
        });
    }
    Some(next)
}

pub type ScheduledHandler = Rc<dyn Fn(&WeekPlan, &mut Window, &mut App) + 'static>;
pub type PlaceHandler = Rc<dyn Fn(&ScheduledTask, SessionSlot, &mut Window, &mut App) + 'static>;
pub type MoveHandler =
    Rc<dyn Fn(&ScheduledTask, SessionSlot, SessionSlot, &mut Window, &mut App) + 'static>;

/// Deterministic visual/state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct ScheduledRunsPin {
    pub start_scheduled: bool,
    pub selected_agent: Option<SharedString>,
    pub open_task_id: Option<SharedString>,
}

#[derive(Clone, Debug, PartialEq)]
struct SelectedPopover {
    task_id: SharedString,
    piece_cell: Option<usize>,
    part: usize,
    parts: usize,
    anchor: Bounds<Pixels>,
}

#[derive(Clone, Debug)]
struct DragState {
    task_id: SharedString,
    start_pos: Point<Pixels>,
    active: bool,
    hover_cell: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct InputSignature {
    task_sig: Vec<(SharedString, Option<SessionSlot>, u64)>,
    days_len: usize,
    sessions_len: usize,
    now: SessionSlot,
    limit_bits: u64,
    min_piece_bits: u64,
    default_mode: ScheduleMode,
    auto_run: bool,
    start_scheduled: bool,
}

struct ScheduledState {
    signature: Option<InputSignature>,
    mode: ScheduleMode,
    pieces: Vec<ScheduledPiece>,
    selected_agent: Option<SharedString>,
    popover: Option<SelectedPopover>,
    drag: Option<DragState>,
    cell_bounds: HashMap<usize, Bounds<Pixels>>,
    card_bounds: HashMap<SharedString, Bounds<Pixels>>,
    measured_width: Cell<Pixels>,
}

fn default_days() -> Vec<ScheduleDay> {
    vec!["Mon".into(), "Tue".into(), "Wed".into()]
}

fn default_sessions() -> Vec<SharedString> {
    vec!["07:00".into(), "12:00".into(), "17:00".into()]
}

fn initial_char(text: &str) -> String {
    text.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned())
}

fn resolve_agents(tasks: &[ScheduledTask], explicit: &[ScheduleAgent]) -> Vec<ScheduleAgent> {
    if !explicit.is_empty() {
        return explicit.to_vec();
    }
    let mut out: Vec<ScheduleAgent> = Vec::new();
    for task in tasks {
        if let Some(name) = &task.agent
            && !out.iter().any(|a| &a.name == name)
        {
            out.push(ScheduleAgent {
                name: name.clone(),
                logo: task.logo.clone(),
            });
        }
    }
    out
}

/// Interactive week scheduler for agent tasks with stack backlog, splitting,
/// agent filter pills, Auto/Manual mode toggle, and card info popover.
#[derive(IntoElement)]
pub struct ScheduledRuns {
    id: ElementId,
    tasks: Vec<ScheduledTask>,
    days: Vec<ScheduleDay>,
    sessions: Vec<SharedString>,
    now: SessionSlot,
    limit: f64,
    min_piece: f64,
    agents: Vec<ScheduleAgent>,
    default_mode: ScheduleMode,
    auto_run: bool,
    title: SharedString,
    note: Option<SharedString>,
    width: Option<Pixels>,
    on_scheduled: Option<ScheduledHandler>,
    on_place: Option<PlaceHandler>,
    on_move: Option<MoveHandler>,
    pin: ScheduledRunsPin,
}

impl ScheduledRuns {
    pub fn new(id: impl Into<ElementId>, tasks: impl IntoIterator<Item = ScheduledTask>) -> Self {
        Self {
            id: id.into(),
            tasks: tasks.into_iter().collect(),
            days: default_days(),
            sessions: default_sessions(),
            now: SessionSlot::new(0, 0),
            limit: DEFAULT_LIMIT,
            min_piece: DEFAULT_MIN_PIECE,
            agents: Vec::new(),
            default_mode: ScheduleMode::Auto,
            auto_run: false,
            title: "This week".into(),
            note: None,
            width: None,
            on_scheduled: None,
            on_place: None,
            on_move: None,
            pin: ScheduledRunsPin::default(),
        }
    }

    pub fn days(mut self, days: impl IntoIterator<Item = impl Into<ScheduleDay>>) -> Self {
        let v: Vec<ScheduleDay> = days.into_iter().map(Into::into).collect();
        if !v.is_empty() {
            self.days = v;
        }
        self
    }

    pub fn sessions(mut self, sessions: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        let v: Vec<SharedString> = sessions.into_iter().map(Into::into).collect();
        if !v.is_empty() {
            self.sessions = v;
        }
        self
    }

    pub fn now(mut self, day: usize, session: usize) -> Self {
        self.now = SessionSlot::new(day, session);
        self
    }

    pub fn limit(mut self, limit: f64) -> Self {
        self.limit = limit;
        self
    }

    pub fn min_piece(mut self, min_piece: f64) -> Self {
        self.min_piece = min_piece;
        self
    }

    pub fn agents(mut self, agents: impl IntoIterator<Item = ScheduleAgent>) -> Self {
        self.agents = agents.into_iter().collect();
        self
    }

    pub fn default_mode(mut self, mode: ScheduleMode) -> Self {
        self.default_mode = mode;
        self
    }

    pub fn auto_run(mut self, auto_run: bool) -> Self {
        self.auto_run = auto_run;
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        let n = note.into();
        self.note = (!n.is_empty()).then_some(n);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_scheduled(
        mut self,
        handler: impl Fn(&WeekPlan, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_scheduled = Some(Rc::new(handler));
        self
    }

    pub fn on_place(
        mut self,
        handler: impl Fn(&ScheduledTask, SessionSlot, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_place = Some(Rc::new(handler));
        self
    }

    pub fn on_move(
        mut self,
        handler: impl Fn(&ScheduledTask, SessionSlot, SessionSlot, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_move = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ScheduledRunsPin) -> Self {
        self.pin = pin;
        self
    }
}

impl RenderOnce for ScheduledRuns {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_w = self.width.unwrap_or(px(760.));
        let days_len = self.days.len();
        let sessions_len = self.sessions.len();
        let total_cells = days_len.saturating_mul(sessions_len);
        let now_cell = if sessions_len > 0 && total_cells > 0 {
            (self.now.day.saturating_mul(sessions_len) + self.now.session).min(total_cells - 1)
        } else {
            0
        };

        let sig = InputSignature {
            task_sig: self
                .tasks
                .iter()
                .map(|t| (t.id.clone(), t.at, t.usage.to_bits()))
                .collect(),
            days_len,
            sessions_len,
            now: self.now,
            limit_bits: self.limit.to_bits(),
            min_piece_bits: self.min_piece.to_bits(),
            default_mode: self.default_mode,
            auto_run: self.auto_run,
            start_scheduled: self.pin.start_scheduled,
        };

        let state: Entity<ScheduledState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                ScheduledState {
                    signature: None,
                    mode: self.default_mode,
                    pieces: Vec::new(),
                    selected_agent: None,
                    popover: None,
                    drag: None,
                    cell_bounds: HashMap::new(),
                    card_bounds: HashMap::new(),
                    measured_width: Cell::new(init_w),
                }
            });

        state.update(cx, |s, _| {
            if s.signature.as_ref() != Some(&sig) {
                s.signature = Some(sig.clone());
                s.mode = self.default_mode;
                let plan = if (self.auto_run || self.pin.start_scheduled)
                    && self.default_mode == ScheduleMode::Auto
                {
                    plan_week(
                        &self.tasks,
                        days_len,
                        sessions_len,
                        self.now,
                        self.limit,
                        self.min_piece,
                    )
                } else {
                    plan_booked(
                        &self.tasks,
                        days_len,
                        sessions_len,
                        self.now,
                        self.limit,
                        self.min_piece,
                    )
                };
                s.pieces = plan.pieces;
                s.popover = None;
                s.drag = None;
            }
        });

        let (mode, pieces, selected_agent, open_popover, drag_state, measured_w) = {
            let s = state.read(cx);
            let sel_agent = self
                .pin
                .selected_agent
                .clone()
                .or_else(|| s.selected_agent.clone());
            let pop = if let Some(pin_id) = &self.pin.open_task_id {
                let piece = s.pieces.iter().find(|p| &p.task_id == pin_id);
                let anchor = s.card_bounds.get(pin_id).copied().unwrap_or_else(|| {
                    Bounds::new(point(px(260.), px(120.)), size(px(200.), TILE_HEIGHT))
                });
                Some(SelectedPopover {
                    task_id: pin_id.clone(),
                    piece_cell: piece.map(|p| p.cell),
                    part: piece.map_or(1, |p| p.part),
                    parts: piece.map_or(1, |p| p.parts),
                    anchor,
                })
            } else {
                s.popover.clone()
            };
            (
                s.mode,
                s.pieces.clone(),
                sel_agent,
                pop,
                s.drag.clone(),
                self.width.unwrap_or_else(|| s.measured_width.get()),
            )
        };

        let narrow = measured_w <= NARROW_BP;
        let agents = resolve_agents(&self.tasks, &self.agents);

        let mut agent_logos: HashMap<SharedString, ScheduleLogo> = HashMap::new();
        for a in &agents {
            if let Some(logo) = &a.logo {
                agent_logos.insert(a.name.clone(), logo.clone());
            }
        }

        // Compute per-cell usage and unplaced backlog tasks.
        let mut cell_used = vec![0.0f64; total_cells];
        let mut placed_ids: HashMap<SharedString, usize> = HashMap::new();
        for piece in &pieces {
            if piece.cell < total_cells {
                cell_used[piece.cell] += piece.usage;
            }
            placed_ids
                .entry(piece.task_id.clone())
                .or_insert(piece.cell);
        }

        let unplaced_tasks: Vec<&ScheduledTask> = self
            .tasks
            .iter()
            .filter(|t| !placed_ids.contains_key(&t.id))
            .collect();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let tasks_rc = Rc::new(self.tasks.clone());
        let limit_val = if self.limit.is_finite() && self.limit > 0.0 {
            self.limit
        } else {
            DEFAULT_LIMIT
        };
        let min_piece_val = if self.min_piece.is_finite() && self.min_piece > 0.0 {
            self.min_piece
        } else {
            DEFAULT_MIN_PIECE
        };

        // --- Header bar ---
        let crew_el = (!agents.is_empty()).then(|| {
            let any_selected = selected_agent.is_some();
            let mut row = div().flex_none().flex().items_center();
            for (idx, ag) in agents.iter().enumerate() {
                let is_selected = selected_agent.as_ref() == Some(&ag.name);
                let st_ag = state.clone();
                let ag_name = ag.name.clone();
                let mark_logo = ag.logo.clone().unwrap_or_else(|| {
                    ScheduleLogo::Initial(initial_char(ag.name.as_ref()).into())
                });

                let pill = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("agent-pill-{idx}"),
                    )))
                    .role(Role::Button)
                    .aria_label(ag.name.clone())
                    .test_support()
                    .h(px(26.))
                    .px(px(5.))
                    .when(idx > 0, |d| {
                        d.ml(if any_selected { px(4.) } else { px(-9.) })
                    })
                    .rounded(px(7.))
                    .bg(look.card)
                    .shadow(look.pill_shadow.clone())
                    .flex()
                    .items_center()
                    .cursor(CursorStyle::PointingHand)
                    .when(any_selected && !is_selected, |d| d.opacity(0.6))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_ag.update(cx, |s, cx| {
                            if s.selected_agent.as_ref() == Some(&ag_name) {
                                s.selected_agent = None;
                            } else {
                                s.selected_agent = Some(ag_name.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(render_logo_glyph(&mark_logo, px(16.), &look))
                    .when(is_selected, |d| {
                        d.child(
                            div()
                                .ml(px(6.))
                                .mr(px(3.))
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .whitespace_nowrap()
                                .child(ag.name.clone()),
                        )
                    });
                row = row.child(pill);
            }
            row
        });

        let task_count_text = if self.tasks.len() == 1 {
            "1 task".to_owned()
        } else {
            format!("{} tasks", self.tasks.len())
        };

        let mode_toggle = {
            let st_auto = state.clone();
            let tasks_auto = tasks_rc.clone();
            let on_sched_auto = self.on_scheduled.clone();
            let now_slot = self.now;

            let st_manual = state.clone();
            let tasks_manual = tasks_rc.clone();

            let auto_active = mode == ScheduleMode::Auto;
            let manual_active = mode == ScheduleMode::Manual;

            div()
                .id(ElementId::from((self.id.clone(), "modes")))
                .role(Role::RadioGroup)
                .aria_label("Schedule mode")
                .flex_none()
                .p(px(3.))
                .rounded(px(10.))
                .bg(look.track_2)
                .flex()
                .items_center()
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "mode-auto")))
                        .role(Role::RadioButton)
                        .aria_label("Auto")
                        .test_support()
                        .h(px(26.))
                        .px(px(11.))
                        .rounded(px(7.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(auto_active, |d| {
                            d.bg(look.card)
                                .text_color(look.strong)
                                .shadow(look.seg_shadow.clone())
                        })
                        .when(!auto_active, |d| d.text_color(look.muted))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            let plan = plan_week(
                                &tasks_auto,
                                days_len,
                                sessions_len,
                                now_slot,
                                limit_val,
                                min_piece_val,
                            );
                            st_auto.update(cx, |s, cx| {
                                s.mode = ScheduleMode::Auto;
                                s.pieces = plan.pieces.clone();
                                s.popover = None;
                                cx.notify();
                            });
                            if let Some(cb) = &on_sched_auto {
                                cb(&plan, window, cx);
                            }
                        })
                        .child(icon_sparkles(if auto_active {
                            look.strong
                        } else {
                            look.muted
                        }))
                        .child("Auto"),
                )
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "mode-manual")))
                        .role(Role::RadioButton)
                        .aria_label("Manual")
                        .test_support()
                        .h(px(26.))
                        .px(px(11.))
                        .rounded(px(7.))
                        .flex()
                        .items_center()
                        .cursor(CursorStyle::PointingHand)
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .when(manual_active, |d| {
                            d.bg(look.card)
                                .text_color(look.strong)
                                .shadow(look.seg_shadow.clone())
                        })
                        .when(!manual_active, |d| d.text_color(look.muted))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_manual.update(cx, |s, cx| {
                                s.mode = ScheduleMode::Manual;
                                s.pieces.retain(|p| p.booked);
                                // Keep initial booked slots intact if empty
                                if s.pieces.is_empty()
                                    && tasks_manual.iter().any(|t| t.at.is_some())
                                {
                                    s.pieces = plan_booked(
                                        &tasks_manual,
                                        days_len,
                                        sessions_len,
                                        now_slot,
                                        limit_val,
                                        min_piece_val,
                                    )
                                    .pieces;
                                }
                                s.popover = None;
                                cx.notify();
                            });
                        })
                        .child("Manual"),
                )
        };

        let header_bar = div()
            .w_full()
            .min_h(px(48.))
            .pt(px(6.))
            .pr(px(8.))
            .pb(px(8.))
            .pl(px(12.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.strong)
                            .whitespace_nowrap()
                            .child(self.title.clone()),
                    )
                    .when_some(self.note.clone(), |d, note| {
                        d.child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.muted)
                                .child(note),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .when_some(crew_el, |d, c| d.child(c))
                    .child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(task_count_text),
                    )
                    .child(mode_toggle),
            );

        // --- Task card builder (shared between stack and session cells) ---
        let build_tile = |task: &ScheduledTask,
                          cell_opt: Option<usize>,
                          part: usize,
                          parts: usize,
                          shown_usage: f64,
                          past: bool,
                          tile_suffix: String|
         -> AnyElement {
            let unschedulable = !task.usage.is_finite();
            let filtered_out = selected_agent
                .as_ref()
                .is_some_and(|sel| task.agent.as_ref() != Some(sel));
            let is_open = open_popover
                .as_ref()
                .is_some_and(|p| p.task_id == task.id && p.piece_cell == cell_opt);
            let is_dragging_self = drag_state
                .as_ref()
                .is_some_and(|d| d.active && d.task_id == task.id);

            let resolved_logo = task
                .logo
                .clone()
                .or_else(|| {
                    task.agent
                        .as_ref()
                        .and_then(|a| agent_logos.get(a).cloned())
                })
                .unwrap_or_else(|| {
                    let seed = task.agent.as_deref().unwrap_or_else(|| task.title.as_ref());
                    ScheduleLogo::Initial(initial_char(seed).into())
                });

            let meta_text = if unschedulable {
                "Needs usage estimate".to_owned()
            } else {
                match (&task.agent, &task.detail) {
                    (Some(a), Some(d)) => format!("{a} · {d}"),
                    (Some(a), None) => a.to_string(),
                    (None, Some(d)) => d.to_string(),
                    (None, None) => String::new(),
                }
            };

            let mut stats_row = div()
                .w_full()
                .pl(px(24.))
                .h(px(16.))
                .flex()
                .items_center()
                .gap(px(10.))
                .text_size(px(11.5))
                .line_height(px(16.))
                .text_color(look.muted);

            for st in task.stats.iter().take(2) {
                stats_row = stats_row.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(3.))
                        .font(tnum_font.clone())
                        .child(render_stat_icon(st.icon, look.muted))
                        .child(st.value.clone()),
                );
            }

            if !unschedulable {
                stats_row = stats_row.child(
                    div()
                        .ml_auto()
                        .flex_none()
                        .px(px(5.))
                        .rounded_full()
                        .bg(look.track_2)
                        .font(tnum_font.clone())
                        .text_size(px(10.))
                        .line_height(px(15.))
                        .text_color(look.text)
                        .child(format!("{}%", shown_usage.round() as i64)),
                );
            }

            let tile_opacity = if is_dragging_self {
                0.4
            } else if filtered_out {
                0.28
            } else if past {
                0.45
            } else {
                1.0
            };

            let st_bounds = state.clone();
            let tid_bounds = task.id.clone();
            let st_down = state.clone();
            let tid_down = task.id.clone();
            let st_click = state.clone();
            let tid_click = task.id.clone();

            div()
                .id(ElementId::from((self.id.clone(), tile_suffix)))
                .role(Role::Button)
                .aria_label(task.title.clone())
                .test_support()
                .relative()
                .flex_none()
                .w_full()
                .h(TILE_HEIGHT)
                .pl(px(6.))
                .pr(px(8.))
                .py(px(5.))
                .rounded(px(10.))
                .bg(look.card)
                .shadow(look.tile_shadow.clone())
                .when(is_open, |d| d.border_1().border_color(look.accent))
                .when(tile_opacity < 1.0, |d| d.opacity(tile_opacity))
                .flex()
                .flex_col()
                .justify_center()
                .gap(px(3.))
                .cursor(CursorStyle::PointingHand)
                .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if !unschedulable {
                        st_down.update(cx, |s, _| {
                            s.drag = Some(DragState {
                                task_id: tid_down.clone(),
                                start_pos: ev.position,
                                active: false,
                                hover_cell: None,
                            });
                        });
                    }
                })
                .on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    st_click.update(cx, |s, cx| {
                        let was_dragged = s.drag.as_ref().is_some_and(|d| d.active);
                        s.drag = None;
                        if was_dragged {
                            cx.notify();
                            return;
                        }
                        if s.popover
                            .as_ref()
                            .is_some_and(|p| p.task_id == tid_click && p.piece_cell == cell_opt)
                        {
                            s.popover = None;
                        } else {
                            let anchor =
                                s.card_bounds.get(&tid_click).copied().unwrap_or_else(|| {
                                    Bounds::new(
                                        point(px(260.), px(120.)),
                                        size(px(200.), TILE_HEIGHT),
                                    )
                                });
                            s.popover = Some(SelectedPopover {
                                task_id: tid_click.clone(),
                                piece_cell: cell_opt,
                                part,
                                parts,
                                anchor,
                            });
                        }
                        cx.notify();
                    });
                })
                .child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |b, _, cx| {
                                st_bounds.update(cx, |s, _| {
                                    s.card_bounds.insert(tid_bounds.clone(), b);
                                });
                            },
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    ),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex_none()
                                .size(px(18.))
                                .rounded(px(5.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(render_logo_glyph(&resolved_logo, px(12.), &look)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.))
                                .line_height(px(15.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(task.title.clone()),
                        )
                        .when(parts > 1, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(10.))
                                    .line_height(px(14.))
                                    .text_color(look.muted)
                                    .child(format!("{part}/{parts}")),
                            )
                        }),
                )
                .when(!meta_text.is_empty(), |d| {
                    d.child(
                        div()
                            .w_full()
                            .pl(px(24.))
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(11.5))
                            .line_height(px(14.))
                            .text_color(if unschedulable {
                                look.amber
                            } else {
                                look.muted
                            })
                            .child(meta_text),
                    )
                })
                .child(stats_row)
                .into_any_element()
        };

        // --- Left backlog stack ---
        let mut stack_el = div()
            .when(narrow, |d| d.w_full())
            .when(!narrow, |d| d.w(STACK_WIDTH).flex_none())
            .min_h(STACK_MIN_HEIGHT)
            .p(px(4.))
            .rounded(px(12.))
            .bg(look.lane)
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .w_full()
                    .h(px(30.))
                    .pl(px(8.))
                    .pr(px(6.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child("To schedule"),
                    )
                    .child(
                        div()
                            .min_w(px(20.))
                            .h(px(18.))
                            .px(px(5.))
                            .rounded_full()
                            .bg(look.count_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .font(tnum_font.clone())
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.text)
                            .child(unplaced_tasks.len().to_string()),
                    ),
            );

        if unplaced_tasks.is_empty() {
            stack_el = stack_el.child(
                div()
                    .flex_1()
                    .w_full()
                    .py(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.faint)
                    .child("Everything's scheduled"),
            );
        } else {
            for task in &unplaced_tasks {
                stack_el = stack_el.child(build_tile(
                    task,
                    None,
                    1,
                    1,
                    effective_usage(task.usage),
                    false,
                    format!("stack-{}", task.id),
                ));
            }
        }

        // --- Right week grid ---
        let mut day_header_row = div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(4.))
            .child(div().w(TIME_COL_WIDTH).flex_none());

        for day in &self.days {
            let name_upper = day.name.to_uppercase();
            let day_label = tracked_text_el(
                name_upper,
                theme.font_family.clone(),
                px(10.5),
                px(14.),
                FontWeight::MEDIUM,
                px(0.5),
                look.muted,
                window,
            );
            day_header_row = day_header_row.child(
                div()
                    .flex_1()
                    .min_w(if narrow { px(0.) } else { DAY_MIN_WIDTH })
                    .h(px(26.))
                    .pt(px(5.))
                    .px(px(8.))
                    .rounded(px(10.))
                    .bg(look.well)
                    .border_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.))
                    .child(day_label)
                    .when_some(day.date.clone(), |d, date| {
                        d.child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .line_height(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.text)
                                .child(date),
                        )
                    }),
            );
        }

        let mut week_col = div()
            .when(narrow, |d| d.w_full())
            .when(!narrow, |d| d.flex_1().min_w_0())
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(day_header_row);

        for (s_idx, session_label) in self.sessions.iter().enumerate() {
            let mut row = div().w_full().flex().items_stretch().gap(px(4.)).child(
                div()
                    .w(TIME_COL_WIDTH)
                    .flex_none()
                    .pt(px(6.))
                    .font(tnum_font.clone())
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .text_color(look.faint)
                    .child(session_label.clone()),
            );

            for (d_idx, day) in self.days.iter().enumerate() {
                let cell_idx = d_idx * sessions_len + s_idx;
                let is_past = cell_idx < now_cell;
                let is_now = cell_idx == now_cell;
                let is_drop_hover = drag_state
                    .as_ref()
                    .is_some_and(|d| d.active && d.hover_cell == Some(cell_idx));

                let cell_pieces: Vec<&ScheduledPiece> =
                    pieces.iter().filter(|p| p.cell == cell_idx).collect();

                let used_val = cell_used.get(cell_idx).copied().unwrap_or(0.0);
                let fill_ratio = (used_val / limit_val).clamp(0.0, 1.0) as f32;

                let st_cell_bounds = state.clone();
                let st_cell_click = state.clone();
                let tasks_cell = tasks_rc.clone();
                let on_place_cell = self.on_place.clone();
                let on_move_cell = self.on_move.clone();
                let now_slot = self.now;
                let target_slot = SessionSlot::new(d_idx, s_idx);
                let slot_aria = format!("{} {}", day.name, session_label);

                let mut cell_el = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("cell-{cell_idx}"),
                    )))
                    .role(Role::Button)
                    .aria_label(slot_aria)
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_w(if narrow { px(0.) } else { DAY_MIN_WIDTH })
                    .h(CELL_HEIGHT)
                    .pt(px(4.))
                    .px(px(4.))
                    .pb(px(20.))
                    .rounded(px(12.))
                    .bg(if is_drop_hover {
                        look.accent_bg
                    } else if is_past {
                        Hsla::transparent_black()
                    } else {
                        look.well
                    })
                    .border_1()
                    .border_color(if is_drop_hover {
                        look.accent
                    } else {
                        look.line
                    })
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        // Clicking an open slot while a task popover is open places/moves it here.
                        let maybe_tid = st_cell_click
                            .read(cx)
                            .popover
                            .as_ref()
                            .map(|p| (p.task_id.clone(), p.piece_cell));
                        let Some((tid, prev_cell)) = maybe_tid else {
                            return;
                        };
                        if is_past {
                            return;
                        }
                        let current_pieces = st_cell_click.read(cx).pieces.clone();
                        if let Some(updated) = drop_task_at(
                            &current_pieces,
                            &tasks_cell,
                            tid.as_ref(),
                            cell_idx,
                            days_len,
                            sessions_len,
                            now_slot,
                            limit_val,
                            min_piece_val,
                        ) {
                            st_cell_click.update(cx, |s, cx| {
                                s.pieces = updated;
                                s.popover = None;
                                cx.notify();
                            });
                            if let Some(task) = tasks_cell.iter().find(|t| t.id == tid) {
                                if let Some(prev) = prev_cell {
                                    let from_slot =
                                        SessionSlot::new(prev / sessions_len, prev % sessions_len);
                                    if let Some(cb) = &on_move_cell {
                                        cb(task, from_slot, target_slot, window, cx);
                                    }
                                } else if let Some(cb) = &on_place_cell {
                                    cb(task, target_slot, window, cx);
                                }
                            }
                        }
                    })
                    .child(
                        div().absolute().inset_0().child(
                            canvas(
                                move |b, _, cx| {
                                    st_cell_bounds.update(cx, |s, _| {
                                        s.cell_bounds.insert(cell_idx, b);
                                    });
                                },
                                |_, _, _, _| {},
                            )
                            .size_full(),
                        ),
                    );

                if cell_pieces.len() <= MAX_PER_CELL {
                    for piece in &cell_pieces {
                        if let Some(task) = self.tasks.iter().find(|t| t.id == piece.task_id) {
                            cell_el = cell_el.child(build_tile(
                                task,
                                Some(cell_idx),
                                piece.part,
                                piece.parts,
                                piece.usage,
                                is_past,
                                format!("cell-{cell_idx}-{}", piece.task_id),
                            ));
                        }
                    }
                } else {
                    if let Some(first) = cell_pieces.first()
                        && let Some(task) = self.tasks.iter().find(|t| t.id == first.task_id)
                    {
                        cell_el = cell_el.child(build_tile(
                            task,
                            Some(cell_idx),
                            first.part,
                            first.parts,
                            first.usage,
                            is_past,
                            format!("cell-{cell_idx}-{}", first.task_id),
                        ));
                    }
                    let extra = cell_pieces.len() - 1;
                    cell_el = cell_el.child(
                        div()
                            .flex_none()
                            .w_full()
                            .h(px(24.))
                            .px(px(8.))
                            .rounded(px(8.))
                            .bg(look.card)
                            .border_1()
                            .border_color(look.line)
                            .flex()
                            .items_center()
                            .text_size(px(11.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .when(is_past, |d| d.opacity(0.45))
                            .child(format!("+{extra} more")),
                    );
                }

                // Bottom usage meter bar
                cell_el = cell_el.child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .right(px(8.))
                        .bottom(px(9.))
                        .h(px(4.))
                        .rounded(px(2.))
                        .bg(look.track)
                        .overflow_hidden()
                        .when(is_past, |d| d.opacity(0.5))
                        .child(
                            div()
                                .h_full()
                                .w(relative(fill_ratio))
                                .rounded(px(2.))
                                .bg(look.meter),
                        ),
                );

                // Red `now` line + left dot on `now_cell`
                if is_now {
                    let now_col = look.now;
                    cell_el = cell_el.child(
                        div()
                            .absolute()
                            .top(px(-2.))
                            .left_0()
                            .right_0()
                            .h(px(4.))
                            .child(
                                canvas(
                                    |_, _, _| {},
                                    move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                                        let y = b.origin.y + px(1.5);
                                        let mut pb = PathBuilder::stroke(px(1.5));
                                        pb.move_to(point(b.left(), y));
                                        pb.line_to(point(b.right(), y));
                                        if let Ok(path) = pb.build() {
                                            window.paint_path(path, now_col);
                                        }
                                        paint_circle(point(b.left(), y), px(4.), now_col, window);
                                    },
                                )
                                .size_full(),
                            ),
                    );
                }

                row = row.child(cell_el);
            }

            week_col = week_col.child(row);
        }

        // --- Body card ---
        let body_el = div()
            .w_full()
            .p(px(10.))
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .when(narrow, |d| d.flex_col().gap(px(12.)))
            .when(!narrow, |d| d.flex_row().items_stretch().gap(px(12.)))
            .child(stack_el)
            .child(week_col);

        // --- Task info popover ---
        let popover_el = open_popover.and_then(|pop| {
            let task = self.tasks.iter().find(|t| t.id == pop.task_id)?;
            let resolved_logo = task
                .logo
                .clone()
                .or_else(|| {
                    task.agent
                        .as_ref()
                        .and_then(|a| agent_logos.get(a).cloned())
                })
                .unwrap_or_else(|| {
                    let seed = task.agent.as_deref().unwrap_or_else(|| task.title.as_ref());
                    ScheduleLogo::Initial(initial_char(seed).into())
                });

            let session_desc = if let Some(c) = pop.piece_cell {
                let d_idx = c / sessions_len;
                let s_idx = c % sessions_len;
                let d_name = self
                    .days
                    .get(d_idx)
                    .map(|d| d.name.as_ref())
                    .unwrap_or("Day");
                let s_name = self
                    .sessions
                    .get(s_idx)
                    .map(SharedString::as_ref)
                    .unwrap_or("");
                format!("{d_name} · {s_name}")
            } else {
                "To schedule".to_owned()
            };

            let needs_text = if task.usage.is_finite() {
                format!("{}% of session", effective_usage(task.usage).round() as i64)
            } else {
                "No estimate".to_owned()
            };

            let is_booked = pieces.iter().any(|p| p.task_id == task.id && p.booked);
            let footer_hint = if is_booked {
                "Booked slot · click an open session to move"
            } else if pop.piece_cell.is_some() {
                "Click any open session to move · Esc to close"
            } else {
                "Click any open session to schedule · Esc to close"
            };

            let dl_row = |k: SharedString, v: SharedString| {
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child(div().text_color(look.muted).child(k))
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(v),
                    )
            };

            let mut dl = div()
                .w_full()
                .pt(px(8.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(5.));

            if let Some(ag) = &task.agent {
                dl = dl.child(dl_row("Agent".into(), ag.clone()));
            }
            dl = dl.child(dl_row("Session".into(), session_desc.into()));
            for st in &task.stats {
                let k = st
                    .label
                    .clone()
                    .unwrap_or_else(|| st.icon.default_label().into());
                dl = dl.child(dl_row(k, st.value.clone()));
            }
            dl = dl.child(dl_row("Needs".into(), needs_text.into()));

            let card = div()
                .id(ElementId::from((self.id.clone(), "info-popover")))
                .role(Role::Region)
                .aria_label(format!("{} info", task.title))
                .test_support()
                .w(POPOVER_WIDTH)
                .p(px(12.))
                .rounded(px(14.))
                .bg(look.card)
                .shadow(look.popover_shadow.clone())
                .font_family(theme.font_family.clone())
                .flex()
                .flex_col()
                .gap(px(8.))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(
                            div()
                                .flex_none()
                                .size(px(18.))
                                .rounded(px(5.))
                                .bg(look.card)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(render_logo_glyph(&resolved_logo, px(12.), &look)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.strong)
                                .child(task.title.clone()),
                        )
                        .when(pop.parts > 1, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(11.))
                                    .text_color(look.muted)
                                    .child(format!("{}/{}", pop.part, pop.parts)),
                            )
                        }),
                )
                .when_some(task.detail.clone(), |d, detail| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(look.text)
                            .child(detail),
                    )
                })
                .child(dl)
                .child(
                    div()
                        .pt(px(7.))
                        .border_t_1()
                        .border_color(look.line)
                        .text_size(px(11.))
                        .line_height(px(15.))
                        .text_color(look.faint)
                        .child(footer_hint),
                );

            let pos = point(
                (pop.anchor.center().x - POPOVER_WIDTH * 0.5).max(px(8.)),
                pop.anchor.bottom() + px(6.),
            );
            Some(
                deferred(
                    anchored()
                        .position(pos)
                        .snap_to_window_with_margin(px(8.))
                        .child(card),
                )
                .with_priority(3),
            )
        });

        // Root pointer handlers for drag-and-drop and click-outside popover dismiss
        let st_measure = state.clone();
        let st_move = state.clone();
        let st_up = state.clone();
        let st_dismiss = state.clone();
        let st_key = state;
        let tasks_up = tasks_rc;
        let on_place_up = self.on_place;
        let on_move_up = self.on_move;
        let now_up = self.now;

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .test_support()
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.ink)
            .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                st_dismiss.update(cx, |s, cx| {
                    if s.popover.is_some() {
                        s.popover = None;
                        cx.notify();
                    }
                });
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                st_move.update(cx, |s, cx| {
                    let Some(drag) = s.drag.as_mut() else {
                        return;
                    };
                    let dx = f32::from(ev.position.x - drag.start_pos.x);
                    let dy = f32::from(ev.position.y - drag.start_pos.y);
                    if !drag.active && (dx * dx + dy * dy).sqrt() > 5.0 {
                        drag.active = true;
                        s.popover = None;
                    }
                    if drag.active {
                        let hit = s
                            .cell_bounds
                            .iter()
                            .find(|(c, b)| **c >= now_cell && b.contains(&ev.position))
                            .map(|(c, _)| *c);
                        if drag.hover_cell != hit {
                            drag.hover_cell = hit;
                            cx.notify();
                        }
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |ev: &MouseUpEvent, window, cx| {
                let maybe_drop = st_up.update(cx, |s, cx| {
                    let drag = s.drag.take()?;
                    if !drag.active {
                        return None;
                    }
                    let target = s
                        .cell_bounds
                        .iter()
                        .find(|(c, b)| **c >= now_cell && b.contains(&ev.position))
                        .map(|(c, _)| *c)?;
                    let prev_cell = s
                        .pieces
                        .iter()
                        .find(|p| p.task_id == drag.task_id)
                        .map(|p| p.cell);
                    let updated = drop_task_at(
                        &s.pieces,
                        &tasks_up,
                        drag.task_id.as_ref(),
                        target,
                        days_len,
                        sessions_len,
                        now_up,
                        limit_val,
                        min_piece_val,
                    )?;
                    s.pieces = updated;
                    cx.notify();
                    Some((drag.task_id, prev_cell, target))
                });
                if let Some((tid, prev_cell, target)) = maybe_drop
                    && let Some(task) = tasks_up.iter().find(|t| t.id == tid)
                {
                    let to_slot = SessionSlot::new(target / sessions_len, target % sessions_len);
                    if let Some(prev) = prev_cell {
                        let from_slot = SessionSlot::new(prev / sessions_len, prev % sessions_len);
                        if let Some(cb) = &on_move_up {
                            cb(task, from_slot, to_slot, window, cx);
                        }
                    } else if let Some(cb) = &on_place_up {
                        cb(task, to_slot, window, cx);
                    }
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    st_key.update(cx, |s, cx| {
                        if s.popover.is_some() || s.drag.is_some() {
                            s.popover = None;
                            s.drag = None;
                            cx.notify();
                        }
                    });
                }
            })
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
            .child(header_bar)
            .child(body_el)
            .when_some(popover_el, |d, p| d.child(p))
    }
}

fn render_logo_glyph(logo: &ScheduleLogo, dim: Pixels, look: &Look) -> AnyElement {
    if let Some(image) = logo_image(logo, look.dark) {
        img(ImageSource::Render(image))
            .flex_none()
            .size(dim)
            .object_fit(ObjectFit::Contain)
            .into_any_element()
    } else {
        let ch = match logo {
            ScheduleLogo::Initial(s) => s.clone(),
            _ => "?".into(),
        };
        div()
            .flex_none()
            .size(dim)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.5))
            .line_height(px(12.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(look.text)
            .child(ch)
            .into_any_element()
    }
}

fn p_box(b: Bounds<Pixels>, x: f32, y: f32, vb: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / vb),
        b.origin.y + b.size.height * (y / vb),
    )
}

/// 12×12 two-sparkle icon for the Auto mode button.
fn icon_sparkles(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let mut star = |cx: f32, cy: f32, r: f32, inner: f32| {
                        let mut pb = PathBuilder::fill();
                        pb.move_to(pt(cx, cy - r));
                        pb.curve_to(pt(cx + r, cy), pt(cx + inner, cy - inner));
                        pb.curve_to(pt(cx, cy + r), pt(cx + inner, cy + inner));
                        pb.curve_to(pt(cx - r, cy), pt(cx - inner, cy + inner));
                        pb.curve_to(pt(cx, cy - r), pt(cx - inner, cy - inner));
                        pb.close();
                        if let Ok(p) = pb.build() {
                            window.paint_path(p, color);
                        }
                    };
                    star(5.0, 6.6, 3.8, 0.7);
                    star(9.4, 2.8, 2.0, 0.35);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// 12×12 stroke icons for [`TaskStatIcon`].
fn render_stat_icon(icon: TaskStatIcon, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .size(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 12.0);
                    let sw = b.size.width * (1.15 / 12.0);
                    match icon {
                        TaskStatIcon::Files => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(pt(3.0, 1.8));
                            pb.line_to(pt(7.2, 1.8));
                            pb.line_to(pt(9.5, 4.1));
                            pb.line_to(pt(9.5, 10.2));
                            pb.line_to(pt(3.0, 10.2));
                            pb.line_to(pt(3.0, 1.8));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                            let mut fold = PathBuilder::stroke(sw);
                            fold.move_to(pt(7.0, 1.8));
                            fold.line_to(pt(7.0, 4.2));
                            fold.line_to(pt(9.5, 4.2));
                            if let Ok(p) = fold.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TaskStatIcon::Pr => {
                            let mut stem = PathBuilder::stroke(sw);
                            stem.move_to(pt(3.5, 4.2));
                            stem.line_to(pt(3.5, 8.0));
                            if let Ok(p) = stem.build() {
                                window.paint_path(p, color);
                            }
                            let mut br = PathBuilder::stroke(sw);
                            br.move_to(pt(6.4, 3.0));
                            br.line_to(pt(8.5, 3.0));
                            br.line_to(pt(8.5, 8.0));
                            if let Ok(p) = br.build() {
                                window.paint_path(p, color);
                            }
                            paint_circle(pt(3.5, 3.0), px(1.3), color, window);
                            paint_circle(pt(3.5, 9.2), px(1.3), color, window);
                            paint_circle(pt(8.5, 9.2), px(1.3), color, window);
                        }
                        TaskStatIcon::Tests => {
                            let mut ring = PathBuilder::stroke(sw);
                            let steps = 20;
                            for i in 0..=steps {
                                let a = std::f32::consts::TAU * (i as f32 / steps as f32);
                                let p = pt(6.0 + 4.0 * a.cos(), 6.0 + 4.0 * a.sin());
                                if i == 0 {
                                    ring.move_to(p);
                                } else {
                                    ring.line_to(p);
                                }
                            }
                            if let Ok(p) = ring.build() {
                                window.paint_path(p, color);
                            }
                            let mut ck = PathBuilder::stroke(sw);
                            ck.move_to(pt(4.1, 6.1));
                            ck.line_to(pt(5.4, 7.4));
                            ck.line_to(pt(8.0, 4.6));
                            if let Ok(p) = ck.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TaskStatIcon::Messages => {
                            let mut pb = PathBuilder::stroke(sw);
                            pb.move_to(pt(2.0, 2.6));
                            pb.line_to(pt(10.0, 2.6));
                            pb.line_to(pt(10.0, 8.2));
                            pb.line_to(pt(5.2, 8.2));
                            pb.line_to(pt(2.6, 10.2));
                            pb.line_to(pt(2.6, 8.2));
                            pb.line_to(pt(2.0, 8.2));
                            pb.line_to(pt(2.0, 2.6));
                            if let Ok(p) = pb.build() {
                                window.paint_path(p, color);
                            }
                        }
                        TaskStatIcon::Issues => {
                            let mut ring = PathBuilder::stroke(sw);
                            let steps = 20;
                            for i in 0..=steps {
                                let a = std::f32::consts::TAU * (i as f32 / steps as f32);
                                let p = pt(6.0 + 4.0 * a.cos(), 6.0 + 4.0 * a.sin());
                                if i == 0 {
                                    ring.move_to(p);
                                } else {
                                    ring.line_to(p);
                                }
                            }
                            if let Ok(p) = ring.build() {
                                window.paint_path(p, color);
                            }
                            paint_circle(pt(6.0, 6.0), px(1.2), color, window);
                        }
                        TaskStatIcon::Links => {
                            let mut l1 = PathBuilder::stroke(sw);
                            l1.move_to(pt(5.0, 7.0));
                            l1.line_to(pt(7.0, 5.0));
                            if let Ok(p) = l1.build() {
                                window.paint_path(p, color);
                            }
                            let mut a = PathBuilder::stroke(sw);
                            a.move_to(pt(5.2, 4.2));
                            a.line_to(pt(7.2, 2.2));
                            a.line_to(pt(9.8, 4.8));
                            a.line_to(pt(7.8, 6.8));
                            if let Ok(p) = a.build() {
                                window.paint_path(p, color);
                            }
                            let mut c = PathBuilder::stroke(sw);
                            c.move_to(pt(6.8, 7.8));
                            c.line_to(pt(4.8, 9.8));
                            c.line_to(pt(2.2, 7.2));
                            c.line_to(pt(4.2, 5.2));
                            if let Ok(p) = c.build() {
                                window.paint_path(p, color);
                            }
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
