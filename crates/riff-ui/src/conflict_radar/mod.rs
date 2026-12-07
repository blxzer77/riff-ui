//! riff-uiux `ConflictRadar`: agents working on parallel branches at once,
//! file-by-agent overlap matrix, conflict link bars, one-sentence way picker,
//! and merge readiness button.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, anchored, canvas, deferred, div, font, point,
    prelude::FluentBuilder as _, px, svg,
};

use crate::paint::{hex, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    AVATAR_SIZE, COL_NARROW, COL_WIDE, FILE_MIN_WIDE, FILE_NARROW, HEAD_HEIGHT, Look, MAX_WIDTH,
    NAME_MIN_COL, NARROW_BP, PICK_HEIGHT_NARROW, PICK_HEIGHT_WIDE, POPOVER_WIDTH, ROW_HEIGHT,
    TABLE_HEAD_HEIGHT, WAY_HEIGHT_NARROW, WAY_HEIGHT_WIDE,
};

/// Whether a parallel agent is still editing or finished.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadarAgentStatus {
    Running,
    #[default]
    Done,
}

/// Visual mark shown in an agent's 18×18 avatar tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RadarAgentAvatar {
    Claude,
    OpenAi,
    Grok,
    Gemini,
    Initials(SharedString),
    Svg(SharedString),
}

/// One agent column in [`ConflictRadar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadarAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub avatar: Option<RadarAgentAvatar>,
    pub status: RadarAgentStatus,
}

impl RadarAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            avatar: None,
            status: RadarAgentStatus::Done,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn avatar(mut self, avatar: RadarAgentAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    pub fn status(mut self, status: RadarAgentStatus) -> Self {
        self.status = status;
        self
    }

    pub fn running(mut self) -> Self {
        self.status = RadarAgentStatus::Running;
        self
    }
}

/// One agent's line-range change on a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadarEdit {
    pub agent_id: SharedString,
    pub lines: (u32, u32),
    pub summary: Option<SharedString>,
    pub active: bool,
}

impl RadarEdit {
    pub fn new(agent_id: impl Into<SharedString>, from: u32, to: u32) -> Self {
        Self {
            agent_id: agent_id.into(),
            lines: (from, to),
            summary: None,
            active: false,
        }
    }

    pub fn summary(mut self, summary: impl Into<SharedString>) -> Self {
        self.summary = Some(summary.into());
        self
    }

    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    pub(crate) fn normalized_lines(&self) -> (u32, u32) {
        if self.lines.0 <= self.lines.1 {
            self.lines
        } else {
            (self.lines.1, self.lines.0)
        }
    }
}

/// One file row in [`ConflictRadar`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadarFile {
    pub path: SharedString,
    pub edits: Vec<RadarEdit>,
}

