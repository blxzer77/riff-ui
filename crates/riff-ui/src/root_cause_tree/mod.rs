//! riff-uiux `RootCauseTree`: interactive fault tree with a top failure node,
//! branching hypotheses, `OR` / `AND` gate badges, orthogonal rounded elbow
//! rails with confirmed blue path highlighting, and an Evidence panel below.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, TextRun, Window, canvas, div, font, point, prelude::FluentBuilder as _,
    px, svg,
};

use crate::paint::{paint_circle, tracked_text_el};
use crate::theme::RiffTheme;
use style::{
    BEND_R, CARD_H, DEFAULT_WIDTH, H_GAP, IDEAL_HYP_W, LEVEL_PITCH, Look, MAX_HYP_W, MAX_ROOT_W,
    MIN_HYP_W, MIN_ROOT_W, V_GAP,
};

const SPIN_PERIOD_MS: f32 = 900.;

pub type ActionHandler =
    Rc<dyn Fn(&RootCauseNode, RootCauseAction, &mut Window, &mut App) + 'static>;
pub type SelectHandler = Rc<dyn Fn(&RootCauseNode, &mut Window, &mut App) + 'static>;

/// Investigation status of a hypothesis node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HypothesisStatus {
    #[default]
    Open,
    Checking,
    RuledOut,
    Confirmed,
}

impl HypothesisStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Not checked",
            Self::Checking => "Checking",
            Self::RuledOut => "Ruled out",
            Self::Confirmed => "Confirmed",
        }
    }
}

/// Logic gate combining a parent node's child hypotheses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GateKind {
    #[default]
    Or,
    And,
}

impl GateKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Or => "OR",
            Self::And => "AND",
        }
    }
}

/// Quick action triggered from the Evidence panel on a confirmed leaf root cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootCauseAction {
    Retry,
    Fix,
}

/// Code, diff, trace, or log snippet displayed inside the Evidence panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceBlock {
    pub kind: SharedString,
    pub source: Option<SharedString>,
    pub body: SharedString,
}

impl EvidenceBlock {
    pub fn new(kind: impl Into<SharedString>, body: impl Into<SharedString>) -> Self {
        Self {
            kind: kind.into(),
            source: None,
            body: body.into(),
        }
    }

    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        let s = source.into();
        self.source = (!s.is_empty()).then_some(s);
        self
    }
}

/// A node in [`RootCauseTree`]: either the top failure root or a hypothesis branch/leaf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootCauseNode {
    pub id: SharedString,
    pub title: SharedString,
    pub detail: Option<SharedString>,
    pub status: HypothesisStatus,
    pub gate: GateKind,
    pub icon: Option<SharedString>,
    pub files: Vec<SharedString>,
    pub verdict: Option<SharedString>,
    pub evidence: Option<EvidenceBlock>,
    pub at_secs: Option<u64>,
    pub children: Vec<RootCauseNode>,
}

