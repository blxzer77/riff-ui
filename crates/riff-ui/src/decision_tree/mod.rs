//! riff-uiux `DecisionTree`: an agent stuck on a decision lays out its options
//! as a branching tree — root question card, shortcut-numbered option buttons
//! with optional "Agent's pick" recommendation, consequence leaf cards with
//! flagged "Agent's note" spans, orthogonal rounded elbow connectors, and an
//! optional `"Other…"` free-text branch.

mod style;
#[cfg(test)]
mod tests;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::input::{
    InputAccessibility, InputEditorStyle, InputEvent, Textarea, TextareaState,
};
use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, CursorStyle, Edges, ElementId, Entity, FocusHandle,
    FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    ParentElement as _, PathBuilder, Pixels, Point, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _, Window,
    canvas, deferred, div, font, point, prelude::FluentBuilder as _, px, relative,
};

use crate::paint::{paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{ELBOW_RADIUS, Look, NARROW_BP, OPT_COL_W, ROOT_COL_W, TREE_MAX_W};

/// Risk level pill shown in the root decision card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DecisionRisk {
    #[default]
    Low,
    Medium,
    High,
}

impl DecisionRisk {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    pub fn pill_label(self) -> Option<&'static str> {
        match self {
            Self::Low => None,
            Self::Medium => Some("Medium risk"),
            Self::High => Some("High risk"),
        }
    }
}

/// Highlighted span inside a consequence line carrying an `"Agent's note"` tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlaggedSpan {
    pub text: SharedString,
    pub note: SharedString,
    pub source: Option<SharedString>,
}

impl FlaggedSpan {
    pub fn new(text: impl Into<SharedString>, note: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            note: note.into(),
            source: None,
        }
    }

    pub fn source(mut self, source: impl Into<SharedString>) -> Self {
        let s = source.into();
        self.source = (!s.is_empty()).then_some(s);
        self
    }
}

/// One segment inside a [`DecisionEffect`] consequence line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EffectSegment {
    Text(SharedString),
    Flag(FlaggedSpan),
}

/// One consequence line inside a branch's leaf card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionEffect {
    pub segments: Vec<EffectSegment>,
}

impl DecisionEffect {
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self {
            segments: vec![EffectSegment::Text(text.into())],
        }
    }

    pub fn flagged(text: impl Into<SharedString>, note: impl Into<SharedString>) -> Self {
        Self {
            segments: vec![EffectSegment::Flag(FlaggedSpan::new(text, note))],
        }
    }

    pub fn flagged_with_source(
        text: impl Into<SharedString>,
        note: impl Into<SharedString>,
        source: impl Into<SharedString>,
    ) -> Self {
        Self {
            segments: vec![EffectSegment::Flag(
                FlaggedSpan::new(text, note).source(source),
            )],
        }
    }

    pub fn segments(segments: impl IntoIterator<Item = EffectSegment>) -> Self {
        Self {
            segments: segments.into_iter().collect(),
        }
    }
}

/// One option branch in a [`TreeDecision`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionBranch {
    pub id: SharedString,
    pub label: SharedString,
    pub pick: bool,
    pub effects: Vec<DecisionEffect>,
    pub outcome: Option<SharedString>,
}

impl DecisionBranch {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            pick: false,
            effects: Vec::new(),
            outcome: None,
        }
    }

    pub fn pick(mut self, pick: bool) -> Self {
        self.pick = pick;
        self
    }

    pub fn effects(mut self, effects: impl IntoIterator<Item = DecisionEffect>) -> Self {
        self.effects = effects.into_iter().collect();
        self
    }

    pub fn effect(mut self, effect: DecisionEffect) -> Self {
        self.effects.push(effect);
        self
    }

    pub fn outcome(mut self, outcome: impl Into<SharedString>) -> Self {
        let o = outcome.into();
        self.outcome = (!o.is_empty()).then_some(o);
        self
    }
}

/// One agent decision item rendered as a branching tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeDecision {
    pub id: SharedString,
    pub agent: SharedString,
    pub model: Option<SharedString>,
    pub risk: DecisionRisk,
    pub question: SharedString,
    pub context: Option<SharedString>,
    pub avatar_text: Option<SharedString>,
    pub options: Vec<DecisionBranch>,
}

impl TreeDecision {
    pub fn new(
        id: impl Into<SharedString>,
        agent: impl Into<SharedString>,
        question: impl Into<SharedString>,
        options: impl IntoIterator<Item = DecisionBranch>,
    ) -> Self {
        Self {
            id: id.into(),
            agent: agent.into(),
            model: None,
            risk: DecisionRisk::Low,
            question: question.into(),
            context: None,
            avatar_text: None,
            options: options.into_iter().collect(),
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        let m = model.into();
        self.model = (!m.is_empty()).then_some(m);
        self
    }

    pub fn risk(mut self, risk: DecisionRisk) -> Self {
        self.risk = risk;
        self
    }

    pub fn context(mut self, context: impl Into<SharedString>) -> Self {
        let c = context.into();
        self.context = (!c.is_empty()).then_some(c);
        self
    }

    pub fn avatar_text(mut self, text: impl Into<SharedString>) -> Self {
        let t = text.into();
        self.avatar_text = (!t.is_empty()).then_some(t);
        self
    }

    pub(crate) fn resolved_initial(&self) -> String {
        if let Some(custom) = &self.avatar_text {
            return custom.to_string();
        }
        self.agent
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "AI".to_owned())
    }
}

/// Result passed to [`DecisionTree::on_choose`] when a branch or `"Other…"` is submitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DecisionChoice {
    Option {
        decision_id: SharedString,
        option_id: SharedString,
        label: SharedString,
    },
    Other {
        decision_id: SharedString,
        text: SharedString,
    },
}

/// Deterministic pin overrides for stories and visual verification.
#[derive(Clone, Debug, Default)]
pub struct DecisionTreePin {
    pub hovered_branch: Option<usize>,
    pub active_flag: Option<usize>,
    pub other_open: bool,
    pub other_text: Option<String>,
    pub picked: Option<(usize, Option<String>)>,
    pub freeze: Option<Duration>,
}

type ChooseHandler = Arc<dyn Fn(DecisionChoice, &mut Window, &mut App)>;

#[derive(Clone, Debug)]
struct PickedEntry {
    branch_idx: usize,
    other_text: Option<SharedString>,
}

struct TreeState {
    index: usize,
    decided: HashMap<SharedString, PickedEntry>,
    hovered_branch: Option<usize>,
    active_flag: Option<usize>,
    other_open: bool,
    other_input: Entity<TextareaState>,
    pinned_text_synced: Option<String>,
    focus: FocusHandle,
    root_width: Cell<Pixels>,
    _sub: Subscription,
}