impl RadarFile {
    pub fn new(path: impl Into<SharedString>, edits: impl IntoIterator<Item = RadarEdit>) -> Self {
        Self {
            path: path.into(),
            edits: edits.into_iter().collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FileConflict {
    pub agents: Vec<SharedString>,
    pub from: u32,
    pub to: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileRowState {
    Conflict,
    Settled,
    Clean,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CellBarKind {
    None,
    Edit,
    Conflict,
    Kept,
    Lost,
}

/// Detects overlapping edits by distinct agents on one file.
pub(crate) fn detect_conflict(edits: &[RadarEdit]) -> Option<FileConflict> {
    let spans: Vec<(u32, u32)> = edits.iter().map(RadarEdit::normalized_lines).collect();
    let mut participating = vec![false; edits.len()];
    for i in 0..edits.len() {
        for j in (i + 1)..edits.len() {
            if edits[i].agent_id != edits[j].agent_id
                && spans[i].0 <= spans[j].1
                && spans[j].0 <= spans[i].1
            {
                participating[i] = true;
                participating[j] = true;
            }
        }
    }

    let mut agents: Vec<SharedString> = Vec::new();
    let mut min_from = u32::MAX;
    let mut max_to = 0u32;
    for (idx, edit) in edits.iter().enumerate() {
        if !participating[idx] {
            continue;
        }
        if !agents.contains(&edit.agent_id) {
            agents.push(edit.agent_id.clone());
        }
        min_from = min_from.min(spans[idx].0);
        max_to = max_to.max(spans[idx].1);
    }

    if agents.len() >= 2 {
        Some(FileConflict {
            agents,
            from: min_from,
            to: max_to,
        })
    } else {
        None
    }
}

/// Computes the merge button label and whether merging is ready.
pub(crate) fn merge_button_state(
    open_conflicts: usize,
    running_agents: usize,
    touching_agents: usize,
) -> (String, bool) {
    if open_conflicts > 0 {
        let label = if open_conflicts == 1 {
            "1 conflict to settle".to_owned()
        } else {
            format!("{open_conflicts} conflicts to settle")
        };
        (label, false)
    } else if running_agents > 0 {
        let label = if running_agents == 1 {
            "Waiting for 1 agent".to_owned()
        } else {
            format!("Waiting for {running_agents} agents")
        };
        (label, false)
    } else if touching_agents > 0 {
        let label = if touching_agents == 1 {
            "Merge 1 branch".to_owned()
        } else {
            format!("Merge {touching_agents} branches")
        };
        (label, true)
    } else {
        ("Nothing to merge".to_owned(), false)
    }
}

/// Computes the calm empty-state copy for Card 2 when no file has a conflict.
pub(crate) fn empty_pick_message(running_agents: usize, touching_agents: usize) -> String {
    if running_agents > 0 {
        if running_agents == 1 {
            "Watching 1 agent for overlaps".to_owned()
        } else {
            format!("Watching {running_agents} agents for overlaps")
        }
    } else if touching_agents > 1 {
        "No overlaps – the branches merge cleanly".to_owned()
    } else if touching_agents == 1 {
        "No overlaps – the branch merges cleanly".to_owned()
    } else {
        "No changes yet".to_owned()
    }
}

pub(crate) fn split_path(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(idx) => (&path[..=idx], &path[idx + 1..]),
        None => ("", path),
    }
}

fn agent_initials(name: &str) -> String {
    let mut out: String = name
        .split_whitespace()
        .take(2)
        .filter_map(|w| w.chars().next())
        .flat_map(char::to_uppercase)
        .collect();
    if out.is_empty() {
        out.push('?');
    }
    out
}

pub type ResolveHandler = Rc<dyn Fn(&str, &str, &mut Window, &mut App) + 'static>;
pub type MergeHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Optional visual/state pins for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct ConflictRadarPin {
    pub selected_path: Option<SharedString>,
    pub hovered_agent: Option<usize>,
    pub hovered_cell: Option<(usize, usize)>,
}

struct RadarState {
    resolved: BTreeMap<SharedString, SharedString>,
    selected_path: Option<SharedString>,
    hovered_agent: Option<usize>,
    hovered_agent_bounds: Bounds<Pixels>,
    hovered_cell: Option<(usize, usize)>,
    hovered_cell_bounds: Bounds<Pixels>,
    root_width: Cell<Pixels>,
}

/// Parallel-agent file overlap radar with conflict resolver and merge action.
#[derive(IntoElement)]
pub struct ConflictRadar {
    id: ElementId,
    agents: Vec<RadarAgent>,
    files: Vec<RadarFile>,
    title: SharedString,
    resolved: Option<BTreeMap<SharedString, SharedString>>,
    default_resolved: BTreeMap<SharedString, SharedString>,
    on_resolve: Option<ResolveHandler>,
    on_merge: Option<MergeHandler>,
    width: Option<Pixels>,
    pin: Option<ConflictRadarPin>,
}

impl ConflictRadar {
    pub fn new(
        id: impl Into<ElementId>,
        agents: impl IntoIterator<Item = RadarAgent>,
        files: impl IntoIterator<Item = RadarFile>,
    ) -> Self {
        Self {
            id: id.into(),
            agents: agents.into_iter().collect(),
            files: files.into_iter().collect(),
            title: "Parallel work".into(),
            resolved: None,
            default_resolved: BTreeMap::new(),
            on_resolve: None,
            on_merge: None,
            width: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn resolved(mut self, map: BTreeMap<SharedString, SharedString>) -> Self {
        self.resolved = Some(map);
        self
    }

    pub fn default_resolved(mut self, map: BTreeMap<SharedString, SharedString>) -> Self {
        self.default_resolved = map;
        self
    }

    pub fn on_resolve(mut self, f: impl Fn(&str, &str, &mut Window, &mut App) + 'static) -> Self {
        self.on_resolve = Some(Rc::new(f));
        self
    }

    pub fn on_merge(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_merge = Some(Rc::new(f));
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ConflictRadarPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ConflictRadar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_resolved = self.default_resolved.clone();
        let controlled_resolved = self.resolved.is_some();

        let state: Entity<RadarState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                RadarState {
                    resolved: init_resolved,
                    selected_path: None,
                    hovered_agent: None,
                    hovered_agent_bounds: Bounds::default(),
                    hovered_cell: None,
                    hovered_cell_bounds: Bounds::default(),
                    root_width: Cell::new(px(0.)),
                }
            });

        let (
            inner_resolved,
            inner_selected,
            inner_hovered_agent,
            hovered_agent_bounds,
            inner_hovered_cell,
            hovered_cell_bounds,
            measured_w,
        ) = {
            let s = state.read(cx);
            (
                s.resolved.clone(),
                s.selected_path.clone(),
                s.hovered_agent,
                s.hovered_agent_bounds,
                s.hovered_cell,
                s.hovered_cell_bounds,
                s.root_width.get(),
            )
        };

        let resolved_map = self.resolved.clone().unwrap_or(inner_resolved);
        let pin = self.pin.clone();
        let selected_path = pin
            .as_ref()
            .and_then(|p| p.selected_path.clone())
            .or(inner_selected);
        let hovered_agent = pin
            .as_ref()
            .and_then(|p| p.hovered_agent)
            .or(inner_hovered_agent);
        let hovered_cell = pin
            .as_ref()
            .and_then(|p| p.hovered_cell)
            .or(inner_hovered_cell);

        let eff_w = if let Some(w) = self.width {
            f32::from(w)
        } else if measured_w > px(0.) {
            f32::from(measured_w)
        } else {
            f32::from(MAX_WIDTH)
        };
        let narrow = eff_w <= NARROW_BP;
        let card_inner_w = (eff_w - 10.0).max(220.0);
        let agent_count = self.agents.len().max(1) as f32;
        let col_w = if narrow {
            ((card_inner_w - FILE_NARROW) / agent_count).max(32.0)
        } else {
            COL_WIDE.min(((card_inner_w - FILE_MIN_WIDE) / agent_count).max(COL_NARROW))
        };
        let show_agent_names = !narrow && col_w >= NAME_MIN_COL;

        // Precompute conflicts & row states for every file
        let conflicts: Vec<Option<FileConflict>> = self
            .files
            .iter()
            .map(|f| detect_conflict(&f.edits))
            .collect();

        let row_states: Vec<FileRowState> = self
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| match &conflicts[i] {
                None => FileRowState::Clean,
                Some(c) => {
                    if resolved_map
                        .get(&f.path)
                        .is_some_and(|pick| c.agents.contains(pick))
                    {
                        FileRowState::Settled
                    } else {
                        FileRowState::Conflict
                    }
                }
            })
            .collect();

        let open_conflicts = row_states
            .iter()
            .filter(|s| **s == FileRowState::Conflict)
            .count();
        let running_agents = self
            .agents
            .iter()
            .filter(|a| a.status == RadarAgentStatus::Running)
            .count();
        let touching_agents = self
            .agents
            .iter()
            .filter(|a| {
                self.files
                    .iter()
                    .any(|f| f.edits.iter().any(|e| e.agent_id == a.id))
            })
            .count();

        // Active conflict M: selected path if still a conflict, else first open conflict, else last conflict
        let active_conflict_idx: Option<usize> = selected_path
            .as_ref()
            .and_then(|sel| {
                self.files
                    .iter()
                    .position(|f| &f.path == sel)
                    .filter(|&idx| conflicts[idx].is_some())
            })
            .or_else(|| row_states.iter().position(|s| *s == FileRowState::Conflict))
            .or_else(|| conflicts.iter().rposition(Option::is_some));

        let (merge_label, merge_ready) =
            merge_button_state(open_conflicts, running_agents, touching_agents);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header bar
        let on_merge = self.on_merge.clone();
        let merge_btn = div()
            .id(ElementId::from((self.id.clone(), "merge")))
            .role(Role::Button)
            .aria_label(merge_label.clone())
            .test_support()
            .flex_none()
            .h(px(26.))
            .px(px(10.))
            .rounded(px(9.))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(px(18.))
            .whitespace_nowrap()
            .when(merge_ready, |d| {
                d.bg(look.chip)
                    .text_color(look.chip_ink)
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(cb) = &on_merge {
                            cb(window, cx);
                        }
                    })
            })
            .when(!merge_ready, |d| {
                d.bg(look.fill)
                    .text_color(look.muted)
                    .cursor(CursorStyle::Arrow)
            })
            .child(merge_label);

        let header = div()
            .w_full()
            .h(HEAD_HEIGHT)
            .pl(px(14.))
            .pr(px(8.))
            .pb(px(4.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(radar_glyph(look.accent))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .child(merge_btn);

        // Card 1: Matrix table
        let legend_el = || {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(legend_item("Changed", look.edit_bg, look.edit_edge, &look))
                .child(legend_item("Conflict", look.hit_bg, look.hit_edge, &look))
                .child(legend_item("Kept", look.ok_bg, look.ok_edge, &look))
        };

        let mut agent_heads = div()
            .flex_none()
            .w(px(col_w * self.agents.len() as f32))
            .h_full()
            .flex()
            .items_center();

        for (ai, agent) in self.agents.iter().enumerate() {
            let st_h = state.clone();
            let st_m = state.clone();
            let is_hov = hovered_agent == Some(ai);
            agent_heads = agent_heads.child(
                div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("agent-head-{ai}"),
                    )))
                    .relative()
                    .flex_none()
                    .w(px(col_w))
                    .h_full()
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(6.))
                    .cursor(CursorStyle::PointingHand)
                    .when(is_hov, |d| d.bg(look.hover))
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            if *h {
                                s.hovered_agent = Some(ai);
                            } else if s.hovered_agent == Some(ai) {
                                s.hovered_agent = None;
                            }
                            cx.notify();
                        });
                    })
                    .child(avatar_tile(agent, &look))
                    .when(show_agent_names, |d| {
                        d.child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(if is_hov { look.ink } else { look.muted })
                                .child(agent.name.clone()),
                        )
                    })
                    .when(is_hov, |d| {
                        d.child(
                            canvas(
                                move |bounds, _, cx| {
                                    st_m.update(cx, |s, _| {
                                        s.hovered_agent_bounds = bounds;
                                    });
                                },
                                |_, (), _, _| {},
                            )
                            .absolute()
                            .inset_0(),
                        )
                    }),
            );
        }

        let table_head = div()
            .w_full()
            .h(TABLE_HEAD_HEIGHT)
            .flex()
            .items_center()
            .child(
                div()
                    .when(narrow, |d| d.flex_none().w(px(FILE_NARROW)))
                    .when(!narrow, |d| d.flex_1().min_w(px(FILE_MIN_WIDE)))
                    .h_full()
                    .pl(px(14.))
                    .pr(px(8.))
                    .flex()
                    .items_center()
                    .when(!narrow, |d| d.child(legend_el())),
            )
            .child(agent_heads);

        let mut table_card = div()
            .w_full()
            .overflow_hidden()
            .rounded(px(16.))
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .shadow(look.card_shadow.clone())
            .flex()
            .flex_col()
            .child(table_head);

        for (fi, file) in self.files.iter().enumerate() {
            let rstate = row_states[fi];
            let conflict = conflicts[fi].as_ref();
            let is_selected_row = active_conflict_idx == Some(fi);
            let row_bg = if is_selected_row && rstate == FileRowState::Conflict {
                Some(look.hit_row)
            } else if is_selected_row && rstate == FileRowState::Settled {
                Some(look.pressed)
            } else if fi % 2 == 1 {
                Some(look.zebra)
            } else {
                None
            };

            let dot_color = match rstate {
                FileRowState::Conflict => look.hit,
                FileRowState::Settled => look.ok,
                FileRowState::Clean => look.fill,
            };
            let (dir, fname) = split_path(file.path.as_ref());

            // Compute conflict link horizontal span across agent columns
            let link_span = if rstate == FileRowState::Conflict
                && let Some(c) = conflict
            {
                let mut cols: Vec<usize> = self
                    .agents
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| c.agents.contains(&a.id))
                    .map(|(idx, _)| idx)
                    .collect();
                cols.sort_unstable();
                if cols.len() >= 2 {
                    Some((cols[0], *cols.last().unwrap()))
                } else {
                    None
                }
            } else {
                None
            };

            let mut cells_row = div()
                .relative()
                .flex_none()
                .w(px(col_w * self.agents.len() as f32))
                .h_full()
                .flex()
                .items_center();

            if let Some((min_c, max_c)) = link_span {
                let left = (min_c as f32 + 0.5) * col_w;
                let width = (max_c - min_c) as f32 * col_w;
                cells_row = cells_row.child(
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(17.25))
                        .w(px(width))
                        .h(px(1.5))
                        .bg(look.hit_edge),
                );
            }

            let pick_for_file = resolved_map.get(&file.path);
            for (ai, agent) in self.agents.iter().enumerate() {
                let edit = file.edits.iter().find(|e| e.agent_id == agent.id);
                let kind = match edit {
                    None => CellBarKind::None,
                    Some(_) => {
                        if let Some(c) = conflict
                            && c.agents.contains(&agent.id)
                        {
                            if let Some(pick) = pick_for_file
                                && c.agents.contains(pick)
                            {
                                if pick == &agent.id {
                                    CellBarKind::Kept
                                } else {
                                    CellBarKind::Lost
                                }
                            } else {
                                CellBarKind::Conflict
                            }
                        } else {
                            CellBarKind::Edit
                        }
                    }
                };

                let bar_el = bar_pill(kind, narrow, &look);
                let is_cell_hov = hovered_cell == Some((fi, ai));
                let has_edit = edit.is_some();
                let st_ch = state.clone();
                let st_cm = state.clone();

                let mut cell_box = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("cell-{fi}-{ai}"),
                    )))
                    .relative()
                    .flex_none()
                    .w(px(col_w))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(bar_el);

                if has_edit {
                    cell_box = cell_box
                        .on_hover(move |h, _, cx| {
                            st_ch.update(cx, |s, cx| {
                                if *h {
                                    s.hovered_cell = Some((fi, ai));
                                } else if s.hovered_cell == Some((fi, ai)) {
                                    s.hovered_cell = None;
                                }
                                cx.notify();
                            });
                        })
                        .when(is_cell_hov, |d| {
                            d.child(
                                canvas(
                                    move |bounds, _, cx| {
                                        st_cm.update(cx, |s, _| {
                                            s.hovered_cell_bounds = bounds;
                                        });
                                    },
                                    |_, (), _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                        });
                }

                cells_row = cells_row.child(cell_box);
            }

            let file_cell = div()
                .when(narrow, |d| d.flex_none().w(px(FILE_NARROW)))
                .when(!narrow, |d| d.flex_1().min_w(px(FILE_MIN_WIDE)))
                .h_full()
                .pl(px(14.))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .min_w_0()
                .child(
                    div()
                        .flex_none()
                        .w(px(6.))
                        .h(px(6.))
                        .rounded_full()
                        .bg(dot_color),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .flex()
                        .items_center()
                        .text_size(px(12.5))
                        .line_height(px(18.))
                        .when(!narrow && !dir.is_empty(), |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .text_color(look.faint)
                                    .child(dir.to_owned()),
                            )
                        })
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .child(fname.to_owned()),
                        ),
                );

            let clickable_row = conflict.is_some();
            let path_click = file.path.clone();
            let st_row = state.clone();
            let hover_bg = look.hover;

            let row = div()
                .id(ElementId::from((self.id.clone(), format!("file-row-{fi}"))))
                .w_full()
                .h(ROW_HEIGHT)
                .border_t_1()
                .border_color(look.line)
                .when_some(row_bg, |d, bg| d.bg(bg))
                .flex()
                .items_center()
                .child(file_cell)
                .child(cells_row);

            let row_el: AnyElement = if clickable_row {
                row.role(Role::Button)
                    .aria_label(file.path.clone())
                    .cursor(CursorStyle::PointingHand)
                    .when(!is_selected_row, |d| d.hover(move |s| s.bg(hover_bg)))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_row.update(cx, |s, cx| {
                            s.selected_path = Some(path_click.clone());
                            cx.notify();
                        });
                    })
                    .test_support()
                    .into_any_element()
            } else {
                row.into_any_element()
            };

            table_card = table_card.child(row_el);
        }

        if narrow {
            table_card = table_card.child(
                div()
                    .w_full()
                    .h(TABLE_HEAD_HEIGHT)
                    .border_t_1()
                    .border_color(look.line)
                    .px(px(14.))
                    .flex()
                    .items_center()
                    .child(legend_el()),
            );
        }

        // Card 2: Pick a way / Settled / Empty state
        let pick_card = if let Some(idx) = active_conflict_idx
            && let Some(conflict) = &conflicts[idx]
        {
            let file = &self.files[idx];
            let (_, fname) = split_path(file.path.as_ref());
            let picked = resolved_map
                .get(&file.path)
                .filter(|p| conflict.agents.contains(*p))
                .cloned();
            let is_settled = picked.is_some();

            let pick_head = div()
                .w_full()
                .pt(px(14.))
                .px(px(16.))
                .pb(px(8.))
                .flex()
                .items_baseline()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(18.))
                        .text_color(look.ink)
                        .child(if is_settled { "Settled" } else { "Pick a way" }),
                )
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(format!("{fname} · lines {}–{}", conflict.from, conflict.to)),
                );

            let mut ways = div()
                .w_full()
                .flex_1()
                .px(px(12.))
                .pb(px(12.))
                .flex()
                .when(narrow, |d| d.flex_col().gap(px(6.)))
                .when(!narrow, |d| d.flex_row().gap(px(8.)));

            for agent_id in &conflict.agents {
                let agent = self.agents.iter().find(|a| &a.id == agent_id);
                let agent_name = agent
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| agent_id.clone());
                let edit = file.edits.iter().find(|e| &e.agent_id == agent_id);
                let summary_text = edit
                    .and_then(|e| e.summary.as_ref().filter(|s| !s.is_empty()).cloned())
                    .unwrap_or_else(|| {
                        if let Some(e) = edit {
                            let (from, to) = e.normalized_lines();
                            if from > 0 || to > 0 {
                                format!("Changes lines {from}–{to}").into()
                            } else {
                                "Changes this file".into()
                            }
                        } else {
                            "Changes this file".into()
                        }
                    });

                let is_kept = picked.as_ref() == Some(agent_id);
                let is_lost = is_settled && !is_kept;
                let st_pick = state.clone();
                let on_res = self.on_resolve.clone();
                let fpath = file.path.clone();
                let aid = agent_id.clone();
                let sel_bg = look.select;

                let avatar_el = match agent {
                    Some(a) => avatar_tile(a, &look),
                    None => initials_tile(&agent_initials(agent_name.as_ref()), &look),
                };

                let way_card = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("way-{idx}-{agent_id}"),
                    )))
                    .role(Role::Button)
                    .aria_label(agent_name.clone())
                    .test_support()
                    .when(narrow, |d| {
                        d.w_full().h(WAY_HEIGHT_NARROW).px(px(12.)).py(px(8.))
                    })
                    .when(!narrow, |d| {
                        d.flex_1().min_w_0().h(WAY_HEIGHT_WIDE).p(px(12.))
                    })
                    .rounded(px(12.))
                    .border_1()
                    .when(is_kept, |d| d.bg(look.card).border_color(look.line))
                    .when(!is_kept, |d| {
                        d.bg(look.hover)
                            .border_color(look.line)
                            .hover(move |s| s.bg(sel_bg))
                    })
                    .when(is_lost, |d| d.opacity(0.5))
                    .flex()
                    .flex_col()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if !controlled_resolved {
                            st_pick.update(cx, |s, cx| {
                                s.resolved.insert(fpath.clone(), aid.clone());
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_res {
                            cb(fpath.as_ref(), aid.as_ref(), window, cx);
                        }
                    })
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .min_w_0()
                            .child(avatar_el)
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_height(px(18.))
                                    .text_color(look.ink)
                                    .child(agent_name),
                            )
                            .when(is_kept, |d| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .h(px(18.))
                                        .px(px(6.))
                                        .rounded_full()
                                        .bg(look.ok_tag_bg)
                                        .flex()
                                        .items_center()
                                        .gap(px(3.))
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .line_height(px(14.))
                                        .text_color(look.ok_tag)
                                        .child(check_glyph(px(10.), look.ok_tag))
                                        .child("Kept"),
                                )
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .mt(if narrow { px(3.) } else { px(6.) })
                            .overflow_hidden()
                            .when(narrow, |d| d.whitespace_nowrap().text_ellipsis())
                            .when(!narrow, |d| d.max_h(px(54.)))
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .text_color(look.text)
                            .child(summary_text),
                    );

                ways = ways.child(way_card);
            }

            div()
                .w_full()
                .h(if narrow {
                    PICK_HEIGHT_NARROW
                } else {
                    PICK_HEIGHT_WIDE
                })
                .overflow_hidden()
                .rounded(px(16.))
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .child(pick_head)
                .child(ways)
        } else {
            div()
                .w_full()
                .h(if narrow {
                    PICK_HEIGHT_NARROW
                } else {
                    PICK_HEIGHT_WIDE
                })
                .rounded(px(16.))
                .bg(look.card)
                .border_1()
                .border_color(look.line)
                .shadow(look.card_shadow.clone())
                .flex()
                .items_center()
                .justify_center()
                .px(px(16.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(look.muted)
                .child(empty_pick_message(running_agents, touching_agents))
        };

        // Optional floating hover popover for an agent column header
        let agent_popover = hovered_agent.and_then(|ai| {
            let agent = self.agents.get(ai)?;
            let files_count = self
                .files
                .iter()
                .filter(|f| f.edits.iter().any(|e| e.agent_id == agent.id))
                .count();
            let conflicts_count = conflicts
                .iter()
                .filter(|c| c.as_ref().is_some_and(|c| c.agents.contains(&agent.id)))
                .count();
            let kept_count = self
                .files
                .iter()
                .enumerate()
                .filter(|(fi, f)| {
                    conflicts[*fi]
                        .as_ref()
                        .is_some_and(|c| c.agents.contains(&agent.id))
                        && resolved_map.get(&f.path) == Some(&agent.id)
                })
                .count();

            let is_running = agent.status == RadarAgentStatus::Running;
            let kpi_pill = |label: &'static str, count: usize| {
                div()
                    .flex_1()
                    .min_w_0()
                    .py(px(6.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .bg(look.hover)
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(
                        div()
                            .font(tnum_font.clone())
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(18.))
                            .text_color(look.ink)
                            .child(count.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(look.muted)
                            .child(label),
                    )
            };

            let card = div()
                .w(POPOVER_WIDTH)
                .p(px(12.))
                .rounded(px(14.))
                .bg(look.card)
                .shadow(look.popover_shadow.clone())
                .font_family(theme.font_family.clone())
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .child(avatar_tile(agent, &look))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(agent.name.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .h(px(18.))
                                .px(px(6.))
                                .rounded_full()
                                .bg(if is_running {
                                    look.edit_bg
                                } else {
                                    look.ok_tag_bg
                                })
                                .flex()
                                .items_center()
                                .text_size(px(11.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if is_running {
                                    look.edit_ink
                                } else {
                                    look.ok_tag
                                })
                                .child(if is_running { "Working" } else { "Done" }),
                        ),
                )
                .when_some(agent.model.clone(), |d, model| {
                    d.child(
                        div()
                            .mt(px(-4.))
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.muted)
                            .child(model),
                    )
                })
                .child(
                    div()
                        .w_full()
                        .flex()
                        .gap(px(6.))
                        .child(kpi_pill("Files", files_count))
                        .child(kpi_pill("Conflicts", conflicts_count))
                        .child(kpi_pill("Kept", kept_count)),
                );

            let pos = point(
                (hovered_agent_bounds.center().x - POPOVER_WIDTH * 0.5).max(px(8.)),
                hovered_agent_bounds.bottom() + px(6.),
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

        // Optional floating hover tooltip for an edited matrix cell
        let cell_tooltip = hovered_cell.and_then(|(fi, ai)| {
            let file = self.files.get(fi)?;
            let agent = self.agents.get(ai)?;
            let edit = file.edits.iter().find(|e| e.agent_id == agent.id)?;
            let conflict = conflicts[fi].as_ref();
            let pick = resolved_map.get(&file.path);
            let in_conflict = conflict.is_some_and(|c| c.agents.contains(&agent.id));
            let state_text = if edit.active {
                "Writing…"
            } else if in_conflict {
                if let Some(c) = conflict
                    && let Some(p) = pick
                    && c.agents.contains(p)
                {
                    if p == &agent.id { "Kept" } else { "Left out" }
                } else {
                    "Conflict"
                }
            } else {
                "Changed"
            };
            let (from, to) = edit.normalized_lines();
            let meta = if in_conflict && let Some(c) = conflict {
                let others: Vec<String> = c
                    .agents
                    .iter()
                    .filter(|id| *id != &agent.id)
                    .map(|id| {
                        self.agents
                            .iter()
                            .find(|a| &a.id == id)
                            .map(|a| a.name.to_string())
                            .unwrap_or_else(|| id.to_string())
                    })
                    .collect();
                if others.is_empty() {
                    format!("Lines {from}–{to}")
                } else {
                    format!("Lines {from}–{to} · overlaps {}", others.join(", "))
                }
            } else {
                format!("Lines {from}–{to}")
            };

            let tip = div()
                .max_w(px(260.))
                .py(px(8.))
                .px(px(10.))
                .rounded(px(10.))
                .bg(look.card)
                .shadow(look.popover_shadow.clone())
                .font_family(theme.font_family.clone())
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(16.))
                                .text_color(look.ink)
                                .child(agent.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .child(state_text),
                        ),
                )
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(11.5))
                        .line_height(px(16.))
                        .text_color(look.text)
                        .child(meta),
                );

            let pos = point(
                (hovered_cell_bounds.center().x - px(90.)).max(px(8.)),
                hovered_cell_bounds.bottom() + px(6.),
            );
            Some(
                deferred(
                    anchored()
                        .position(pos)
                        .snap_to_window_with_margin(px(8.))
                        .child(tip),
                )
                .with_priority(3),
            )
        });

        let st_measure = state.clone();
        let mut root = div()
            .id(self.id)
            .relative()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(table_card)
                    .child(pick_card),
            )
            .when_some(agent_popover, |d, pop| d.child(pop))
            .when_some(cell_tooltip, |d, tip| d.child(tip));

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH).child(
                canvas(
                    move |bounds, _, cx| {
                        st_measure.read(cx).root_width.set(bounds.size.width);
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        }

        root
    }
}