impl RootCauseNode {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            status: HypothesisStatus::Open,
            gate: GateKind::Or,
            icon: None,
            files: Vec::new(),
            verdict: None,
            evidence: None,
            at_secs: None,
            children: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        let d = detail.into();
        self.detail = (!d.is_empty()).then_some(d);
        self
    }

    pub fn status(mut self, status: HypothesisStatus) -> Self {
        self.status = status;
        self
    }

    pub fn gate(mut self, gate: GateKind) -> Self {
        self.gate = gate;
        self
    }

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        let n = name.into();
        self.icon = (!n.is_empty()).then_some(n);
        self
    }

    pub fn files(mut self, files: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.files = files.into_iter().map(Into::into).collect();
        self
    }

    pub fn verdict(mut self, verdict: impl Into<SharedString>) -> Self {
        let v = verdict.into();
        self.verdict = (!v.is_empty()).then_some(v);
        self
    }

    pub fn evidence(mut self, evidence: EvidenceBlock) -> Self {
        self.evidence = Some(evidence);
        self
    }

    pub fn at_secs(mut self, secs: u64) -> Self {
        self.at_secs = Some(secs);
        self
    }

    pub fn children(mut self, children: impl IntoIterator<Item = RootCauseNode>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// Deterministic overrides for stories and visual snapshots.
#[derive(Clone, Debug, Default)]
pub struct RootCauseTreePin {
    pub selected_id: Option<SharedString>,
    pub freeze: Option<Duration>,
}

/// Formats elapsed seconds as `m:ss` (e.g. `169` -> `"2:49"`).
pub fn format_time(secs: u64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

fn file_basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Flattened node metadata used for tree layout, connector painting, and active selection.
#[derive(Clone, Debug)]
struct FlatNode {
    index: usize,
    parent: Option<usize>,
    depth: usize,
    node: RootCauseNode,
    children: Vec<usize>,
    is_root_cause: bool,
    on_path: bool,
}

#[derive(Clone, Debug)]
struct PositionedNode {
    x: f32,
    y: f32,
    w: f32,
    cx: f32,
}

#[derive(Clone, Debug)]
struct GateBadge {
    cx: f32,
    cy: f32,
    gate: GateKind,
    lit: bool,
}

#[derive(Clone, Debug)]
struct TreeLayout {
    flat: Vec<FlatNode>,
    positioned: Vec<PositionedNode>,
    gates: Vec<GateBadge>,
    total_height: f32,
    narrow: bool,
    x_offset: f32,
}

fn flatten_tree(root: &RootCauseNode) -> Vec<FlatNode> {
    fn walk(
        node: &RootCauseNode,
        parent: Option<usize>,
        depth: usize,
        out: &mut Vec<FlatNode>,
    ) -> usize {
        let idx = out.len();
        out.push(FlatNode {
            index: idx,
            parent,
            depth,
            node: node.clone(),
            children: Vec::new(),
            is_root_cause: false,
            on_path: false,
        });
        let mut child_indices = Vec::with_capacity(node.children.len());
        for child in &node.children {
            let ci = walk(child, Some(idx), depth + 1, out);
            child_indices.push(ci);
        }
        out[idx].children = child_indices;
        idx
    }

    let mut flat = Vec::new();
    walk(root, None, 0, &mut flat);

    // Bottom-up pass: determine confirmed leaf root causes and confirmed path.
    for idx in (0..flat.len()).rev() {
        let any_child_on_path = flat[idx].children.iter().any(|&c| flat[c].on_path);
        if flat[idx].depth == 0 {
            flat[idx].on_path = any_child_on_path;
        } else {
            let confirmed = flat[idx].node.status == HypothesisStatus::Confirmed;
            flat[idx].is_root_cause = confirmed && !any_child_on_path;
            flat[idx].on_path = confirmed || any_child_on_path;
        }
    }

    flat
}

fn compute_layout(
    root: &RootCauseNode,
    title_widths: &HashMap<SharedString, f32>,
    avail_w: f32,
) -> TreeLayout {
    let flat = flatten_tree(root);
    let n = flat.len();

    let est_width = |idx: usize| -> f32 {
        let node = &flat[idx].node;
        let tw = title_widths
            .get(&node.id)
            .copied()
            .unwrap_or(node.title.len() as f32 * 7.2);
        let pad = if node.icon.is_some() { 47. } else { 22. };
        let raw = (tw + pad).ceil();
        if flat[idx].depth == 0 {
            raw.clamp(MIN_ROOT_W, MAX_ROOT_W)
        } else {
            raw.clamp(MIN_HYP_W, MAX_HYP_W)
        }
    };

    let root_w = est_width(0);
    let max_hyp = (1..n).map(est_width).fold(0.0_f32, f32::max);

    let mut leaf_counts = vec![0usize; n];
    for idx in (0..n).rev() {
        if flat[idx].children.is_empty() {
            leaf_counts[idx] = 1;
        } else {
            leaf_counts[idx] = flat[idx].children.iter().map(|&c| leaf_counts[c]).sum();
        }
    }
    let total_leaves = leaf_counts[0].max(1);

    let hyp_w = if max_hyp > 0.0 {
        if avail_w > 0.0 {
            let per_leaf = ((avail_w - H_GAP * (total_leaves.saturating_sub(1) as f32))
                / total_leaves as f32)
                .floor();
            per_leaf.min(max_hyp.max(IDEAL_HYP_W)).max(MIN_HYP_W)
        } else {
            max_hyp.max(IDEAL_HYP_W)
        }
    } else {
        IDEAL_HYP_W
    };

    let node_w = |idx: usize| if flat[idx].depth == 0 { root_w } else { hyp_w };

    // Bottom-up subtree widths.
    let mut sub_w = vec![0.0_f32; n];
    for idx in (0..n).rev() {
        let own = node_w(idx);
        if flat[idx].children.is_empty() {
            sub_w[idx] = own;
        } else {
            let children_span: f32 = flat[idx].children.iter().map(|&c| sub_w[c]).sum::<f32>()
                + H_GAP * (flat[idx].children.len().saturating_sub(1) as f32);
            sub_w[idx] = own.max(children_span);
        }
    }

    // Top-down placement.
    let mut positioned = vec![
        PositionedNode {
            x: 0.,
            y: 0.,
            w: 0.,
            cx: 0.,
        };
        n
    ];

    fn place(
        idx: usize,
        left: f32,
        flat: &[FlatNode],
        sub_w: &[f32],
        root_w: f32,
        hyp_w: f32,
        out: &mut [PositionedNode],
    ) {
        let w = if flat[idx].depth == 0 { root_w } else { hyp_w };
        let y = flat[idx].depth as f32 * LEVEL_PITCH;

        if flat[idx].children.is_empty() {
            let cx = left + sub_w[idx] * 0.5;
            out[idx] = PositionedNode {
                x: cx - w * 0.5,
                y,
                w,
                cx,
            };
        } else {
            let children_span: f32 = flat[idx].children.iter().map(|&c| sub_w[c]).sum::<f32>()
                + H_GAP * (flat[idx].children.len().saturating_sub(1) as f32);
            let mut cursor = left + (sub_w[idx] - children_span) * 0.5;
            for &c in &flat[idx].children {
                place(c, cursor, flat, sub_w, root_w, hyp_w, out);
                cursor += sub_w[c] + H_GAP;
            }
            let first_cx = out[flat[idx].children[0]].cx;
            let last_cx = out[*flat[idx].children.last().unwrap()].cx;
            let cx = (first_cx + last_cx) * 0.5;
            out[idx] = PositionedNode {
                x: cx - w * 0.5,
                y,
                w,
                cx,
            };
        }
    }

    place(0, 0., &flat, &sub_w, root_w, hyp_w, &mut positioned);

    let total_width = sub_w[0].max(root_w);
    let max_depth = flat.iter().map(|f| f.depth).max().unwrap_or(0);
    let total_height = max_depth as f32 * LEVEL_PITCH + CARD_H;
    let narrow = avail_w > 0.0 && avail_w < total_width;
    let x_offset = if !narrow && avail_w > total_width {
        ((avail_w - total_width) * 0.5).floor()
    } else {
        0.0
    };

    let mut gates = Vec::new();
    for f in &flat {
        if f.children.len() > 1 {
            let p = &positioned[f.index];
            let lit = f.children.iter().any(|&c| flat[c].on_path);
            gates.push(GateBadge {
                cx: x_offset + p.cx,
                cy: p.y + CARD_H + V_GAP * 0.31,
                gate: f.node.gate,
                lit,
            });
        }
    }

    TreeLayout {
        flat,
        positioned,
        gates,
        total_height,
        narrow,
        x_offset,
    }
}

fn default_active_index(flat: &[FlatNode]) -> usize {
    if let Some(checking) = flat
        .iter()
        .find(|f| f.depth > 0 && f.node.status == HypothesisStatus::Checking)
    {
        return checking.index;
    }
    if let Some(root_cause) = flat.iter().find(|f| f.is_root_cause) {
        return root_cause.index;
    }
    0
}

struct TreeState {
    selected_id: Option<SharedString>,
    started: Instant,
    root_width: Cell<Pixels>,
}

impl TreeState {
    fn new() -> Self {
        Self {
            selected_id: None,
            started: Instant::now(),
            root_width: Cell::new(DEFAULT_WIDTH),
        }
    }
}

/// Interactive fault tree and evidence inspector matching riff-uiux `RootCauseTree`.
#[derive(IntoElement)]
pub struct RootCauseTree {
    id: ElementId,
    title: SharedString,
    failure: RootCauseNode,
    selected_id: Option<SharedString>,
    width: Option<Pixels>,
    on_select: Option<SelectHandler>,
    on_action: Option<ActionHandler>,
    pin: Option<RootCauseTreePin>,
}

impl RootCauseTree {
    pub fn new(id: impl Into<ElementId>, failure: RootCauseNode) -> Self {
        Self {
            id: id.into(),
            title: "Root cause".into(),
            failure,
            selected_id: None,
            width: None,
            on_select: None,
            on_action: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn selected_id(mut self, id: impl Into<SharedString>) -> Self {
        self.selected_id = Some(id.into());
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&RootCauseNode, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn on_action(
        mut self,
        handler: impl Fn(&RootCauseNode, RootCauseAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: RootCauseTreePin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn measure_titles(
    root: &RootCauseNode,
    font_family: &SharedString,
    window: &mut Window,
) -> HashMap<SharedString, f32> {
    fn collect(
        node: &RootCauseNode,
        f: &gpui_kit::Font,
        window: &mut Window,
        out: &mut HashMap<SharedString, f32>,
    ) {
        let run = TextRun {
            len: node.title.len(),
            font: f.clone(),
            color: Hsla::black(),
            ..Default::default()
        };
        let shaped = window
            .text_system()
            .shape_line(node.title.clone(), px(13.), &[run], None);
        out.insert(node.id.clone(), f32::from(shaped.width));
        for child in &node.children {
            collect(child, f, window, out);
        }
    }

    let mut f = font(font_family.clone());
    f.weight = FontWeight::MEDIUM;
    let mut map = HashMap::new();
    collect(root, &f, window, &mut map);
    map
}

impl RenderOnce for RootCauseTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone().unwrap_or_default();
        let is_frozen = pin.freeze.is_some();

        let state: Entity<TreeState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                TreeState::new()
            });

        let (state_selected, started, measured_w) = {
            let snap = state.read(cx);
            (
                snap.selected_id.clone(),
                snap.started,
                self.width.unwrap_or_else(|| snap.root_width.get()),
            )
        };

        let title_widths = measure_titles(&self.failure, &theme.font_family, window);
        let layout = compute_layout(&self.failure, &title_widths, f32::from(measured_w));

        let total_hyps = layout.flat.iter().filter(|f| f.depth > 0).count();
        let ruled_out = layout
            .flat
            .iter()
            .filter(|f| f.depth > 0 && f.node.status == HypothesisStatus::RuledOut)
            .count();
        let investigating = layout
            .flat
            .iter()
            .any(|f| f.depth > 0 && f.node.status == HypothesisStatus::Checking);
        let any_direct_child_confirmed = layout.flat[0]
            .children
            .iter()
            .any(|&c| layout.flat[c].on_path);

        let anim_ms = pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if investigating && !is_frozen {
            window.request_animation_frame();
        }
        let spin_angle = if investigating && !is_frozen {
            ((anim_ms % SPIN_PERIOD_MS) / SPIN_PERIOD_MS) * TAU
        } else {
            0.
        };

        let explicit_id = pin
            .selected_id
            .clone()
            .or_else(|| self.selected_id.clone())
            .or(state_selected);

        let active_idx = explicit_id
            .as_ref()
            .and_then(|sid| layout.flat.iter().position(|f| &f.node.id == sid))
            .unwrap_or_else(|| default_active_index(&layout.flat));

        // Header bar
        let summary_text = if total_hyps == 0 {
            "No hypotheses yet".to_owned()
        } else if layout.narrow {
            format!("{ruled_out}/{total_hyps} ruled out")
        } else {
            let word = if total_hyps == 1 {
                "hypothesis"
            } else {
                "hypotheses"
            };
            format!("{total_hyps} {word} · {ruled_out} ruled out")
        };

        let header = div()
            .w_full()
            .px(px(2.))
            .pb(px(14.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon_tree_mark(look.muted))
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.strong)
                    .child(self.title.clone()),
            )
            .when(investigating, |d| {
                d.child(
                    div()
                        .ml_auto()
                        .h(px(22.))
                        .px(px(8.))
                        .rounded_full()
                        .bg(look.brand_bg)
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .child(icon_spinner(look.brand_fg, px(10.), spin_angle))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.brand_fg)
                                .whitespace_nowrap()
                                .child("Investigating"),
                        ),
                )
            })
            .child(
                div()
                    .when(!investigating, |d| d.ml_auto())
                    .when(!layout.narrow, |d| d.min_w(px(156.)))
                    .flex()
                    .justify_end()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .whitespace_nowrap()
                    .child(summary_text),
            );

        // Tree area (wide diagram vs narrow stacked list)
        let tree_el: AnyElement = if layout.narrow {
            let mut list = div().w_full().flex().flex_col().gap(px(8.));
            for f in &layout.flat {
                let indent = px((f.depth as f32) * 16.);
                let card = render_node_card(
                    &self.id,
                    f,
                    f.index == active_idx,
                    true,
                    any_direct_child_confirmed,
                    investigating,
                    spin_angle,
                    &look,
                    &theme.font_family,
                    state.clone(),
                    self.on_select.clone(),
                    window,
                );
                let row = div()
                    .relative()
                    .w_full()
                    .pl(indent)
                    .when(f.depth > 0, |d| {
                        let rail_col = if f.on_path { look.path } else { look.rail };
                        d.child(
                            div()
                                .absolute()
                                .left(px(((f.depth - 1) as f32) * 16. + 7.))
                                .top(px(-8.))
                                .bottom(px(16.))
                                .w(px(1.5))
                                .bg(rail_col),
                        )
                    })
                    .child(card);
                list = list.child(row);
            }
            list.into_any_element()
        } else {
            let connectors_data: Vec<ConnectorSpec> = layout
                .flat
                .iter()
                .filter_map(|f| {
                    let parent_idx = f.parent?;
                    let child_pos = &layout.positioned[f.index];
                    let parent_pos = &layout.positioned[parent_idx];
                    Some(ConnectorSpec {
                        child_cx: layout.x_offset + child_pos.cx,
                        child_y: child_pos.y,
                        parent_cx: layout.x_offset + parent_pos.cx,
                        parent_bottom: parent_pos.y + CARD_H,
                        ruled_out: f.node.status == HypothesisStatus::RuledOut,
                        lit: f.on_path,
                    })
                })
                .collect();

            let rail_color = look.rail;
            let path_color = look.path;

            let connectors_canvas = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window, _| {
                    // 1. Ruled-out dashed lines
                    for c in connectors_data.iter().filter(|c| c.ruled_out && !c.lit) {
                        paint_connector(bounds.origin, c, rail_color, true, 1.5, window);
                    }
                    // 2. Normal solid lines
                    for c in connectors_data.iter().filter(|c| !c.ruled_out && !c.lit) {
                        paint_connector(bounds.origin, c, rail_color, false, 1.5, window);
                    }
                    // 3. Confirmed lit path lines on top
                    for c in connectors_data.iter().filter(|c| c.lit) {
                        paint_connector(bounds.origin, c, path_color, false, 1.75, window);
                    }
                },
            )
            .size_full();

            let mut canvas_box = div()
                .relative()
                .w_full()
                .h(px(layout.total_height))
                .child(div().absolute().inset_0().child(connectors_canvas));

            // Gate pills
            for g in &layout.gates {
                let pill_w = if g.gate == GateKind::And { 32. } else { 26. };
                let gate_color = if g.lit { look.brand_fg } else { look.muted };
                let badge = div()
                    .absolute()
                    .left(px(g.cx - pill_w * 0.5))
                    .top(px(g.cy - 8.))
                    .w(px(pill_w))
                    .h(px(16.))
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(tracked_text_el(
                        g.gate.label(),
                        theme.font_family.clone(),
                        px(9.5),
                        px(12.),
                        FontWeight::SEMIBOLD,
                        px(0.5),
                        gate_color,
                        window,
                    ));
                canvas_box = canvas_box.child(badge);
            }

            // Positioned node cards
            for f in &layout.flat {
                let pos = &layout.positioned[f.index];
                let card = render_node_card(
                    &self.id,
                    f,
                    f.index == active_idx,
                    false,
                    any_direct_child_confirmed,
                    investigating,
                    spin_angle,
                    &look,
                    &theme.font_family,
                    state.clone(),
                    self.on_select.clone(),
                    window,
                );
                canvas_box = canvas_box.child(
                    div()
                        .absolute()
                        .left(px(layout.x_offset + pos.x))
                        .top(px(pos.y))
                        .w(px(pos.w))
                        .h(px(CARD_H))
                        .child(card),
                );
            }

            canvas_box.into_any_element()
        };

        // Evidence panel below
        let active = &layout.flat[active_idx];
        let panel_el = render_evidence_panel(
            &self.id,
            active,
            total_hyps,
            spin_angle,
            &look,
            &theme,
            self.on_action.clone(),
        );

        let st_measure = state;
        let measure_overlay = canvas(
            move |b, _, cx| {
                if b.size.width > px(0.) {
                    st_measure.update(cx, |s, _| s.root_width.set(b.size.width));
                }
            },
            |_, _, _, _| {},
        )
        .size_full();

        let mut root = div()
            .id(self.id)
            .relative()
            .w_full()
            .flex()
            .flex_col()
            .font_family(theme.font_family)
            .text_color(look.strong);

        if let Some(w) = self.width {
            root = root.w(w);
        }

        root.child(div().absolute().inset_0().child(measure_overlay))
            .child(header)
            .child(tree_el)
            .child(panel_el)
    }
}