#[derive(Default)]
struct TreeGeometry {
    root: Option<Bounds<Pixels>>,
    options: HashMap<usize, Bounds<Pixels>>,
    leaves: HashMap<usize, Bounds<Pixels>>,
}

/// Built-in 3-decision queue for demos and tests.
pub fn default_decisions() -> Vec<TreeDecision> {
    vec![
        TreeDecision::new(
            "checkout-rollback",
            "Release agent",
            "Error rate on checkout-api spiked to 4.2% after v2.19.0. How should I recover?",
            [
                DecisionBranch::new("rollback", "Roll back to v2.18.3")
                    .pick(true)
                    .effect(DecisionEffect::text(
                        "Restores checkout-api to last green build in ~45s",
                    ))
                    .effect(DecisionEffect::flagged_with_source(
                        "Drops 12 in-flight draft carts",
                        "Carts created in the last 90 seconds use the v2.19 schema and will ask shoppers to refresh.",
                        "session-store",
                    )),
                DecisionBranch::new("patch", "Ship hotfix for null tax-id")
                    .effect(DecisionEffect::text(
                        "Keeps v2.19.0 billing changes live for EU accounts",
                    ))
                    .effect(DecisionEffect::text(
                        "Needs ~8m for CI build and canary verification",
                    )),
                DecisionBranch::new("pause", "Freeze deploys and page on-call")
                    .effect(DecisionEffect::text(
                        "Leaves checkout traffic split at 25% canary while team investigates",
                    )),
            ],
        )
        .model("claude-sonnet-4")
        .risk(DecisionRisk::High)
        .context("Canary region eu-west-1 · 184 failed checkouts in 6m"),
        TreeDecision::new(
            "invoice-retry",
            "Billing agent",
            "Stripe rejected 9 enterprise renewal charges after a gateway timeout. Retry now?",
            [
                DecisionBranch::new("retry-batch", "Retry with idempotency keys")
                    .pick(true)
                    .effect(DecisionEffect::text(
                        "Replays all 9 charges safely without duplicate billing",
                    ))
                    .effect(DecisionEffect::flagged_with_source(
                        "2 accounts have expiring cards",
                        "Northwind and Halcyon cards expire this week and may trigger dunning emails.",
                        "stripe-billing",
                    )),
                DecisionBranch::new("queue-morning", "Schedule for 09:00 UTC")
                    .effect(DecisionEffect::text(
                        "Holds retries until finance team is online",
                    )),
            ],
        )
        .model("gpt-5")
        .risk(DecisionRisk::Medium)
        .context("$14,280 total across 9 annual plans"),
        TreeDecision::new(
            "schema-cleanup",
            "Data agent",
            "Drop 3 unused staging warehouse tables older than 90 days?",
            [
                DecisionBranch::new("archive", "Archive to cold storage first")
                    .pick(true)
                    .effect(DecisionEffect::text(
                        "Exports Parquet snapshots before dropping staging tables",
                    )),
                DecisionBranch::new("drop-now", "Drop immediately")
                    .effect(DecisionEffect::text(
                        "Frees 420 GB right away with no cold snapshot",
                    )),
            ],
        )
        .model("claude-sonnet-4")
        .risk(DecisionRisk::Low)
        .context("Warehouse analytics_staging · zero queries in 94 days"),
    ]
}

/// Interactive branching decision tree for agent approvals.
#[derive(IntoElement)]
pub struct DecisionTree {
    id: ElementId,
    decisions: Vec<TreeDecision>,
    title: SharedString,
    allow_other: bool,
    width: Option<Pixels>,
    on_choose: Option<ChooseHandler>,
    pin: Option<DecisionTreePin>,
}