fn legend_item(label: &'static str, bg: Hsla, edge: Hsla, look: &Look) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .child(
            div()
                .flex_none()
                .w(px(12.))
                .h(px(6.))
                .rounded(px(3.))
                .bg(bg)
                .border_1()
                .border_color(edge),
        )
        .child(
            div()
                .text_size(px(11.))
                .line_height(px(14.))
                .text_color(look.muted)
                .whitespace_nowrap()
                .child(label),
        )
        .into_any_element()
}

fn bar_pill(kind: CellBarKind, narrow: bool, look: &Look) -> AnyElement {
    let w = if narrow { px(22.) } else { px(32.) };
    match kind {
        CellBarKind::None => div()
            .flex_none()
            .w(px(4.))
            .h(px(4.))
            .rounded_full()
            .bg(look.fill)
            .into_any_element(),
        CellBarKind::Edit => div()
            .flex_none()
            .w(w)
            .h(px(8.))
            .rounded_full()
            .bg(look.edit_bg)
            .border_1()
            .border_color(look.edit_edge)
            .into_any_element(),
        CellBarKind::Conflict => div()
            .flex_none()
            .w(w)
            .h(px(8.))
            .rounded_full()
            .bg(look.hit_bg)
            .border_1()
            .border_color(look.hit_edge)
            .into_any_element(),
        CellBarKind::Kept => div()
            .flex_none()
            .w(w)
            .h(px(8.))
            .rounded_full()
            .bg(look.ok_bg)
            .border_1()
            .border_color(look.ok_edge)
            .into_any_element(),
        CellBarKind::Lost => div()
            .flex_none()
            .w(px(12.))
            .h(px(8.))
            .rounded_full()
            .bg(look.fill)
            .into_any_element(),
    }
}