#[allow(clippy::too_many_arguments)]
fn render_node_card(
    root_id: &ElementId,
    flat: &FlatNode,
    selected: bool,
    narrow: bool,
    any_direct_child_confirmed: bool,
    investigating: bool,
    spin_angle: f32,
    look: &Look,
    font_family: &SharedString,
    state: Entity<TreeState>,
    on_select: Option<SelectHandler>,
    window: &mut Window,
) -> AnyElement {
    let node = &flat.node;
    let is_root = flat.depth == 0;
    let is_ruled_out = !is_root && node.status == HypothesisStatus::RuledOut;

    let icon_tile = node.icon.as_ref().map(|icon_name| {
        let icon_path = SharedString::from(format!("icons/{icon_name}.svg"));
        div()
            .flex_none()
            .size(px(18.))
            .rounded(px(5.))
            .bg(look.fill)
            .flex()
            .items_center()
            .justify_center()
            .when(is_ruled_out, |d| d.opacity(0.55))
            .child(
                svg()
                    .path(icon_path)
                    .size(px(11.))
                    .text_color(if is_ruled_out { look.muted } else { look.text }),
            )
    });

    let narrow_gate = (narrow && flat.children.len() > 1).then(|| {
        let lit = flat.on_path;
        div()
            .flex_none()
            .h(px(16.))
            .px(px(5.))
            .rounded(px(4.))
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .flex()
            .items_center()
            .justify_center()
            .child(tracked_text_el(
                node.gate.label(),
                font_family.clone(),
                px(9.5),
                px(12.),
                FontWeight::SEMIBOLD,
                px(0.5),
                if lit { look.brand_fg } else { look.muted },
                window,
            ))
    });

    let top_row = div()
        .w_full()
        .h(px(18.))
        .flex()
        .items_center()
        .gap(px(7.))
        .when_some(icon_tile, |d, ic| d.child(ic))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if is_ruled_out {
                    look.muted
                } else {
                    look.strong
                })
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(node.title.clone()),
        )
        .when_some(narrow_gate, |d, g| d.child(g));

    let files_row = div()
        .w_full()
        .mt(px(4.))
        .h(px(18.))
        .flex()
        .items_center()
        .gap(px(4.))
        .when(!node.files.is_empty(), |d| {
            let first = file_basename(node.files[0].as_ref()).to_owned();
            let extra = node.files.len().saturating_sub(1);
            d.child(
                div()
                    .min_w_0()
                    .max_w_full()
                    .h(px(18.))
                    .px(px(5.))
                    .rounded(px(5.))
                    .bg(look.fill)
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(icon_file(look.muted))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(11.))
                            .line_height(px(14.))
                            .text_color(if is_ruled_out { look.muted } else { look.text })
                            .child(first),
                    ),
            )
            .when(extra > 0, |d| {
                d.child(
                    div()
                        .flex_none()
                        .h(px(18.))
                        .px(px(5.))
                        .rounded(px(5.))
                        .bg(look.fill)
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(look.muted)
                        .child(format!("+{extra}")),
                )
            })
        });

    let inner = div()
        .w_full()
        .py(px(7.))
        .px(px(8.))
        .rounded(px(9.))
        .when(!is_ruled_out, |d| {
            d.bg(look.card).shadow(look.card_shadow.clone())
        })
        .flex()
        .flex_col()
        .child(top_row)
        .child(files_row);

    // Bottom meta strip
    let glyph = if is_root {
        icon_warn_triangle(look.danger_fg)
    } else {
        status_glyph(node.status, flat.is_root_cause, spin_angle, look)
    };

    let meta_strip = if is_root {
        let right_badge: Option<AnyElement> = if any_direct_child_confirmed {
            Some(
                div()
                    .flex_none()
                    .ml_auto()
                    .h(px(16.))
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(look.brand_bg)
                    .flex()
                    .items_center()
                    .text_size(px(10.5))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.brand_fg)
                    .whitespace_nowrap()
                    .child("Cause found")
                    .into_any_element(),
            )
        } else if investigating {
            Some(
                div()
                    .flex_none()
                    .ml_auto()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.brand_fg)
                    .whitespace_nowrap()
                    .child("Investigating")
                    .into_any_element(),
            )
        } else {
            None
        };

        div()
            .w_full()
            .h(px(22.))
            .pt(px(3.))
            .pr(px(6.))
            .pl(px(7.))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(glyph)
            .child(
                div()
                    .flex_none()
                    .h(px(16.))
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(look.danger_bg)
                    .flex()
                    .items_center()
                    .text_size(px(10.5))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.danger_fg)
                    .whitespace_nowrap()
                    .child("Failed"),
            )
            .when_some(node.detail.clone(), |d, detail| {
                d.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(look.muted)
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(detail),
                )
            })
            .when_some(right_badge, |d, badge| d.child(badge))
    } else if flat.is_root_cause {
        div()
            .w_full()
            .h(px(22.))
            .pt(px(3.))
            .pr(px(6.))
            .pl(px(7.))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(glyph)
            .child(
                div()
                    .flex_none()
                    .h(px(16.))
                    .px(px(5.))
                    .rounded(px(4.))
                    .bg(look.danger_bg)
                    .flex()
                    .items_center()
                    .text_size(px(10.5))
                    .line_height(px(14.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.danger_fg)
                    .whitespace_nowrap()
                    .child("Root cause"),
            )
            .when_some(node.at_secs, |d, secs| {
                d.child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(format!("· {}", format_time(secs))),
                )
            })
    } else {
        let status_col = match node.status {
            HypothesisStatus::Checking | HypothesisStatus::Confirmed => look.brand_fg,
            HypothesisStatus::Open | HypothesisStatus::RuledOut => look.muted,
        };
        let mut status_str = node.status.label().to_owned();
        if let Some(secs) = node.at_secs {
            status_str.push_str(&format!(" · {}", format_time(secs)));
        }
        div()
            .w_full()
            .h(px(22.))
            .pt(px(3.))
            .pr(px(6.))
            .pl(px(7.))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(glyph)
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(status_col)
                    .child(status_str),
            )
    };

    let node_clone = node.clone();
    let node_id_click = node.id.clone();
    let border_col = if selected {
        if flat.on_path {
            look.path
        } else {
            look.strong.opacity(0.32)
        }
    } else {
        Hsla::transparent_black()
    };

    div()
        .id(ElementId::from((
            root_id.clone(),
            format!("node-{}", node.id),
        )))
        .role(Role::Button)
        .aria_label(node.title.clone())
        .test_support()
        .w_full()
        .when(!narrow, |d| d.h(px(CARD_H)))
        .p(px(3.))
        .rounded(px(12.))
        .bg(look.tray)
        .border_1()
        .border_color(border_col)
        .cursor(CursorStyle::PointingHand)
        .flex()
        .flex_col()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            state.update(cx, |s, cx| {
                s.selected_id = Some(node_id_click.clone());
                cx.notify();
            });
            if let Some(cb) = &on_select {
                cb(&node_clone, window, cx);
            }
        })
        .child(inner)
        .child(meta_strip)
        .into_any_element()
}