impl DecisionTree {
    pub fn new(
        id: impl Into<ElementId>,
        decisions: impl IntoIterator<Item = TreeDecision>,
    ) -> Self {
        Self {
            id: id.into(),
            decisions: decisions.into_iter().collect(),
            title: "Decisions".into(),
            allow_other: true,
            width: None,
            on_choose: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        let t = title.into();
        if !t.is_empty() {
            self.title = t;
        }
        self
    }

    pub fn allow_other(mut self, allow: bool) -> Self {
        self.allow_other = allow;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_choose(
        mut self,
        handler: impl Fn(DecisionChoice, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_choose = Some(Arc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: DecisionTreePin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn add_quad_bezier(pb: &mut PathBuilder, p0: (f32, f32), ctrl: (f32, f32), p1: (f32, f32)) {
    const STEPS: usize = 10;
    for step in 1..=STEPS {
        let t = step as f32 / STEPS as f32;
        let mt = 1.0 - t;
        let x = mt * mt * p0.0 + 2.0 * mt * t * ctrl.0 + t * t * p1.0;
        let y = mt * mt * p0.1 + 2.0 * mt * t * ctrl.1 + t * t * p1.1;
        pb.line_to(point(px(x), px(y)));
    }
}

pub(crate) fn add_wide_elbow(
    pb: &mut PathBuilder,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
) {
    let xm = x0 + (x1 - x0) * 0.5;
    let dy = y1 - y0;
    pb.move_to(point(px(x0), px(y0)));
    if dy.abs() < 1.0 {
        pb.line_to(point(px(x1), px(y1)));
        return;
    }
    let sgn = dy.signum();
    let r = radius
        .min((xm - x0).abs())
        .min((x1 - xm).abs())
        .min(dy.abs() * 0.5)
        .max(0.0);
    pb.line_to(point(px(xm - r), px(y0)));
    add_quad_bezier(pb, (xm - r, y0), (xm, y0), (xm, y0 + sgn * r));
    pb.line_to(point(px(xm), px(y1 - sgn * r)));
    add_quad_bezier(pb, (xm, y1 - sgn * r), (xm, y1), (xm + r, y1));
    pb.line_to(point(px(x1), px(y1)));
}

pub(crate) fn add_narrow_elbow(
    pb: &mut PathBuilder,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    radius: f32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    pb.move_to(point(px(x0), px(y0)));
    if dx.abs() < 1.0 || dy.abs() < 1.0 {
        pb.line_to(point(px(x1), px(y1)));
        return;
    }
    let sx = dx.signum();
    let sy = dy.signum();
    let r = radius.min(dx.abs()).min(dy.abs()).max(0.0);
    pb.line_to(point(px(x0), px(y1 - sy * r)));
    add_quad_bezier(pb, (x0, y1 - sy * r), (x0, y1), (x0 + sx * r, y1));
    pb.line_to(point(px(x1), px(y1)));
}

fn p16(b: Bounds<Pixels>, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / 16.0),
        b.origin.y + b.size.height * (y / 16.0),
    )
}

fn icon_tree_mark(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let sw = b.size.width * (1.4 / 16.0);
                    let mut top = PathBuilder::stroke(sw);
                    let sx = b.origin.x.as_f32();
                    let sy = b.origin.y.as_f32();
                    let w = b.size.width.as_f32();
                    let h = b.size.height.as_f32();
                    let px_x = |v: f32| sx + w * (v / 16.0);
                    let px_y = |v: f32| sy + h * (v / 16.0);

                    add_wide_elbow(
                        &mut top,
                        px_x(4.2),
                        px_y(8.0),
                        px_x(11.6),
                        px_y(4.5),
                        w * (2.0 / 16.0),
                    );
                    if let Ok(p) = top.build() {
                        window.paint_path(p, color);
                    }
                    let mut bot = PathBuilder::stroke(sw);
                    add_wide_elbow(
                        &mut bot,
                        px_x(4.2),
                        px_y(8.0),
                        px_x(11.6),
                        px_y(11.5),
                        w * (2.0 / 16.0),
                    );
                    if let Ok(p) = bot.build() {
                        window.paint_path(p, color);
                    }
                    let dot_r = b.size.width * (1.7 / 16.0);
                    paint_circle(p16(b, 3.0, 8.0), dot_r, color, window);
                    paint_circle(p16(b, 12.8, 4.5), dot_r, color, window);
                    paint_circle(p16(b, 12.8, 11.5), dot_r, color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check(color: Hsla, size_px: Pixels, stroke_px: f32) -> AnyElement {
    div()
        .flex_none()
        .w(size_px)
        .h(size_px)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 16.0),
                            b.origin.y + b.size.height * (y / 16.0),
                        )
                    };
                    let mut pb = PathBuilder::stroke(px(stroke_px));
                    pb.move_to(pt(3.5, 8.4));
                    pb.line_to(pt(6.6, 11.5));
                    pb.line_to(pt(12.6, 4.8));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn kbd_chip(label: impl Into<SharedString>, look: &Look, mini: bool) -> AnyElement {
    let h = if mini { px(17.) } else { px(18.) };
    let min_w = if mini { px(17.) } else { px(18.) };
    let sz = if mini { px(10.5) } else { px(11.) };
    div()
        .flex_none()
        .min_w(min_w)
        .h(h)
        .px(px(4.))
        .rounded(px(5.))
        .bg(look.fill)
        .border_1()
        .border_color(look.line)
        .flex()
        .items_center()
        .justify_center()
        .text_size(sz)
        .font_weight(FontWeight::MEDIUM)
        .line_height(h)
        .text_color(look.muted)
        .child(label.into())
        .into_any_element()
}

fn count_flagged_spans(decision: &TreeDecision) -> usize {
    decision
        .options
        .iter()
        .flat_map(|o| &o.effects)
        .flat_map(|e| &e.segments)
        .filter(|seg| matches!(seg, EffectSegment::Flag(_)))
        .count()
}

fn render_outcome_card(
    label: SharedString,
    detail: Option<SharedString>,
    look: &Look,
) -> AnyElement {
    div()
        .mt(px(8.))
        .w_full()
        .py(px(8.))
        .px(px(12.))
        .rounded(px(10.))
        .bg(look.ok_bg)
        .border_1()
        .border_color(look.ok_edge)
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .line_height(px(18.))
                .text_color(look.ok_fg)
                .child(icon_check(look.ok_fg, px(14.), 1.6))
                .child(label),
        )
        .when_some(detail, |d, text| {
            d.child(
                div()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(look.text)
                    .child(text),
            )
        })
        .into_any_element()
}

impl RenderOnce for DecisionTree {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_w = self.width.unwrap_or(px(0.));
        let look_init = look.clone();

        let state: Entity<TreeState> = window.use_keyed_state(
            ElementId::from((self.id.clone(), "state")),
            cx,
            |window, cx| {
                let other_input = cx.new(|cx| {
                    let mut ta = TextareaState::new(window, cx)
                        .soft_wrap(true)
                        .auto_grow(2, 5)
                        .placeholder("Tell the agent what to do instead…");
                    ta.set_editor_paddings(Edges {
                        top: px(6.),
                        right: px(8.),
                        bottom: px(6.),
                        left: px(8.),
                    });
                    ta.set_editor_style(InputEditorStyle {
                        foreground: look_init.ink,
                        muted_foreground: look_init.muted,
                        caret: look_init.ink,
                        selection: look_init.accent.opacity(0.22),
                        ..Default::default()
                    });
                    ta.set_accessibility(
                        InputAccessibility::new(Some(Role::TextInput))
                            .with_label(Some("Tell the agent what to do instead".into()))
                            .with_value_exposed(true),
                    );
                    ta
                });
                let sub = cx.subscribe(&other_input, |_: &mut TreeState, _, ev, cx| {
                    if matches!(ev, InputEvent::Change) {
                        cx.notify();
                    }
                });
                TreeState {
                    index: 0,
                    decided: HashMap::new(),
                    hovered_branch: None,
                    active_flag: None,
                    other_open: false,
                    other_input,
                    pinned_text_synced: None,
                    focus: cx.focus_handle().tab_stop(true),
                    root_width: Cell::new(init_w),
                    _sub: sub,
                }
            },
        );

        let pin = self.pin.clone();
        if let Some(pin_text) = pin.as_ref().and_then(|p| p.other_text.clone()) {
            let needs_sync = state.read(cx).pinned_text_synced.as_ref() != Some(&pin_text);
            if needs_sync {
                let inp = state.read(cx).other_input.clone();
                inp.update(cx, |ta, cx| ta.set_value(pin_text.clone(), window, cx));
                state.update(cx, |s, _| s.pinned_text_synced = Some(pin_text));
            }
        }

        let (
            cur_index,
            decided_map,
            st_hovered,
            st_active_flag,
            st_other_open,
            other_input,
            focus_handle,
            measured_w,
        ) = {
            let s = state.read(cx);
            (
                s.index,
                s.decided.clone(),
                s.hovered_branch,
                s.active_flag,
                s.other_open,
                s.other_input.clone(),
                s.focus.clone(),
                s.root_width.get(),
            )
        };

        other_input.update(cx, |ta, _| {
            ta.set_editor_style(InputEditorStyle {
                foreground: look.ink,
                muted_foreground: look.muted,
                caret: look.ink,
                selection: look.accent.opacity(0.22),
                ..Default::default()
            });
        });

        let eff_w = self.width.unwrap_or(measured_w);
        let narrow = eff_w > px(0.) && eff_w < NARROW_BP;

        let total = self.decisions.len();
        let active_idx = if total == 0 {
            0
        } else {
            cur_index.min(total - 1)
        };
        let active_decision = self.decisions.get(active_idx);

        let pin_picked = pin
            .as_ref()
            .and_then(|p| p.picked.as_ref())
            .map(|(idx, text)| PickedEntry {
                branch_idx: *idx,
                other_text: text.as_ref().map(|t| SharedString::from(t.clone())),
            });

        let decided_count = {
            let mut n = self
                .decisions
                .iter()
                .filter(|d| decided_map.contains_key(&d.id))
                .count();
            if pin_picked.is_some()
                && active_decision.is_some_and(|d| !decided_map.contains_key(&d.id))
            {
                n += 1;
            }
            n
        };
        let remaining = total.saturating_sub(decided_count);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Header (.ui-dct__head)
        let count_text = if total == 0 {
            None
        } else if decided_count == 0 {
            Some(format!("{remaining} waiting for you"))
        } else {
            Some(format!("{decided_count} of {total} decided"))
        };

        let mut head = div()
            .w_full()
            .pt(px(8.))
            .pr(px(14.))
            .pb(px(12.))
            .pl(px(12.))
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon_tree_mark(look.accent))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .text_color(look.strong)
                    .child(self.title.clone()),
            );

        if !narrow && let Some(cnt) = count_text {
            head = head.child(
                div()
                    .font(tnum_font.clone())
                    .text_size(px(12.5))
                    .line_height(px(18.))
                    .text_color(look.muted)
                    .child(cnt),
            );
        }

        if total > 1 {
            let dot_count = total.min(8);
            let mut dots = div().flex().items_center().gap(px(5.));
            for i in 0..dot_count {
                let is_cur = i == active_idx;
                let is_decided = self
                    .decisions
                    .get(i)
                    .is_some_and(|d| decided_map.contains_key(&d.id));
                let st_dot = state.clone();
                let dot_col = if is_cur {
                    look.strong
                } else if is_decided {
                    look.ok_fg
                } else {
                    look.line_strong
                };
                dots = dots.child(
                    div()
                        .id(ElementId::from((self.id.clone(), format!("dot-{i}"))))
                        .role(Role::Button)
                        .aria_label(format!("Decision {}", i + 1))
                        .test_support()
                        .w(if is_cur { px(14.) } else { px(5.) })
                        .h(px(5.))
                        .rounded_full()
                        .bg(dot_col)
                        .cursor(CursorStyle::PointingHand)
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            st_dot.update(cx, |s, cx| {
                                s.index = i;
                                s.hovered_branch = None;
                                s.active_flag = None;
                                s.other_open = false;
                                cx.notify();
                            });
                        }),
                );
            }