fn initials_tile(text: &str, look: &Look) -> AnyElement {
    div()
        .flex_none()
        .size(AVATAR_SIZE)
        .rounded(px(5.))
        .bg(look.fill)
        .border_1()
        .border_color(look.line)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(9.))
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(px(10.))
        .text_color(look.text)
        .child(text.to_owned())
        .into_any_element()
}

fn avatar_tile(agent: &RadarAgent, look: &Look) -> AnyElement {
    match &agent.avatar {
        None => initials_tile(&agent_initials(agent.name.as_ref()), look),
        Some(RadarAgentAvatar::Initials(text)) => initials_tile(text.as_ref(), look),
        Some(RadarAgentAvatar::Svg(path)) => div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded(px(5.))
            .bg(look.fill)
            .border_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_center()
            .child(svg().path(path.clone()).size(px(12.)).text_color(look.ink))
            .into_any_element(),
        Some(RadarAgentAvatar::Claude) => div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded(px(5.))
            .bg(hex(0xd97757))
            .flex()
            .items_center()
            .justify_center()
            .child(claude_glyph(hex(0xffffff)))
            .into_any_element(),
        Some(RadarAgentAvatar::OpenAi) => div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded(px(5.))
            .bg(look.chip)
            .flex()
            .items_center()
            .justify_center()
            .child(openai_glyph(look.chip_ink))
            .into_any_element(),
        Some(RadarAgentAvatar::Grok) => div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded(px(5.))
            .bg(hex(0x18181b))
            .flex()
            .items_center()
            .justify_center()
            .child(grok_glyph(hex(0xffffff)))
            .into_any_element(),
        Some(RadarAgentAvatar::Gemini) => div()
            .flex_none()
            .size(AVATAR_SIZE)
            .rounded(px(5.))
            .bg(hex(0x4285f4))
            .flex()
            .items_center()
            .justify_center()
            .child(gemini_glyph(hex(0xffffff)))
            .into_any_element(),
    }
}