fn render_evidence_panel(
    root_id: &ElementId,
    active: &FlatNode,
    total_hyps: usize,
    spin_angle: f32,
    look: &Look,
    theme: &RiffTheme,
    on_action: Option<ActionHandler>,
) -> AnyElement {
    let node = &active.node;
    let is_root = active.depth == 0;

    let head_lead: AnyElement = if let Some(icon_name) = &node.icon {
        let icon_path = SharedString::from(format!("icons/{icon_name}.svg"));
        div()
            .flex_none()
            .size(px(18.))
            .rounded(px(5.))
            .bg(look.fill)
            .flex()
            .items_center()
            .justify_center()
            .child(svg().path(icon_path).size(px(11.)).text_color(look.text))
            .into_any_element()
    } else if is_root {
        icon_warn_triangle(look.danger_fg)
    } else {
        status_glyph(node.status, active.is_root_cause, spin_angle, look)
    };

    let right_meta: Option<AnyElement> = if is_root {
        None
    } else if active.is_root_cause {
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .h(px(18.))
                        .px(px(6.))
                        .rounded(px(5.))
                        .bg(look.danger_bg)
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.danger_fg)
                        .whitespace_nowrap()
                        .child("Root cause"),
                )
                .when_some(node.at_secs, |d, secs| {
                    d.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(format!("· {}", format_time(secs))),
                    )
                })
                .into_any_element(),
        )
    } else {
        let mut label = node.status.label().to_owned();
        if let Some(secs) = node.at_secs {
            label.push_str(&format!(" · {}", format_time(secs)));
        }
        let col = match node.status {
            HypothesisStatus::Checking | HypothesisStatus::Confirmed => look.brand_fg,
            HypothesisStatus::Open | HypothesisStatus::RuledOut => look.muted,
        };
        Some(
            div()
                .flex_none()
                .text_size(px(11.5))
                .line_height(px(16.))
                .text_color(col)
                .whitespace_nowrap()
                .child(label)
                .into_any_element(),
        )
    };

    let head = div()
        .w_full()
        .pt(px(6.))
        .px(px(8.))
        .pb(px(4.))
        .flex()
        .items_center()
        .gap(px(6.))
        .child(head_lead)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.strong)
                .child(node.title.clone()),
        )
        .when_some(right_meta, |d, m| d.child(m));

    let (verdict_text, is_fallback) = match &node.verdict {
        Some(v) => (v.to_string(), false),
        None => {
            let fallback = if is_root {
                if total_hyps == 0 {
                    "No hypotheses yet.".to_owned()
                } else if total_hyps == 1 {
                    "1 hypothesis to check.".to_owned()
                } else {
                    format!("{total_hyps} hypotheses to check.")
                }
            } else if node.status == HypothesisStatus::Checking {
                "Checking this now…".to_owned()
            } else {
                "Not checked yet.".to_owned()
            };
            (fallback, true)
        }
    };

    let files_list = (!node.files.is_empty()).then(|| {
        let mut row = div().w_full().flex().flex_wrap().gap(px(4.));
        for f in &node.files {
            row = row.child(
                div()
                    .h(px(20.))
                    .px(px(6.))
                    .rounded(px(5.))
                    .bg(look.fill)
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(icon_file(look.muted))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .line_height(px(16.))
                            .text_color(look.text)
                            .child(f.clone()),
                    ),
            );
        }
        row
    });

    let evidence_el = node.evidence.as_ref().map(|ev| {
        let kind_upper = ev.kind.to_uppercase();
        let mut pre = div()
            .w_full()
            .py(px(8.))
            .px(px(10.))
            .rounded(px(7.))
            .bg(look.well)
            .border_1()
            .border_color(look.line)
            .max_h(px(112.))
            .overflow_hidden()
            .font_family(theme.font_mono.clone())
            .text_size(px(11.5))
            .line_height(px(17.))
            .text_color(look.ink)
            .flex()
            .flex_col();

        for line in ev.body.lines() {
            pre = pre.child(
                div()
                    .whitespace_nowrap()
                    .child(if line.is_empty() { " " } else { line }.to_owned()),
            );
        }

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(5.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .line_height(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.muted)
                            .child(kind_upper),
                    )
                    .when_some(ev.source.clone(), |d, src| {
                        d.child(
                            div()
                                .text_size(px(10.5))
                                .line_height(px(14.))
                                .text_color(look.faint)
                                .child(src),
                        )
                    }),
            )
            .child(pre)
    });

    let inner_card = div()
        .w_full()
        .py(px(10.))
        .px(px(12.))
        .rounded(px(10.))
        .bg(look.card)
        .shadow(look.card_shadow.clone())
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(12.5))
                .line_height(px(18.))
                .text_color(if is_fallback { look.muted } else { look.text })
                .child(verdict_text),
        )
        .when_some(files_list, |d, f| d.child(f))
        .when_some(evidence_el, |d, ev| d.child(ev));

    let actions_el = (on_action.is_some() && active.is_root_cause).then(|| {
        let cb_retry = on_action.clone();
        let cb_fix = on_action;
        let node_retry = node.clone();
        let node_fix = node.clone();

        div()
            .w_full()
            .pt(px(2.))
            .px(px(4.))
            .pb(px(2.))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(6.))
            .child(
                div()
                    .id(ElementId::from((root_id.clone(), "retry-action")))
                    .role(Role::Button)
                    .aria_label("Retry from here")
                    .test_support()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.strong)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(cb) = &cb_retry {
                            cb(&node_retry, RootCauseAction::Retry, window, cx);
                        }
                    })
                    .child("Retry from here"),
            )
            .child(
                div()
                    .id(ElementId::from((root_id.clone(), "fix-action")))
                    .role(Role::Button)
                    .aria_label("Fix it")
                    .test_support()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .bg(look.solid)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(CursorStyle::PointingHand)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.on_solid)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(cb) = &cb_fix {
                            cb(&node_fix, RootCauseAction::Fix, window, cx);
                        }
                    })
                    .child("Fix it"),
            )
    });

    div()
        .w_full()
        .mt(px(18.))
        .rounded(px(14.))
        .bg(look.tray)
        .p(px(4.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(head)
        .child(inner_card)
        .when_some(actions_el, |d, a| d.child(a))
        .into_any_element()
}

struct ConnectorSpec {
    child_cx: f32,
    child_y: f32,
    parent_cx: f32,
    parent_bottom: f32,
    ruled_out: bool,
    lit: bool,
}

fn sample_connector_points(spec: &ConnectorSpec) -> Vec<(f32, f32)> {
    let x1 = spec.child_cx;
    let y1 = spec.child_y;
    let x2 = spec.parent_cx;
    let y2 = spec.parent_bottom;
    let mid_y = y2 + V_GAP * 0.62;

    if (x1 - x2).abs() < 0.5 {
        return vec![(x1, y1), (x2, y2)];
    }

    let dx = x2 - x1;
    let dir = dx.signum();
    let r = BEND_R
        .min(dx.abs() * 0.5)
        .min((y1 - mid_y).abs())
        .min((mid_y - y2).abs());

    let mut pts = Vec::with_capacity(20);
    pts.push((x1, y1));
    pts.push((x1, mid_y + r));

    // Corner 1: vertical up -> horizontal toward x2
    let c1x = x1 + dir * r;
    let c1y = mid_y + r;
    for step in 1..=6 {
        let t = (step as f32 / 6.) * FRAC_PI_2;
        let px_v = c1x - dir * r * t.cos();
        let py_v = c1y - r * t.sin();
        pts.push((px_v, py_v));
    }

    pts.push((x2 - dir * r, mid_y));

    // Corner 2: horizontal -> vertical up toward y2
    let c2x = x2 - dir * r;
    let c2y = mid_y - r;
    for step in 1..=6 {
        let t = (step as f32 / 6.) * FRAC_PI_2;
        let px_v = c2x + dir * r * t.sin();
        let py_v = c2y + r * t.cos();
        pts.push((px_v, py_v));
    }

    pts.push((x2, y2));
    pts
}

fn paint_connector(
    origin: Point<Pixels>,
    spec: &ConnectorSpec,
    color: Hsla,
    dashed: bool,
    stroke_w: f32,
    window: &mut Window,
) {
    let pts = sample_connector_points(spec);
    if pts.len() < 2 {
        return;
    }
    let to_pt = |(x, y): (f32, f32)| origin + point(px(x), px(y));

    if !dashed {
        let mut pb = PathBuilder::stroke(px(stroke_w));
        pb.move_to(to_pt(pts[0]));
        for &p in &pts[1..] {
            pb.line_to(to_pt(p));
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
        return;
    }

    // Dashed stroke matching SVG `stroke-dasharray="2 4"`.
    const DASH_LEN: f32 = 2.0;
    const GAP_LEN: f32 = 4.0;
    const PERIOD: f32 = DASH_LEN + GAP_LEN;

    let mut dist = 0.0_f32;
    for seg in pts.windows(2) {
        let (x0, y0) = seg[0];
        let (x1, y1) = seg[1];
        let seg_len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        if seg_len <= 1e-4 {
            continue;
        }
        let mut pos = 0.0_f32;
        while pos < seg_len {
            let phase = (dist + pos) % PERIOD;
            if phase < DASH_LEN {
                let run = (DASH_LEN - phase).min(seg_len - pos);
                let t0 = pos / seg_len;
                let t1 = (pos + run) / seg_len;
                let p0 = (x0 + (x1 - x0) * t0, y0 + (y1 - y0) * t0);
                let p1 = (x0 + (x1 - x0) * t1, y0 + (y1 - y0) * t1);
                let mut pb = PathBuilder::stroke(px(stroke_w));
                pb.move_to(to_pt(p0));
                pb.line_to(to_pt(p1));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
                pos += run;
            } else {
                let skip = (PERIOD - phase).min(seg_len - pos);
                pos += skip;
            }
        }
        dist += seg_len;
    }
}

fn p_grid(b: Bounds<Pixels>, grid: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / grid),
        b.origin.y + b.size.height * (y / grid),
    )
}