            let pager = div()
                .ml_auto()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(dots)
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child(format!("{} of {total}", active_idx + 1)),
                );
            head = head.child(pager);
        }

        // Body (.ui-dct__body)
        let body: AnyElement = if let Some(decision) = active_decision {
            let current_pick: Option<PickedEntry> = pin_picked
                .clone()
                .or_else(|| decided_map.get(&decision.id).cloned());
            let is_picked = current_pick.is_some();
            let picked_idx = current_pick.as_ref().map(|p| p.branch_idx);
            let hovered_branch = pin.as_ref().and_then(|p| p.hovered_branch).or(st_hovered);
            let active_flag = pin.as_ref().and_then(|p| p.active_flag).or(st_active_flag);
            let other_open =
                !is_picked && (pin.as_ref().is_some_and(|p| p.other_open) || st_other_open);
            let hot_branch = picked_idx.or(hovered_branch);

            let geo = Rc::new(RefCell::new(TreeGeometry::default()));

            // Pre-compute branch metadata for link painting
            let mut branch_picks: Vec<bool> = decision.options.iter().map(|o| o.pick).collect();
            if self.allow_other {
                branch_picks.push(false);
            }
            let total_branches = branch_picks.len();

            // Background SVG-style orthogonal elbow connector canvas
            let geo_paint = geo.clone();
            let look_links = look.clone();
            let links_canvas = canvas(
                |_, _, _| {},
                move |_, _, window: &mut Window, _| {
                    let g = geo_paint.borrow();
                    let Some(root_b) = g.root else {
                        return;
                    };
                    if root_b.size.width <= px(0.) || root_b.size.height <= px(0.) {
                        return;
                    }
                    let draw_branch = |i: usize, window: &mut Window| {
                        let Some(opt_b) = g.options.get(&i).copied() else {
                            return;
                        };
                        if opt_b.size.width <= px(0.) || opt_b.size.height <= px(0.) {
                            return;
                        }
                        let is_pick = branch_picks.get(i).copied().unwrap_or(false);
                        let is_hot = hot_branch == Some(i);
                        let is_dim = hot_branch.is_some() && !is_hot;

                        let stroke_w = if is_hot { px(1.5) } else { px(1.25) };
                        let base_col = if is_hot {
                            if is_pick {
                                look_links.link_pick_hot
                            } else {
                                look_links.link_hot
                            }
                        } else if is_pick {
                            look_links.link_pick
                        } else {
                            look_links.link
                        };
                        let col = if is_dim {
                            base_col.opacity(0.25)
                        } else {
                            base_col
                        };

                        let mut pb = PathBuilder::stroke(stroke_w);
                        if narrow {
                            add_narrow_elbow(
                                &mut pb,
                                root_b.left().as_f32() + 18.0,
                                root_b.bottom().as_f32(),
                                opt_b.left().as_f32(),
                                opt_b.center().y.as_f32(),
                                ELBOW_RADIUS,
                            );
                        } else {
                            add_wide_elbow(
                                &mut pb,
                                root_b.right().as_f32(),
                                root_b.center().y.as_f32(),
                                opt_b.left().as_f32(),
                                opt_b.center().y.as_f32(),
                                ELBOW_RADIUS,
                            );
                        }
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, col);
                        }

                        if let Some(leaf_b) = g.leaves.get(&i).copied()
                            && leaf_b.size.width > px(0.)
                            && leaf_b.size.height > px(0.)
                        {
                            let mut lpb = PathBuilder::stroke(stroke_w);
                            if narrow {
                                add_narrow_elbow(
                                    &mut lpb,
                                    opt_b.left().as_f32() + 16.0,
                                    opt_b.bottom().as_f32(),
                                    leaf_b.left().as_f32(),
                                    leaf_b.center().y.as_f32(),
                                    ELBOW_RADIUS,
                                );
                            } else {
                                add_wide_elbow(
                                    &mut lpb,
                                    opt_b.right().as_f32(),
                                    opt_b.center().y.as_f32(),
                                    leaf_b.left().as_f32(),
                                    leaf_b.center().y.as_f32(),
                                    ELBOW_RADIUS,
                                );
                            }
                            if let Ok(path) = lpb.build() {
                                window.paint_path(path, col);
                            }
                        }
                    };

                    // Paint inactive/dimmed links first, then hot link on top
                    for i in 0..total_branches {
                        if hot_branch != Some(i) {
                            draw_branch(i, window);
                        }
                    }
                    if let Some(hot_i) = hot_branch
                        && hot_i < total_branches
                    {
                        draw_branch(hot_i, window);
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full();

            // Root decision card (.ui-dct__root)
            let risk_pill = decision.risk.pill_label().map(|lbl| {
                let (bg, fg) = match decision.risk {
                    DecisionRisk::High => (look.high_bg, look.high_fg),
                    DecisionRisk::Medium => (look.mid_bg, look.mid_fg),
                    DecisionRisk::Low => (look.fill, look.muted),
                };
                div()
                    .flex_none()
                    .h(px(18.))
                    .px(px(6.))
                    .rounded_full()
                    .bg(bg)
                    .flex()
                    .items_center()
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(px(18.))
                    .text_color(fg)
                    .child(lbl)
            });

            let geo_root = geo.clone();
            let root_card = div()
                .relative()
                .when(!narrow, |d| d.w(ROOT_COL_W).flex_none())
                .when(narrow, |d| d.w_full())
                .pt(px(14.))
                .px(px(16.))
                .pb(px(15.))
                .rounded(px(10.))
                .bg(look.card)
                .border_1()
                .border_color(look.line_strong)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    canvas(
                        move |b, _, _| {
                            geo_root.borrow_mut().root = Some(b);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_none()
                                .w(px(28.))
                                .h(px(28.))
                                .rounded(px(7.))
                                .bg(look.fill)
                                .border_1()
                                .border_color(look.line)
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.strong)
                                .child(decision.resolved_initial()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .text_size(px(13.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .line_height(px(18.))
                                                .text_color(look.strong)
                                                .child(decision.agent.clone()),
                                        )
                                        .when_some(risk_pill, |d, pill| d.child(pill)),
                                )
                                .when_some(decision.model.clone(), |d, model| {
                                    d.child(
                                        div()
                                            .text_size(px(12.))
                                            .line_height(px(16.))
                                            .text_color(look.muted)
                                            .child(model),
                                    )
                                }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(20.))
                        .text_color(look.strong)
                        .child(decision.question.clone()),
                )
                .when_some(decision.context.clone(), |d, ctx| {
                    d.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(17.))
                            .text_color(look.muted)
                            .child(ctx),
                    )
                });

            // Branches (.ui-dct__branches)
            let mut branches_col = div()
                .when(!narrow, |d| d.flex_1().min_w_0())
                .when(narrow, |d| d.w_full().pl(px(34.)))
                .flex()
                .flex_col()
                .gap(px(14.));

            let mut running_flag_idx = 0usize;

            for (i, opt) in decision.options.iter().enumerate() {
                let is_row_picked = picked_idx == Some(i);
                let is_row_hot = hot_branch == Some(i);
                let is_row_dim = hot_branch.is_some() && !is_row_hot;

                let opt_border = if is_row_picked {
                    look.ok_edge
                } else if is_row_hot {
                    if opt.pick {
                        look.accent
                    } else {
                        look.line_strong
                    }
                } else if opt.pick {
                    look.link_pick
                } else {
                    look.line_strong
                };
                let opt_bg = if is_row_picked { look.ok_bg } else { look.card };

                let geo_opt = geo.clone();
                let st_hv = state.clone();
                let st_cl = state.clone();
                let on_choose = self.on_choose.clone();
                let dec_id = decision.id.clone();
                let opt_id = opt.id.clone();
                let opt_label = opt.label.clone();

                let opt_btn = div()
                    .id(ElementId::from((
                        self.id.clone(),
                        format!("opt-{}-{i}", decision.id),
                    )))
                    .role(Role::Button)
                    .aria_label(opt.label.clone())
                    .test_support()
                    .relative()
                    .when(!narrow, |d| d.w(OPT_COL_W).flex_none())
                    .when(narrow, |d| d.w_full())
                    .py(px(9.))
                    .px(px(12.))
                    .rounded(px(10.))
                    .bg(opt_bg)
                    .border_1()
                    .border_color(opt_border)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .items_start()
                    .gap(px(8.))
                    .when(!is_picked, |d| d.cursor(CursorStyle::PointingHand))
                    .on_hover(move |h, _, cx| {
                        st_hv.update(cx, |s, cx| {
                            let next = if *h {
                                Some(i)
                            } else if s.hovered_branch == Some(i) {
                                None
                            } else {
                                s.hovered_branch
                            };
                            if s.hovered_branch != next {
                                s.hovered_branch = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .when(!is_picked, |d| {
                        d.on_click(move |_, window, cx| {
                            st_cl.update(cx, |s, cx| {
                                s.decided.insert(
                                    dec_id.clone(),
                                    PickedEntry {
                                        branch_idx: i,
                                        other_text: None,
                                    },
                                );
                                s.hovered_branch = None;
                                s.active_flag = None;
                                s.other_open = false;
                                cx.notify();
                            });
                            if let Some(cb) = &on_choose {
                                cb(
                                    DecisionChoice::Option {
                                        decision_id: dec_id.clone(),
                                        option_id: opt_id.clone(),
                                        label: opt_label.clone(),
                                    },
                                    window,
                                    cx,
                                );
                            }
                        })
                    })
                    .child(
                        canvas(
                            move |b, _, _| {
                                geo_opt.borrow_mut().options.insert(i, b);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0()
                        .size_full(),
                    )
                    .child(
                        div()
                            .mt(px(1.))
                            .child(kbd_chip(format!("{}", i + 1), &look, false)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(18.))
                                    .text_color(look.strong)
                                    .child(opt.label.clone()),
                            )
                            .when(opt.pick, |d| {
                                d.child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::MEDIUM)
                                        .line_height(px(15.))
                                        .text_color(look.accent)
                                        .child("Agent's pick"),
                                )
                            }),
                    );

                // Leaf card (.ui-dct__leaf)
                let leaf_el: Option<AnyElement> = if !opt.effects.is_empty() {
                    let geo_leaf = geo.clone();
                    let mut leaf = div()
                        .relative()
                        .w_full()
                        .py(px(8.))
                        .px(px(12.))
                        .rounded(px(10.))
                        .bg(look.leaf_bg)
                        .border_1()
                        .border_color(look.line)
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(
                            canvas(
                                move |b, _, _| {
                                    geo_leaf.borrow_mut().leaves.insert(i, b);
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0()
                            .size_full(),
                        );

                    for eff in &opt.effects {
                        let has_flag = eff
                            .segments
                            .iter()
                            .any(|seg| matches!(seg, EffectSegment::Flag(_)));
                        if !has_flag {
                            let plain: String = eff
                                .segments
                                .iter()
                                .filter_map(|seg| match seg {
                                    EffectSegment::Text(t) => Some(t.as_ref()),
                                    EffectSegment::Flag(_) => None,
                                })
                                .collect();
                            leaf = leaf.child(
                                div()
                                    .w_full()
                                    .text_size(px(12.5))
                                    .line_height(px(18.))
                                    .text_color(look.text)
                                    .child(plain),
                            );
                        } else {
                            let mut line = div()
                                .w_full()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_x(px(4.))
                                .gap_y(px(2.))
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.text);

                            for seg in &eff.segments {
                                match seg {
                                    EffectSegment::Text(t) => {
                                        line = line.child(div().child(t.clone()));
                                    }
                                    EffectSegment::Flag(flag) => {
                                        let fidx = running_flag_idx;
                                        running_flag_idx += 1;
                                        let is_flag_open = active_flag == Some(fidx);
                                        let st_fh = state.clone();
                                        let st_fc = state.clone();

                                        let mut flag_wrap = div().relative().child(
                                            div()
                                                .id(ElementId::from((
                                                    self.id.clone(),
                                                    format!("flag-{}-{fidx}", decision.id),
                                                )))
                                                .role(Role::Button)
                                                .aria_label(flag.text.clone())
                                                .test_support()
                                                .px(px(4.))
                                                .py(px(1.))
                                                .rounded(px(4.))
                                                .bg(if is_flag_open {
                                                    look.flag_hot
                                                } else {
                                                    look.flag_bg
                                                })
                                                .border_b_1()
                                                .border_color(look.flag_edge)
                                                .text_color(look.flag_ink)
                                                .font_weight(FontWeight::MEDIUM)
                                                .cursor(CursorStyle::PointingHand)
                                                .on_hover(move |h, _, cx| {
                                                    st_fh.update(cx, |s, cx| {
                                                        if *h {
                                                            s.active_flag = Some(fidx);
                                                            s.hovered_branch = Some(i);
                                                        } else if s.active_flag == Some(fidx) {
                                                            s.active_flag = None;
                                                        }
                                                        cx.notify();
                                                    });
                                                })
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(move |_, _, cx| {
                                                    st_fc.update(cx, |s, cx| {
                                                        s.active_flag =
                                                            if s.active_flag == Some(fidx) {
                                                                None
                                                            } else {
                                                                Some(fidx)
                                                            };
                                                        cx.notify();
                                                    });
                                                })
                                                .child(flag.text.clone()),
                                        );

                                        if is_flag_open {
                                            let note_tip = div()
                                                .w(px(248.))
                                                .p(px(10.))
                                                .rounded(px(10.))
                                                .bg(look.card)
                                                .border_1()
                                                .border_color(look.line_strong)
                                                .shadow(look.popover_shadow.clone())
                                                .flex()
                                                .flex_col()
                                                .gap(px(4.))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.))
                                                        .child(
                                                            div()
                                                                .flex_none()
                                                                .w(px(6.))
                                                                .h(px(6.))
                                                                .rounded_full()
                                                                .bg(look.flag_edge),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(11.5))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(look.strong)
                                                                .child("Agent's note"),
                                                        )
                                                        .when_some(
                                                            flag.source.clone(),
                                                            |d, src| {
                                                                d.child(
                                                                    div()
                                                                        .ml_auto()
                                                                        .text_size(px(11.))
                                                                        .text_color(look.muted)
                                                                        .child(src),
                                                                )
                                                            },
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(12.))
                                                        .line_height(px(17.))
                                                        .text_color(look.text)
                                                        .child(flag.note.clone()),
                                                );

                                            flag_wrap = flag_wrap.child(
                                                deferred(
                                                    div()
                                                        .absolute()
                                                        .bottom(relative(1.0))
                                                        .left_0()
                                                        .mb(px(6.))
                                                        .child(note_tip),
                                                )
                                                .with_priority(3),
                                            );
                                        }

                                        line = line.child(flag_wrap);
                                    }
                                }
                            }
                            leaf = leaf.child(line);
                        }
                    }

                    Some(leaf.into_any_element())
                } else {
                    None
                };

                let outcome_el = is_row_picked.then(|| {
                    let lbl = opt
                        .outcome
                        .clone()
                        .unwrap_or_else(|| SharedString::from("Approved · running"));
                    render_outcome_card(lbl, None, &look)
                });

                let right_slot: Option<AnyElement> = if leaf_el.is_some() || outcome_el.is_some() {
                    Some(
                        div()
                            .when(!narrow, |d| d.flex_1().min_w_0())
                            .when(narrow, |d| d.ml(px(26.)))
                            .flex()
                            .flex_col()
                            .when_some(leaf_el, |d, el| d.child(el))
                            .when_some(outcome_el, |d, el| d.child(el))
                            .into_any_element(),
                    )
                } else {
                    None
                };

                let row = div()
                    .w_full()
                    .when(is_row_dim, |d| d.opacity(0.38))
                    .when(!narrow, |d| d.flex().flex_row().items_center().gap(px(32.)))
                    .when(narrow, |d| d.flex().flex_col().gap(px(8.)))
                    .child(opt_btn)
                    .when_some(right_slot, |d, slot| d.child(slot));

                branches_col = branches_col.child(row);
            }

            // Optional "Other…" branch
            if self.allow_other {
                let other_idx = decision.options.len();
                let is_other_picked = picked_idx == Some(other_idx);
                let is_other_hot = hot_branch == Some(other_idx) || other_open;
                let is_other_dim = hot_branch.is_some() && !is_other_hot;
                let geo_other = geo.clone();

                let other_opt_el: AnyElement = if other_open {
                    let st_cancel = state.clone();
                    let st_submit = state.clone();
                    let st_key = state.clone();
                    let inp_submit = other_input.clone();
                    let inp_key = other_input.clone();
                    let on_choose_btn = self.on_choose.clone();
                    let on_choose_key = self.on_choose.clone();
                    let dec_id_btn = decision.id.clone();
                    let dec_id_key = decision.id.clone();
                    let has_text = !other_input.read(cx).value().trim().is_empty();

                    div()
                        .relative()
                        .w_full()
                        .p(px(10.))
                        .rounded(px(10.))
                        .bg(look.card)
                        .border_1()
                        .border_color(look.focus)
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                            if ev.keystroke.key == "escape" {
                                cx.stop_propagation();
                                st_key.update(cx, |s, cx| {
                                    s.other_open = false;
                                    cx.notify();
                                });
                            } else if ev.keystroke.key == "enter" && !ev.keystroke.modifiers.shift {
                                let txt = inp_key.read(cx).value().trim().to_owned();
                                if !txt.is_empty() {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                    st_key.update(cx, |s, cx| {
                                        s.decided.insert(
                                            dec_id_key.clone(),
                                            PickedEntry {
                                                branch_idx: other_idx,
                                                other_text: Some(txt.clone().into()),
                                            },
                                        );
                                        s.other_open = false;
                                        s.hovered_branch = None;
                                        cx.notify();
                                    });
                                    if let Some(cb) = &on_choose_key {
                                        cb(
                                            DecisionChoice::Other {
                                                decision_id: dec_id_key.clone(),
                                                text: txt.into(),
                                            },
                                            window,
                                            cx,
                                        );
                                    }
                                }
                            }
                        })
                        .child(
                            canvas(
                                move |b, _, _| {
                                    geo_other.borrow_mut().options.insert(other_idx, b);
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0()
                            .size_full(),
                        )
                        .child(
                            div()
                                .w_full()
                                .min_h(px(48.))
                                .rounded(px(7.))
                                .bg(look.leaf_bg)
                                .border_1()
                                .border_color(look.line)
                                .font_family(theme.font_family.clone())
                                .text_size(px(12.5))
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(Textarea::new(&other_input)),
                        )
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.))
                                        .text_size(px(11.5))
                                        .text_color(look.muted)
                                        .child(kbd_chip("Enter", &look, true))
                                        .child("to send ·")
                                        .child(kbd_chip("Esc", &look, true)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .id(ElementId::from((
                                                    self.id.clone(),
                                                    "other-cancel",
                                                )))
                                                .role(Role::Button)
                                                .aria_label("Cancel")
                                                .test_support()
                                                .h(px(26.))
                                                .px(px(9.))
                                                .rounded(px(7.))
                                                .bg(look.fill)
                                                .flex()
                                                .items_center()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.text)
                                                .cursor(CursorStyle::PointingHand)
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(move |_, _, cx| {
                                                    st_cancel.update(cx, |s, cx| {
                                                        s.other_open = false;
                                                        cx.notify();
                                                    });
                                                })
                                                .child("Cancel"),
                                        )
                                        .child(
                                            div()
                                                .id(ElementId::from((
                                                    self.id.clone(),
                                                    "other-send",
                                                )))
                                                .role(Role::Button)
                                                .aria_label("Send")
                                                .test_support()
                                                .h(px(26.))
                                                .px(px(10.))
                                                .rounded(px(7.))
                                                .bg(if has_text { look.strong } else { look.fill })
                                                .flex()
                                                .items_center()
                                                .text_size(px(12.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if has_text {
                                                    look.card
                                                } else {
                                                    look.muted
                                                })
                                                .when(has_text, |d| {
                                                    d.cursor(CursorStyle::PointingHand)
                                                })
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation()
                                                })
                                                .on_click(move |_, window, cx| {
                                                    let txt = inp_submit
                                                        .read(cx)
                                                        .value()
                                                        .trim()
                                                        .to_owned();
                                                    if txt.is_empty() {
                                                        return;
                                                    }
                                                    st_submit.update(cx, |s, cx| {
                                                        s.decided.insert(
                                                            dec_id_btn.clone(),
                                                            PickedEntry {
                                                                branch_idx: other_idx,
                                                                other_text: Some(
                                                                    txt.clone().into(),
                                                                ),
                                                            },
                                                        );
                                                        s.other_open = false;
                                                        s.hovered_branch = None;
                                                        cx.notify();
                                                    });
                                                    if let Some(cb) = &on_choose_btn {
                                                        cb(
                                                            DecisionChoice::Other {
                                                                decision_id: dec_id_btn.clone(),
                                                                text: txt.into(),
                                                            },
                                                            window,
                                                            cx,
                                                        );
                                                    }
                                                })
                                                .child("Send"),
                                        ),
                                ),
                        )
                        .into_any_element()
                } else {
                    let st_hv = state.clone();
                    let st_open = state.clone();
                    let inp_focus = other_input.clone();

                    div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("other-{}", decision.id),
                        )))
                        .role(Role::Button)
                        .aria_label("Other…")
                        .test_support()
                        .relative()
                        .when(!narrow, |d| d.w(OPT_COL_W).flex_none())
                        .when(narrow, |d| d.w_full())
                        .py(px(9.))
                        .px(px(12.))
                        .rounded(px(10.))
                        .bg(if is_other_picked {
                            look.ok_bg
                        } else {
                            look.card
                        })
                        .border_1()
                        .border_color(if is_other_picked {
                            look.ok_edge
                        } else {
                            look.line_strong
                        })
                        .shadow(look.card_shadow.clone())
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .when(!is_picked, |d| d.cursor(CursorStyle::PointingHand))
                        .on_hover(move |h, _, cx| {
                            st_hv.update(cx, |s, cx| {
                                let next = if *h {
                                    Some(other_idx)
                                } else if s.hovered_branch == Some(other_idx) {
                                    None
                                } else {
                                    s.hovered_branch
                                };
                                if s.hovered_branch != next {
                                    s.hovered_branch = next;
                                    cx.notify();
                                }
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .when(!is_picked, |d| {
                            d.on_click(move |_, window, cx| {
                                st_open.update(cx, |s, cx| {
                                    s.other_open = true;
                                    s.active_flag = None;
                                    cx.notify();
                                });
                                inp_focus.update(cx, |ta, cx| ta.focus(window, cx));
                            })
                        })
                        .child(
                            canvas(
                                move |b, _, _| {
                                    geo_other.borrow_mut().options.insert(other_idx, b);
                                },
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .inset_0()
                            .size_full(),
                        )
                        .child(kbd_chip(format!("{}", other_idx + 1), &look, false))
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .line_height(px(18.))
                                .text_color(if is_other_picked {
                                    look.strong
                                } else {
                                    look.muted
                                })
                                .child("Other…"),
                        )
                        .into_any_element()
                };

                let other_outcome = is_other_picked.then(|| {
                    let lbl = SharedString::from(format!("Sent to the {}", decision.agent));
                    let detail = current_pick.as_ref().and_then(|p| p.other_text.clone());
                    div()
                        .when(!narrow, |d| d.flex_1().min_w_0())
                        .when(narrow, |d| d.ml(px(26.)))
                        .child(render_outcome_card(lbl, detail, &look))
                });

                let other_row = div()
                    .w_full()
                    .when(is_other_dim, |d| d.opacity(0.38))
                    .when(!narrow, |d| d.flex().flex_row().items_center().gap(px(32.)))
                    .when(narrow, |d| d.flex().flex_col().gap(px(8.)))
                    .child(other_opt_el)
                    .when_some(other_outcome, |d, out| d.child(out));

                branches_col = branches_col.child(other_row);
            }

            let tree = div()
                .relative()
                .w_full()
                .when(!narrow, |d| {
                    d.max_w(TREE_MAX_W)
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(44.))
                })
                .when(narrow, |d| d.flex().flex_col().gap(px(18.)))
                .child(links_canvas)
                .child(root_card)
                .child(branches_col);

            let max_key = decision.options.len() + usize::from(self.allow_other);
            let hint = (!is_picked && max_key > 0).then(|| {
                div()
                    .absolute()
                    .left(px(16.))
                    .bottom(px(14.))
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.5))
                    .text_color(look.faint)
                    .child("Pick a branch")
                    .child(kbd_chip("1", &look, true))
                    .when(max_key > 1, |d| {
                        d.child("–")
                            .child(kbd_chip(format!("{max_key}"), &look, true))
                    })
                    .when(remaining > 1, |d| {
                        d.child("· next").child(kbd_chip("→", &look, true))
                    })
            });

            div()
                .relative()
                .w_full()
                .when(!narrow, |d| {
                    d.min_h(px(400.))
                        .pt(px(44.))
                        .px(px(28.))
                        .pb(px(56.))
                        .flex()
                        .items_center()
                        .justify_center()
                })
                .when(narrow, |d| d.pt(px(20.)).px(px(16.)).pb(px(48.)))
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .child(tree)
                .when_some(hint, |d, h| d.child(h))
                .into_any_element()
        } else {
            // Empty state (.ui-dct__empty)
            div()
                .w_full()
                .min_h(if narrow { px(220.) } else { px(400.) })
                .py(px(48.))
                .px(px(24.))
                .rounded(px(16.))
                .bg(look.card)
                .shadow(look.card_shadow.clone())
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(10.))
                .child(
                    div()
                        .w(px(44.))
                        .h(px(44.))
                        .rounded(px(12.))
                        .bg(look.ok_bg)
                        .border_1()
                        .border_color(look.ok_edge)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon_check(look.ok_fg, px(22.), 2.0)),
                )
                .child(
                    div()
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_height(px(20.))
                        .text_color(look.strong)
                        .child("All decided"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .child("New decisions from your agents show up here."),
                )
                .into_any_element()
        };

        // Keyboard shortcuts on root container
        let st_key = state.clone();
        let decisions_key = self.decisions.clone();
        let allow_other_key = self.allow_other;
        let on_choose_key = self.on_choose.clone();
        let other_inp_key = other_input;
        let st_measure = state;

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .track_focus(&focus_handle)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                if decisions_key.is_empty() {
                    return;
                }
                let s_read = st_key.read(cx);
                if s_read.other_open {
                    if ev.keystroke.key == "escape" {
                        cx.stop_propagation();
                        st_key.update(cx, |s, cx| {
                            s.other_open = false;
                            cx.notify();
                        });
                    }
                    return;
                }
                let cur_i = s_read.index.min(decisions_key.len() - 1);
                let dec = &decisions_key[cur_i];
                let already_decided = s_read.decided.contains_key(&dec.id);
                let flag_total = count_flagged_spans(dec);
                let key = ev.keystroke.key.as_str();

                match key {
                    "right" | "j" if decisions_key.len() > 1 => {
                        cx.stop_propagation();
                        let next_i = (cur_i + 1) % decisions_key.len();
                        st_key.update(cx, |s, cx| {
                            s.index = next_i;
                            s.hovered_branch = None;
                            s.active_flag = None;
                            s.other_open = false;
                            cx.notify();
                        });
                    }
                    "left" | "k" if decisions_key.len() > 1 => {
                        cx.stop_propagation();
                        let prev_i = (cur_i + decisions_key.len() - 1) % decisions_key.len();
                        st_key.update(cx, |s, cx| {
                            s.index = prev_i;
                            s.hovered_branch = None;
                            s.active_flag = None;
                            s.other_open = false;
                            cx.notify();
                        });
                    }
                    "f" if flag_total > 0 => {
                        cx.stop_propagation();
                        st_key.update(cx, |s, cx| {
                            s.active_flag = match s.active_flag {
                                None => Some(0),
                                Some(n) if n + 1 < flag_total => Some(n + 1),
                                Some(_) => None,
                            };
                            cx.notify();
                        });
                    }
                    "escape" => {
                        if s_read.active_flag.is_some() {
                            cx.stop_propagation();
                            st_key.update(cx, |s, cx| {
                                s.active_flag = None;
                                cx.notify();
                            });
                        }
                    }
                    _ if !already_decided && key.len() == 1 => {
                        if let Some(ch) = key.chars().next()
                            && ('1'..='9').contains(&ch)
                        {
                            let idx = (ch as usize) - ('1' as usize);
                            if idx < dec.options.len() {
                                cx.stop_propagation();
                                let dec_id = dec.id.clone();
                                let opt_id = dec.options[idx].id.clone();
                                let opt_label = dec.options[idx].label.clone();
                                st_key.update(cx, |s, cx| {
                                    s.decided.insert(
                                        dec_id.clone(),
                                        PickedEntry {
                                            branch_idx: idx,
                                            other_text: None,
                                        },
                                    );
                                    s.hovered_branch = None;
                                    s.active_flag = None;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_choose_key {
                                    cb(
                                        DecisionChoice::Option {
                                            decision_id: dec_id,
                                            option_id: opt_id,
                                            label: opt_label,
                                        },
                                        window,
                                        cx,
                                    );
                                }
                            } else if allow_other_key && idx == dec.options.len() {
                                cx.stop_propagation();
                                st_key.update(cx, |s, cx| {
                                    s.other_open = true;
                                    s.active_flag = None;
                                    cx.notify();
                                });
                                other_inp_key.update(cx, |ta, cx| ta.focus(window, cx));
                            }
                        }
                    }
                    _ => {}
                }
            })
            .child(
                canvas(
                    move |b: Bounds<Pixels>, window, cx| {
                        let w = b.size.width;
                        if w > px(0.) {
                            let s = st_measure.read(cx);
                            if (s.root_width.get() - w).abs() > px(1.) {
                                s.root_width.set(w);
                                let st_n = st_measure.clone();
                                window.on_next_frame(move |_, cx| {
                                    st_n.update(cx, |_, cx| cx.notify());
                                });
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(head)
            .child(body)
    }
}