fn radar_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 16.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let sw = px(1.4 * s);

            // Outer circle r=6.2
            let mut outer = PathBuilder::stroke(sw);
            let r_out = point(px(6.2 * s), px(6.2 * s));
            outer.move_to(pt(14.2, 8.));
            outer.arc_to(r_out, px(0.), false, true, pt(8., 14.2));
            outer.arc_to(r_out, px(0.), false, true, pt(1.8, 8.));
            outer.arc_to(r_out, px(0.), false, true, pt(8., 1.8));
            outer.arc_to(r_out, px(0.), false, true, pt(14.2, 8.));
            outer.close();
            if let Ok(p) = outer.build() {
                window.paint_path(p, color.opacity(0.45));
            }

            // Inner circle r=3.3
            let mut inner = PathBuilder::stroke(sw);
            let r_in = point(px(3.3 * s), px(3.3 * s));
            inner.move_to(pt(11.3, 8.));
            inner.arc_to(r_in, px(0.), false, true, pt(8., 11.3));
            inner.arc_to(r_in, px(0.), false, true, pt(4.7, 8.));
            inner.arc_to(r_in, px(0.), false, true, pt(8., 4.7));
            inner.arc_to(r_in, px(0.), false, true, pt(11.3, 8.));
            inner.close();
            if let Ok(p) = inner.build() {
                window.paint_path(p, color.opacity(0.7));
            }

            // Sweep needle + center dot
            let mut needle = PathBuilder::stroke(px(1.5 * s));
            needle.move_to(pt(8., 8.));
            needle.line_to(pt(12.4, 3.6));
            if let Ok(p) = needle.build() {
                window.paint_path(p, color);
            }
            paint_circle(pt(8., 8.), px(1.3 * s), color, window);
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn check_glyph(size: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::stroke(px(1.6 * s));
            pb.move_to(pt(2.4, 6.2));
            pb.line_to(pt(4.8, 8.6));
            pb.line_to(pt(9.6, 3.6));
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(size)
    .into_any_element()
}