fn status_glyph(
    status: HypothesisStatus,
    is_root_cause: bool,
    spin_angle: f32,
    look: &Look,
) -> AnyElement {
    match status {
        HypothesisStatus::Checking => icon_spinner(look.brand_fg, px(10.), spin_angle),
        HypothesisStatus::RuledOut => icon_x_10(look.muted),
        HypothesisStatus::Confirmed => {
            let col = if is_root_cause {
                look.danger_fg
            } else {
                look.brand_fg
            };
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, (), window, _| {
                    paint_circle(b.center(), b.size.width * 0.36, col, window);
                },
            )
            .flex_none()
            .size(px(10.))
            .into_any_element()
        }
        HypothesisStatus::Open => {
            let col = look.faint;
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, (), window, _| {
                    let r = b.size.width * 0.36;
                    let c = b.center();
                    let radii = point(r, r);
                    let mut pb = PathBuilder::stroke(b.size.width * 0.14);
                    pb.move_to(point(c.x + r, c.y));
                    pb.arc_to(radii, px(0.), false, true, point(c.x, c.y + r));
                    pb.arc_to(radii, px(0.), false, true, point(c.x - r, c.y));
                    pb.arc_to(radii, px(0.), false, true, point(c.x, c.y - r));
                    pb.arc_to(radii, px(0.), false, true, point(c.x + r, c.y));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, col);
                    }
                },
            )
            .flex_none()
            .size(px(10.))
            .into_any_element()
        }
    }
}