fn claude_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let c = b.center();
            let sw = px(1.4 * s);
            for i in 0..4 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dx = angle.cos() * 4.2 * s;
                let dy = angle.sin() * 4.2 * s;
                let mut pb = PathBuilder::stroke(sw);
                pb.move_to(Point::new(c.x - px(dx), c.y - px(dy)));
                pb.line_to(Point::new(c.x + px(dx), c.y + px(dy)));
                if let Ok(p) = pb.build() {
                    window.paint_path(p, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn openai_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let c = b.center();
            let mut pb = PathBuilder::stroke(px(1.25 * s));
            let r = 3.8 * s;
            for i in 0..=6 {
                let a = (i as f32) * std::f32::consts::TAU / 6.0 - std::f32::consts::FRAC_PI_6;
                let p = Point::new(c.x + px(a.cos() * r), c.y + px(a.sin() * r));
                if i == 0 {
                    pb.move_to(p);
                } else {
                    pb.line_to(p);
                }
            }
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
            paint_circle(c, px(1.4 * s), color, window);
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn grok_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut ring = PathBuilder::stroke(px(1.3 * s));
            let r = point(px(3.6 * s), px(3.6 * s));
            ring.move_to(pt(9.6, 6.));
            ring.arc_to(r, px(0.), false, true, pt(6., 9.6));
            ring.arc_to(r, px(0.), false, true, pt(2.4, 6.));
            ring.arc_to(r, px(0.), false, true, pt(6., 2.4));
            if let Ok(p) = ring.build() {
                window.paint_path(p, color);
            }
            let mut slash = PathBuilder::stroke(px(1.4 * s));
            slash.move_to(pt(3.5, 9.2));
            slash.line_to(pt(9.2, 2.8));
            if let Ok(p) = slash.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn gemini_glyph(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 12.;
            let pt = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::fill();
            pb.move_to(pt(6., 1.5));
            pb.line_to(pt(7.2, 4.8));
            pb.line_to(pt(10.5, 6.));
            pb.line_to(pt(7.2, 7.2));
            pb.line_to(pt(6., 10.5));
            pb.line_to(pt(4.8, 7.2));
            pb.line_to(pt(1.5, 6.));
            pb.line_to(pt(4.8, 4.8));
            pb.close();
            if let Ok(p) = pb.build() {
                window.paint_path(p, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}