fn icon_tree_mark(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 16., x, y);
            let sw = b.size.width * (1.4 / 16.0);
            paint_circle(p(8., 3.2), b.size.width * (1.7 / 16.0), color, window);
            paint_circle(p(4., 12.6), b.size.width * (1.5 / 16.0), color, window);
            paint_circle(p(12., 12.6), b.size.width * (1.5 / 16.0), color, window);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(p(8., 4.8));
            pb.line_to(p(8., 8.0));
            pb.move_to(p(4., 11.2));
            pb.line_to(p(4., 8.0));
            pb.line_to(p(12., 8.0));
            pb.line_to(p(12., 11.2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(16.))
    .into_any_element()
}

fn icon_spinner(color: Hsla, sz: Pixels, angle: f32) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let r = b.size.width * 0.38;
            let c = b.center();
            let sw = b.size.width * 0.16;
            let pt = |theta: f32| {
                let (s, cs) = theta.sin_cos();
                point(c.x + r * cs, c.y + r * s)
            };
            let start = -FRAC_PI_2 + angle;
            let radii = point(r, r);
            let mut pb = PathBuilder::stroke(sw);
            pb.move_to(pt(start));
            pb.arc_to(radii, px(0.), false, true, pt(start + FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 2. * FRAC_PI_2));
            pb.arc_to(radii, px(0.), false, true, pt(start + 3. * FRAC_PI_2));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(sz)
    .into_any_element()
}

fn icon_warn_triangle(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 10., x, y);
            let mut pb = PathBuilder::fill();
            pb.move_to(p(5.0, 1.2));
            pb.line_to(p(9.1, 8.6));
            pb.line_to(p(0.9, 8.6));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(10.))
    .into_any_element()
}

fn icon_x_10(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 10., x, y);
            let sw = b.size.width * (1.5 / 10.0);
            let mut a = PathBuilder::stroke(sw);
            a.move_to(p(2.4, 2.4));
            a.line_to(p(7.6, 7.6));
            if let Ok(path) = a.build() {
                window.paint_path(path, color);
            }
            let mut c = PathBuilder::stroke(sw);
            c.move_to(p(7.6, 2.4));
            c.line_to(p(2.4, 7.6));
            if let Ok(path) = c.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(10.))
    .into_any_element()
}

fn icon_file(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let p = |x: f32, y: f32| p_grid(b, 12., x, y);
            let sw = b.size.width * (1.2 / 12.0);
            let mut body = PathBuilder::stroke(sw);
            body.move_to(p(3.0, 1.8));
            body.line_to(p(7.0, 1.8));
            body.line_to(p(9.4, 4.2));
            body.line_to(p(9.4, 10.2));
            body.line_to(p(3.0, 10.2));
            body.close();
            if let Ok(path) = body.build() {
                window.paint_path(path, color);
            }
            let mut fold = PathBuilder::stroke(sw);
            fold.move_to(p(6.8, 1.9));
            fold.line_to(p(6.8, 4.4));
            fold.line_to(p(9.3, 4.4));
            if let Ok(path) = fold.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(11.))
    .into_any_element()
}
