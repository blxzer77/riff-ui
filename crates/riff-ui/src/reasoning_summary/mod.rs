//! riff-uiux `ReasoningSummary`: multi-model reasoning breakdown card with a
//! deterministic 3×3 agent pixel mark, proportional segmented pill bar,
//! cross-highlighting task-kind grid, expandable per-model effort & token/cost
//! drawers, stacked source tiles, and collapsible steps/sources drawers.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, ShapedLine, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, TextRun, Window, canvas, div, font, point, px, relative, size, svg,
};

use crate::paint::{hex, mix, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    BAR_GAP, BAR_HEIGHT, KIND_BADGE_SIZE, KIND_ICON_SIZE, Look, MARK_SIZE, MAX_WIDTH,
    MINI_BAR_HEIGHT, NARROW_ROLE_BP, STEP_ROW_HEIGHT, TILE_SIZE,
};

const SHIMMER_PERIOD_MS: f32 = 1600.;

pub type SourceClickHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Effort tier rendered as a 4-bar meter next to a model name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReasonEffort {
    Low,
    Medium,
    High,
    Max,
}

impl ReasonEffort {
    pub fn bars(self) -> usize {
        match self {
            Self::Low => 1,
            Self::Medium => 2,
            Self::High => 3,
            Self::Max => 4,
        }
    }
}

/// Token counts for one [`ReasonModel`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReasonTokens {
    pub input: Option<u64>,
    pub output: Option<u64>,
}

impl ReasonTokens {
    pub fn new(input: u64, output: u64) -> Self {
        Self {
            input: Some(input),
            output: Some(output),
        }
    }

    pub fn total(self) -> u64 {
        self.input.unwrap_or(0) + self.output.unwrap_or(0)
    }
}

/// Logo shown inside a model or source tile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReasonLogo {
    Svg(SharedString),
    Monogram {
        bg: u32,
        fg: u32,
        text: SharedString,
    },
}

/// One reasoning step in [`ReasoningSummary`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReasonStep {
    pub id: SharedString,
    pub kind: SharedString,
    pub label: SharedString,
    pub model: Option<SharedString>,
    pub ms: Option<u64>,
    pub running: bool,
}

impl ReasonStep {
    pub fn new(
        id: impl Into<SharedString>,
        kind: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            kind: kind.into(),
            label: label.into(),
            model: None,
            ms: None,
            running: false,
        }
    }

    pub fn model(mut self, model_id: impl Into<SharedString>) -> Self {
        self.model = Some(model_id.into());
        self
    }

    pub fn ms(mut self, ms: u64) -> Self {
        self.ms = Some(ms);
        self
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }
}

/// One model participating in a [`ReasoningSummary`].
#[derive(Clone, Debug, PartialEq)]
pub struct ReasonModel {
    pub id: SharedString,
    pub name: SharedString,
    pub logo: Option<ReasonLogo>,
    pub effort: Option<ReasonEffort>,
    pub role: SharedString,
    pub provider: Option<SharedString>,
    pub tokens: Option<ReasonTokens>,
    pub cost: Option<f64>,
    pub note: Option<SharedString>,
}

impl ReasonModel {
    pub fn new(
        id: impl Into<SharedString>,
        name: impl Into<SharedString>,
        role: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            logo: None,
            effort: None,
            role: role.into(),
            provider: None,
            tokens: None,
            cost: None,
            note: None,
        }
    }

    pub fn logo(mut self, logo: ReasonLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn logo_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(ReasonLogo::Svg(path.into()));
        self
    }

    pub fn effort(mut self, effort: ReasonEffort) -> Self {
        self.effort = Some(effort);
        self
    }

    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    pub fn tokens(mut self, tokens: ReasonTokens) -> Self {
        self.tokens = Some(tokens);
        self
    }

    pub fn cost(mut self, cost: f64) -> Self {
        self.cost = Some(cost);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }
}

/// One searched source listed in [`ReasoningSummary`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReasonSource {
    pub id: SharedString,
    pub name: SharedString,
    pub logo: Option<ReasonLogo>,
    pub detail: Option<SharedString>,
    pub href: Option<SharedString>,
}

impl ReasonSource {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            logo: None,
            detail: None,
            href: None,
        }
    }

    pub fn logo(mut self, logo: ReasonLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn logo_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(ReasonLogo::Svg(path.into()));
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }
}

/// Custom metadata for a step kind.
#[derive(Clone, Debug)]
pub struct ReasonKindSpec {
    pub label: SharedString,
    pub color: Hsla,
}

impl ReasonKindSpec {
    pub fn new(label: impl Into<SharedString>, color: Hsla) -> Self {
        Self {
            label: label.into(),
            color,
        }
    }
}

/// Agent identity driving the deterministic 3×3 pixel mark.
#[derive(Clone, Debug)]
pub struct ReasonAgent {
    pub id: SharedString,
    pub color: Option<Hsla>,
}

impl ReasonAgent {
    pub fn new(id: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            color: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct ReasoningSummaryPin {
    pub freeze: Option<Duration>,
    pub hover_kind: Option<SharedString>,
    pub hover_model: Option<SharedString>,
    pub open_models: Vec<SharedString>,
    pub steps_open: Option<bool>,
    pub sources_open: Option<bool>,
}

/// Formats reasoning duration matching `reasoning-summary.tsx`'s `o(ms)`:
/// `<10s` -> `4.2s`, `<60s` -> `14s`, `<60m` -> `1m 05s`, else `1h 02m`.
pub fn format_reason_time(ms: u64) -> String {
    let s = ms as f64 / 1000.0;
    if s < 60.0 {
        if s < 10.0 {
            return format!("{s:.1}s");
        }
        return format!("{}s", s.round() as u64);
    }
    let total_s = ms / 1000;
    let total_m = total_s / 60;
    if total_m < 60 {
        format!("{total_m}m {:02}s", total_s % 60)
    } else {
        format!("{}h {:02}m", total_m / 60, total_m % 60)
    }
}

fn format_tokens(total: u64) -> String {
    if total >= 1_000_000 {
        format!("{:.1}M tokens", total as f64 / 1_000_000.0)
    } else if total >= 1_000 {
        format!("{:.1}k tokens", total as f64 / 1_000.0)
    } else {
        format!("{total} tokens")
    }
}

fn format_model_cost(cost: f64) -> String {
    if !cost.is_finite() || cost <= 0.0 {
        "$0.00".to_owned()
    } else if cost < 0.01 {
        "<$0.01".to_owned()
    } else {
        format!("${cost:.2}")
    }
}

/// Deterministic 3×3 horizontally symmetric pixel mark matching `d(agent_id)`.
pub fn pixel_mark(agent_id: &str) -> [bool; 9] {
    let mut t: u32 = 0;
    for ch in agent_id.encode_utf16() {
        t = t.wrapping_mul(31).wrapping_add(u32::from(ch));
    }
    if t == 0 {
        t = 1;
    }
    let mut next_bit = || -> bool {
        t = t.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (t >> 24) & 1 == 1
    };

    let mut grid = [false; 9];
    for row in 0..3 {
        let side = next_bit();
        let mid = next_bit();
        grid[row * 3] = side;
        grid[row * 3 + 1] = mid;
        grid[row * 3 + 2] = side;
    }

    let lit = grid.iter().filter(|&&b| b).count();
    if lit < 3 {
        grid[4] = true;
        grid[0] = true;
        grid[2] = true;
        grid[7] = true;
    }
    grid
}

fn builtin_kind(kind: &str) -> Option<(&'static str, Hsla)> {
    match kind {
        "search" => Some(("Search", hex(0xf04438))),
        "analyze" => Some(("Analyze", hex(0xe8b000))),
        "code" => Some(("Code", hex(0x5fc88a))),
        "test" => Some(("Test", hex(0x0190fe))),
        "plan" => Some(("Plan", hex(0xa651f0))),
        "read" => Some(("Read", hex(0x13b3a0))),
        "write" => Some(("Write", hex(0x14b3f0))),
        "check" => Some(("Check", hex(0xee3e9e))),
        _ => None,
    }
}

fn resolve_kind(kind: &str, custom: &BTreeMap<String, ReasonKindSpec>) -> (SharedString, Hsla) {
    if let Some(spec) = custom.get(kind) {
        return (spec.label.clone(), spec.color);
    }
    if let Some((label, color)) = builtin_kind(kind) {
        return (SharedString::from(label), color);
    }
    let mut chars = kind.chars();
    let label = match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => "Other".to_owned(),
    };
    (SharedString::from(label), hex(0x8a8a8a))
}

fn first_initial(name: &str) -> String {
    name.chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_owned())
}

#[derive(Clone, PartialEq, Eq)]
enum HoverItem {
    Kind(SharedString),
    Model(SharedString),
    Step(SharedString),
}

struct SummaryState {
    hovered: Option<HoverItem>,
    open_models: BTreeSet<SharedString>,
    steps_open: bool,
    sources_open: bool,
    root_width: Cell<Pixels>,
    started: Instant,
}

impl SummaryState {
    fn new(default_open: bool, init_w: Pixels, pin: Option<&ReasoningSummaryPin>) -> Self {
        let mut open_models = BTreeSet::new();
        let mut steps_open = default_open;
        let mut sources_open = false;
        if let Some(p) = pin {
            for id in &p.open_models {
                open_models.insert(id.clone());
            }
            if let Some(so) = p.steps_open {
                steps_open = so;
            }
            if let Some(src_o) = p.sources_open {
                sources_open = src_o;
            }
        }
        Self {
            hovered: None,
            open_models,
            steps_open,
            sources_open,
            root_width: Cell::new(init_w),
            started: Instant::now(),
        }
    }
}

/// Multi-model reasoning summary card matching riff-uiux's `ReasoningSummary`.
#[derive(IntoElement)]
pub struct ReasoningSummary {
    id: ElementId,
    steps: Vec<ReasonStep>,
    models: Vec<ReasonModel>,
    sources: Vec<ReasonSource>,
    source_count: Option<usize>,
    running: bool,
    estimate: Option<u64>,
    kinds: BTreeMap<String, ReasonKindSpec>,
    default_open: bool,
    agent: Option<ReasonAgent>,
    width: Option<Pixels>,
    on_source_click: Option<SourceClickHandler>,
    pin: Option<ReasoningSummaryPin>,
}

impl ReasoningSummary {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = ReasonStep>) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().collect(),
            models: Vec::new(),
            sources: Vec::new(),
            source_count: None,
            running: false,
            estimate: None,
            kinds: BTreeMap::new(),
            default_open: false,
            agent: None,
            width: None,
            on_source_click: None,
            pin: None,
        }
    }

    pub fn models(mut self, models: impl IntoIterator<Item = ReasonModel>) -> Self {
        self.models = models.into_iter().collect();
        self
    }

    pub fn sources(mut self, sources: impl IntoIterator<Item = ReasonSource>) -> Self {
        self.sources = sources.into_iter().collect();
        self
    }

    pub fn source_count(mut self, count: usize) -> Self {
        self.source_count = Some(count);
        self
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    pub fn estimate(mut self, ms: u64) -> Self {
        self.estimate = Some(ms);
        self
    }

    pub fn kind(mut self, key: impl Into<String>, spec: ReasonKindSpec) -> Self {
        self.kinds.insert(key.into(), spec);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn agent(mut self, agent: ReasonAgent) -> Self {
        self.agent = Some(agent);
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_source_click(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_source_click = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ReasoningSummaryPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ReasoningSummary {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let init_w = self.width.unwrap_or(px(0.));

        let state: Entity<SummaryState> = window.use_keyed_state(
            ElementId::Name(format!("{}-st", self.id).into()),
            cx,
            |_, _| SummaryState::new(self.default_open, init_w, pin.as_ref()),
        );

        let (state_hover, open_models, steps_open, sources_open, measured_w, started) = {
            let st = state.read(cx);
            (
                st.hovered.clone(),
                st.open_models.clone(),
                st.steps_open,
                st.sources_open,
                st.root_width.get(),
                st.started,
            )
        };

        let hovered = pin
            .as_ref()
            .and_then(|p| {
                p.hover_kind
                    .as_ref()
                    .map(|k| HoverItem::Kind(k.clone()))
                    .or_else(|| p.hover_model.as_ref().map(|m| HoverItem::Model(m.clone())))
            })
            .or(state_hover);

        let eff_w = if measured_w > px(0.) {
            measured_w
        } else {
            self.width.unwrap_or(px(0.))
        };
        let hide_role = eff_w > px(0.) && eff_w <= NARROW_ROLE_BP;

        let is_running = self.running || self.steps.iter().any(|s| s.running);
        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if is_running && pin.as_ref().and_then(|p| p.freeze).is_none() {
            window.request_animation_frame();
        }
        let shimmer_phase = (anim_ms % SHIMMER_PERIOD_MS) / SHIMMER_PERIOD_MS;

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let sum_ms: u64 = self.steps.iter().map(|s| s.ms.unwrap_or(0)).sum();
        let est_f = self.estimate.unwrap_or(0) as f32;
        let run_f = if is_running {
            sum_ms as f32 / 0.82
        } else {
            0.0
        };
        let scale_total = (sum_ms as f32).max(est_f).max(run_f).max(1.0);
        let rest_ms = (scale_total - sum_ms as f32).max(0.0);

        // Aggregate per-kind totals preserving first-seen step order (matching upstream Map)
        let mut kind_list: Vec<(String, u64)> = Vec::new();
        for st in &self.steps {
            let key = st.kind.as_ref();
            let dur = st.ms.unwrap_or(0);
            if let Some((_, total)) = kind_list.iter_mut().find(|(k, _)| k == key) {
                *total += dur;
            } else {
                kind_list.push((key.to_owned(), dur));
            }
        }

        // Block 1: Header + Segmented Pill Bar + Kinds Grid
        let agent_id = self
            .agent
            .as_ref()
            .map(|a| a.id.as_ref())
            .unwrap_or("reasoning-agent");
        let mark_color = self
            .agent
            .as_ref()
            .and_then(|a| a.color)
            .unwrap_or(look.mark);
        let mark_bits = pixel_mark(agent_id);

        let title_el: AnyElement = if is_running {
            shimmer_inline_el(
                "Reasoning".into(),
                theme.font_family.clone(),
                px(14.),
                px(20.),
                FontWeight::MEDIUM,
                look.strong,
                look.shine,
                Some(shimmer_phase),
                window,
            )
        } else {
            div()
                .text_size(px(14.))
                .line_height(px(20.))
                .text_color(look.text)
                .child("Reasoned for")
                .into_any_element()
        };

        let head = div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(pixel_mark_el(mark_bits, mark_color))
                    .child(title_el),
            )
            .child(
                div()
                    .flex_none()
                    .font(tnum_font.clone())
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .text_color(look.strong)
                    .child(format_reason_time(sum_ms)),
            );

        // Main segmented bar segments
        let mut bar_segs: Vec<(f32, Hsla, f32)> = Vec::with_capacity(self.steps.len() + 1);
        for st in &self.steps {
            let (_, col) = resolve_kind(st.kind.as_ref(), &self.kinds);
            let active = match &hovered {
                Some(HoverItem::Kind(k)) => k == &st.kind,
                Some(HoverItem::Model(m)) => st.model.as_ref() == Some(m),
                Some(HoverItem::Step(sid)) => sid == &st.id,
                None => true,
            };
            let op = if active { 1.0 } else { 0.25 };
            let w = (st.ms.unwrap_or(100) as f32).max(1.0);
            bar_segs.push((w, col, op));
        }
        if rest_ms > 1.0 || self.steps.is_empty() {
            bar_segs.push((rest_ms.max(1.0), look.track, 1.0));
        }

        let main_bar = div().w_full().h(BAR_HEIGHT).child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window, _| {
                    paint_pill_bar(bounds, &bar_segs, f32::from(BAR_GAP), window);
                },
            )
            .size_full(),
        );

        // Kinds 2-column grid
        let mut kinds_grid = div().mx(px(-8.)).flex().flex_col().gap(px(2.));

        for pair in kind_list.chunks(2) {
            let mut row = div().w_full().flex().items_center().gap(px(4.));
            for (k_key, k_ms) in pair {
                let (label, color) = resolve_kind(k_key, &self.kinds);
                let is_hovered =
                    matches!(&hovered, Some(HoverItem::Kind(hk)) if hk.as_ref() == k_key);
                let dimmed = match &hovered {
                    Some(HoverItem::Kind(hk)) => hk.as_ref() != k_key,
                    Some(HoverItem::Model(hm)) => !self
                        .steps
                        .iter()
                        .any(|s| s.kind.as_ref() == k_key && s.model.as_ref() == Some(hm)),
                    Some(HoverItem::Step(hs)) => !self
                        .steps
                        .iter()
                        .any(|s| s.kind.as_ref() == k_key && &s.id == hs),
                    None => false,
                };
                let st_k = state.clone();
                let key_sh: SharedString = k_key.clone().into();
                row = row.child(
                    div()
                        .id(ElementId::Name(format!("{}-kind-{k_key}", self.id).into()))
                        .role(Role::Button)
                        .aria_label(label.clone())
                        .test_support()
                        .flex_1()
                        .min_w_0()
                        .py(px(4.))
                        .px(px(8.))
                        .rounded(px(10.))
                        .when(is_hovered, |d| d.bg(look.tag))
                        .when(dimmed, |d| d.opacity(0.38))
                        .hover(move |s| s.bg(look.tag))
                        .cursor(CursorStyle::PointingHand)
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .on_hover(move |h, _, cx| {
                            st_k.update(cx, |s, cx| {
                                let target = HoverItem::Kind(key_sh.clone());
                                let next = if *h {
                                    Some(target)
                                } else if s.hovered == Some(target) {
                                    None
                                } else {
                                    s.hovered.clone()
                                };
                                if s.hovered != next {
                                    s.hovered = next;
                                    cx.notify();
                                }
                            });
                        })
                        .child(kind_badge_el(k_key, color, look.card))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.text)
                                .child(label),
                        )
                        .child(
                            div()
                                .flex_none()
                                .font(tnum_font.clone())
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(format_reason_time(*k_ms)),
                        ),
                );
            }
            if pair.len() == 1 {
                row = row.child(div().flex_1().min_w_0());
            }
            kinds_grid = kinds_grid.child(row);
        }

        let block1 = div()
            .w_full()
            .py(px(16.))
            .px(px(18.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(head)
            .child(main_bar)
            .when(!kind_list.is_empty(), |d| d.child(kinds_grid));

        // Block 2: Models list (optional)
        let block2 = if self.models.is_empty() {
            None
        } else {
            let mut list = div()
                .w_full()
                .py(px(8.))
                .px(px(18.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(2.));

            for model in &self.models {
                let model_steps: Vec<&ReasonStep> = self
                    .steps
                    .iter()
                    .filter(|s| s.model.as_ref() == Some(&model.id))
                    .collect();
                let model_ms: u64 = model_steps.iter().map(|s| s.ms.unwrap_or(0)).sum();
                let model_running = model_steps.iter().any(|s| s.running);

                // Find model's top kind color for effort bars
                let mut m_kinds: BTreeMap<&str, u64> = BTreeMap::new();
                for s in &model_steps {
                    *m_kinds.entry(s.kind.as_ref()).or_insert(0) += s.ms.unwrap_or(0);
                }
                let top_kind_color = m_kinds
                    .into_iter()
                    .max_by_key(|(_, ms)| *ms)
                    .map(|(k, _)| resolve_kind(k, &self.kinds).1)
                    .unwrap_or(look.strong);

                let is_open = open_models.contains(&model.id);
                let is_hovered = matches!(&hovered, Some(HoverItem::Model(hm)) if hm == &model.id);
                let dimmed = match &hovered {
                    Some(HoverItem::Kind(hk)) => !model_steps.iter().any(|s| &s.kind == hk),
                    Some(HoverItem::Model(hm)) => hm != &model.id,
                    Some(HoverItem::Step(hs)) => !model_steps.iter().any(|s| &s.id == hs),
                    None => false,
                };

                let st_mh = state.clone();
                let st_mc = state.clone();
                let mid_h = model.id.clone();
                let mid_c = model.id.clone();

                let role_el: Option<AnyElement> = if hide_role || model.role.is_empty() {
                    None
                } else if model_running {
                    Some(shimmer_inline_el(
                        model.role.clone(),
                        theme.font_family.clone(),
                        px(13.),
                        px(18.),
                        FontWeight::NORMAL,
                        look.muted,
                        look.shine,
                        Some(shimmer_phase),
                        window,
                    ))
                } else {
                    Some(
                        div()
                            .text_size(px(13.))
                            .line_height(px(18.))
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child(model.role.clone())
                            .into_any_element(),
                    )
                };

                let row = div()
                    .id(ElementId::Name(
                        format!("{}-mod-{}", self.id, model.id).into(),
                    ))
                    .role(Role::Button)
                    .aria_label(model.name.clone())
                    .test_support()
                    .mx(px(-8.))
                    .py(px(5.))
                    .px(px(8.))
                    .rounded(px(10.))
                    .when(is_hovered || is_open, |d| d.bg(look.tag))
                    .when(dimmed, |d| d.opacity(0.35))
                    .hover(move |s| s.bg(look.tag))
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .on_hover(move |h, _, cx| {
                        st_mh.update(cx, |s, cx| {
                            let target = HoverItem::Model(mid_h.clone());
                            let next = if *h {
                                Some(target)
                            } else if s.hovered == Some(target) {
                                None
                            } else {
                                s.hovered.clone()
                            };
                            if s.hovered != next {
                                s.hovered = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, _, cx| {
                        st_mc.update(cx, |s, cx| {
                            if !s.open_models.remove(&mid_c) {
                                s.open_models.insert(mid_c.clone());
                            }
                            cx.notify();
                        });
                    })
                    .child(tile_el(
                        model.logo.as_ref(),
                        model.name.as_ref(),
                        TILE_SIZE,
                        &look,
                    ))
                    .child(
                        div()
                            .max_w(relative(0.62))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(20.))
                            .text_color(look.strong)
                            .child(model.name.clone()),
                    )
                    .when_some(model.effort, |d, eff| {
                        d.child(effort_meter_el(eff.bars(), top_kind_color, look.track))
                    })
                    .child(div().flex_1().min_w(px(4.)))
                    .when_some(role_el, |d, r| d.child(r))
                    .child(
                        div()
                            .flex_none()
                            .font(tnum_font.clone())
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(18.))
                            .text_color(look.strong)
                            .child(format_reason_time(model_ms)),
                    );

                list = list.child(row);

                if is_open {
                    let mini_segs: Vec<(f32, Hsla, f32)> = model_steps
                        .iter()
                        .map(|s| {
                            let (_, col) = resolve_kind(s.kind.as_ref(), &self.kinds);
                            ((s.ms.unwrap_or(100) as f32).max(1.0), col, 1.0)
                        })
                        .collect();

                    let mut facts: Vec<String> = Vec::new();
                    if let Some(prov) = &model.provider {
                        facts.push(prov.to_string());
                    }
                    let sc = model_steps.len();
                    facts.push(if sc == 1 {
                        "1 step".to_owned()
                    } else {
                        format!("{sc} steps")
                    });
                    if let Some(toks) = model.tokens {
                        facts.push(format_tokens(toks.total()));
                    }
                    if let Some(cost) = model.cost {
                        facts.push(format_model_cost(cost));
                    }

                    let drawer = div()
                        .id(ElementId::Name(
                            format!("{}-mod-drawer-{}", self.id, model.id).into(),
                        ))
                        .role(Role::Region)
                        .aria_label(format!("{} details", model.name))
                        .test_support()
                        .pt(px(2.))
                        .pb(px(8.))
                        .pl(px(30.))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .when(!mini_segs.is_empty(), |d| {
                            d.child(
                                div().w_full().h(MINI_BAR_HEIGHT).child(
                                    canvas(
                                        |_, _, _| {},
                                        move |bounds: Bounds<Pixels>, (), window, _| {
                                            paint_pill_bar(bounds, &mini_segs, 2.0, window);
                                        },
                                    )
                                    .size_full(),
                                ),
                            )
                        })
                        .child(
                            div()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .text_color(look.muted)
                                .child(facts.join(" · ")),
                        )
                        .when_some(model.note.as_ref(), |d, note| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(look.muted)
                                    .child(note.clone()),
                            )
                        });

                    list = list.child(drawer);
                }
            }

            Some(list)
        };

        // Block 3: Footer
        let total_sources = self
            .source_count
            .unwrap_or(self.sources.len())
            .max(self.sources.len());

        let sources_trigger: AnyElement = if total_sources > 0 {
            let label: SharedString = if total_sources == 1 {
                "Searched 1 source".into()
            } else {
                format!("Searched {total_sources} sources").into()
            };
            let st_src = state.clone();
            let mut stack = div().flex().items_center();
            for (i, src) in self.sources.iter().take(4).enumerate() {
                stack = stack.child(div().when(i > 0, |d| d.ml(px(-4.))).child(tile_el(
                    src.logo.as_ref(),
                    src.name.as_ref(),
                    TILE_SIZE,
                    &look,
                )));
            }
            div()
                .id(ElementId::Name(format!("{}-sources-btn", self.id).into()))
                .role(Role::Button)
                .aria_label(label.clone())
                .test_support()
                .flex()
                .items_center()
                .gap(px(8.))
                .py(px(3.))
                .px(px(6.))
                .ml(px(-6.))
                .rounded(px(8.))
                .cursor(CursorStyle::PointingHand)
                .when(sources_open, |d| d.bg(look.tag))
                .hover(move |s| s.bg(look.tag))
                .on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.prevent_default();
                })
                .on_click(move |_, _, cx| {
                    st_src.update(cx, |s, cx| {
                        s.sources_open = !s.sources_open;
                        cx.notify();
                    });
                })
                .child(stack)
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.text)
                        .child(label),
                )
                .into_any_element()
        } else {
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(look.muted)
                .child("No sources")
                .into_any_element()
        };

        let steps_toggle = if self.steps.is_empty() {
            None
        } else {
            let st_tog = state.clone();
            Some(
                div()
                    .id(ElementId::Name(format!("{}-steps-btn", self.id).into()))
                    .role(Role::Button)
                    .aria_label("Toggle steps")
                    .test_support()
                    .flex_none()
                    .size(px(28.))
                    .rounded_full()
                    .when(steps_open, |d| d.bg(look.tag))
                    .hover(move |s| s.bg(look.tag))
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, _, cx| {
                        st_tog.update(cx, |s, cx| {
                            s.steps_open = !s.steps_open;
                            cx.notify();
                        });
                    })
                    .child(list_icon(look.text)),
            )
        };

        let block3 = div()
            .w_full()
            .py(px(10.))
            .px(px(18.))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .child(sources_trigger)
            .when_some(steps_toggle, |d, btn| d.child(btn));

        // Collapsible Sources Drawer
        let sources_drawer = if sources_open && total_sources > 0 {
            let mut list = div()
                .id(ElementId::Name(
                    format!("{}-sources-drawer", self.id).into(),
                ))
                .role(Role::Region)
                .aria_label("Sources list")
                .test_support()
                .w_full()
                .py(px(8.))
                .px(px(18.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(4.));

            for src in &self.sources {
                let on_click = self.on_source_click.clone();
                let href = src.href.clone();
                let clickable = href.is_some();
                list = list.child(
                    div()
                        .id(ElementId::Name(
                            format!("{}-src-{}", self.id, src.id).into(),
                        ))
                        .when(clickable, |d| {
                            let h = href.clone().unwrap_or_default();
                            d.role(Role::Link)
                                .aria_label(src.name.clone())
                                .cursor(CursorStyle::PointingHand)
                                .hover(move |s| s.bg(look.tag))
                                .on_mouse_down(MouseButton::Left, |_, window, _| {
                                    window.prevent_default();
                                })
                                .on_click(move |_, window, cx| {
                                    if let Some(cb) = &on_click {
                                        cb(h.as_ref(), window, cx);
                                    }
                                })
                        })
                        .mx(px(-6.))
                        .py(px(4.))
                        .px(px(6.))
                        .rounded(px(8.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(tile_el(
                            src.logo.as_ref(),
                            src.name.as_ref(),
                            TILE_SIZE,
                            &look,
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(look.ink)
                                .child(src.name.clone()),
                        )
                        .when_some(src.detail.as_ref(), |d, det| {
                            d.child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(look.muted)
                                    .child(det.clone()),
                            )
                        })
                        .test_support(),
                );
            }

            if total_sources > self.sources.len() {
                let extra = total_sources - self.sources.len();
                list = list.child(
                    div()
                        .pt(px(2.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(look.muted)
                        .child(format!("+{extra} more")),
                );
            }
            Some(list)
        } else {
            None
        };

        // Collapsible Steps Drawer
        let steps_drawer = if steps_open && !self.steps.is_empty() {
            let mut list = div()
                .id(ElementId::Name(format!("{}-steps-drawer", self.id).into()))
                .role(Role::Region)
                .aria_label("Reasoning steps")
                .test_support()
                .w_full()
                .pt(px(4.))
                .px(px(12.))
                .pb(px(12.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(2.));

            for step in &self.steps {
                let (_, k_col) = resolve_kind(step.kind.as_ref(), &self.kinds);
                let step_model = step
                    .model
                    .as_ref()
                    .and_then(|mid| self.models.iter().find(|m| &m.id == mid));
                let st_sh = state.clone();
                let sid = step.id.clone();

                list = list.child(
                    div()
                        .id(ElementId::Name(
                            format!("{}-step-{}", self.id, step.id).into(),
                        ))
                        .h(STEP_ROW_HEIGHT)
                        .px(px(6.))
                        .rounded(px(8.))
                        .hover(move |s| s.bg(look.tag))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .on_hover(move |h, _, cx| {
                            st_sh.update(cx, |s, cx| {
                                let target = HoverItem::Step(sid.clone());
                                let next = if *h {
                                    Some(target)
                                } else if s.hovered == Some(target) {
                                    None
                                } else {
                                    s.hovered.clone()
                                };
                                if s.hovered != next {
                                    s.hovered = next;
                                    cx.notify();
                                }
                            });
                        })
                        .child(kind_badge_el(step.kind.as_ref(), k_col, look.card))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(18.))
                                .text_color(if step.running { look.ink } else { look.text })
                                .child(step.label.clone()),
                        )
                        .when_some(step_model, |d, m| {
                            d.child(tile_el(m.logo.as_ref(), m.name.as_ref(), px(14.), &look))
                        })
                        .when_some(step.ms, |d, ms| {
                            d.child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(look.muted)
                                    .child(format_reason_time(ms)),
                            )
                        }),
                );
            }
            Some(list)
        } else {
            None
        };

        let st_root = state.clone();
        let width_probe = canvas(
            move |bounds: Bounds<Pixels>, window, cx| {
                let prev = st_root.read(cx).root_width.get();
                if (prev - bounds.size.width).abs() > px(0.5) {
                    st_root.update(cx, |s, _| s.root_width.set(bounds.size.width));
                    window.refresh();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label("Reasoning summary")
            .test_support()
            .relative()
            .rounded(px(16.))
            .bg(look.card)
            .shadow(look.card_shadow)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.text)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(block1)
            .when_some(block2, |d, b| d.child(b))
            .child(block3)
            .when_some(sources_drawer, |d, sd| d.child(sd))
            .when_some(steps_drawer, |d, st| d.child(st));

        if let Some(w) = self.width {
            root = root.w(w);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root
    }
}

fn paint_pill_bar(
    bounds: Bounds<Pixels>,
    segs: &[(f32, Hsla, f32)],
    gap: f32,
    window: &mut Window,
) {
    let n = segs.len();
    if n == 0 {
        return;
    }
    let total_w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    if total_w <= 0. || h <= 0. {
        return;
    }
    let total_gaps = (n.saturating_sub(1) as f32) * gap;
    let avail = (total_w - total_gaps).max(0.0);
    let min_w = (4.0f32).min(avail / n as f32);
    let extra = (avail - min_w * n as f32).max(0.0);
    let weight_sum: f32 = segs
        .iter()
        .map(|(w, _, _)| w.max(0.0))
        .sum::<f32>()
        .max(1e-6);

    let mut x = f32::from(bounds.origin.x);
    let y = bounds.origin.y;
    let r = px(h * 0.5);
    for &(w, col, op) in segs {
        let seg_w = min_w + extra * (w.max(0.0) / weight_sum);
        paint_rounded(
            Bounds::new(point(px(x), y), size(px(seg_w), bounds.size.height)),
            r,
            col.opacity(op),
            window,
        );
        x += seg_w + gap;
    }
}

fn pixel_mark_el(bits: [bool; 9], color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let dot = 3.0f32;
            let gap = 1.5f32;
            let total = 3. * dot + 2. * gap;
            let ox = f32::from(bounds.origin.x) + (f32::from(bounds.size.width) - total) * 0.5;
            let oy = f32::from(bounds.origin.y) + (f32::from(bounds.size.height) - total) * 0.5;
            for row in 0..3 {
                for col in 0..3 {
                    if bits[row * 3 + col] {
                        let x = ox + col as f32 * (dot + gap);
                        let y = oy + row as f32 * (dot + gap);
                        paint_rounded(
                            Bounds::new(point(px(x), px(y)), size(px(dot), px(dot))),
                            px(0.75),
                            color,
                            window,
                        );
                    }
                }
            }
        },
    )
    .flex_none()
    .size(MARK_SIZE)
    .into_any_element()
}

fn effort_meter_el(lit_bars: usize, lit_color: Hsla, track_color: Hsla) -> AnyElement {
    let heights = [4.5f32, 6.0, 7.5, 9.0];
    let mut meter = div().flex_none().flex().items_end().gap(px(1.5)).h(px(9.));
    for (i, &h) in heights.iter().enumerate() {
        meter = meter.child(
            div()
                .w(px(2.5))
                .h(px(h))
                .rounded(px(1.))
                .bg(if i < lit_bars { lit_color } else { track_color }),
        );
    }
    meter.into_any_element()
}

fn tile_el(logo: Option<&ReasonLogo>, name: &str, sz: Pixels, look: &Look) -> AnyElement {
    let is_small = f32::from(sz) <= 16.;
    let radius = if is_small { px(4.) } else { px(8.) };
    let icon_sz = if is_small { px(9.) } else { px(13.) };
    let font_sz = if is_small { px(8.) } else { px(10.) };

    div()
        .flex_none()
        .size(sz)
        .rounded(radius)
        .bg(look.card)
        .shadow(look.tile_shadow.clone())
        .flex()
        .items_center()
        .justify_center()
        .child(match logo {
            Some(ReasonLogo::Svg(path)) => svg()
                .path(path.clone())
                .size(icon_sz)
                .text_color(look.ink)
                .into_any_element(),
            Some(ReasonLogo::Monogram { bg, fg, text }) => div()
                .size(icon_sz)
                .rounded(px(3.))
                .bg(gpui_kit::rgb(*bg))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(8.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(gpui_kit::rgb(*fg))
                .child(text.clone())
                .into_any_element(),
            None => div()
                .text_size(font_sz)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.ink)
                .child(first_initial(name))
                .into_any_element(),
        })
        .into_any_element()
}

fn kind_badge_el(kind: &str, color: Hsla, card_bg: Hsla) -> AnyElement {
    let bg = mix(card_bg, color, 0.12);
    div()
        .flex_none()
        .size(KIND_BADGE_SIZE)
        .rounded_full()
        .bg(bg)
        .flex()
        .items_center()
        .justify_center()
        .child(kind_icon(kind, color))
        .into_any_element()
}

fn kind_icon(kind: &str, color: Hsla) -> AnyElement {
    let kind_owned = kind.to_owned();
    let known = matches!(
        kind,
        "search" | "analyze" | "code" | "test" | "plan" | "read" | "write" | "check"
    );
    if !known {
        return div()
            .size(px(6.))
            .rounded_full()
            .bg(color)
            .into_any_element();
    }
    div()
        .size(KIND_ICON_SIZE)
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, (), window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        point(
                            b.origin.x + b.size.width * (x / 24.0),
                            b.origin.y + b.size.height * (y / 24.0),
                        )
                    };
                    let stroke = |pts: &[(f32, f32)], w: &mut Window| {
                        if pts.len() < 2 {
                            return;
                        }
                        let mut pb = PathBuilder::stroke(px(1.2));
                        pb.move_to(pt(pts[0].0, pts[0].1));
                        for p in &pts[1..] {
                            pb.line_to(pt(p.0, p.1));
                        }
                        if let Ok(path) = pb.build() {
                            w.paint_path(path, color);
                        }
                    };
                    let circle = |cx_v: f32, cy_v: f32, r: f32, w: &mut Window| {
                        let steps = 20;
                        let mut pts = Vec::with_capacity(steps + 1);
                        for i in 0..=steps {
                            let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
                            pts.push((cx_v + a.cos() * r, cy_v + a.sin() * r));
                        }
                        stroke(&pts, w);
                    };

                    match kind_owned.as_str() {
                        "search" => {
                            circle(11.0, 11.0, 7.5, window);
                            stroke(&[(16.5, 16.5), (21.0, 21.0)], window);
                        }
                        "analyze" => {
                            stroke(&[(3.0, 3.0), (3.0, 20.0), (21.0, 20.0)], window);
                            stroke(&[(8.0, 16.0), (8.0, 12.0)], window);
                            stroke(&[(12.5, 16.0), (12.5, 8.0)], window);
                            stroke(&[(17.0, 16.0), (17.0, 10.0)], window);
                        }
                        "code" => {
                            stroke(&[(7.5, 7.5), (3.0, 12.0), (7.5, 16.5)], window);
                            stroke(&[(16.5, 7.5), (21.0, 12.0), (16.5, 16.5)], window);
                            stroke(&[(14.0, 4.0), (10.0, 20.0)], window);
                        }
                        "test" => {
                            stroke(&[(9.0, 3.0), (15.0, 3.0)], window);
                            stroke(
                                &[
                                    (10.0, 3.0),
                                    (10.0, 9.5),
                                    (5.0, 19.5),
                                    (19.0, 19.5),
                                    (14.0, 9.5),
                                    (14.0, 3.0),
                                ],
                                window,
                            );
                            stroke(&[(7.0, 15.0), (17.0, 15.0)], window);
                        }
                        "plan" => {
                            stroke(&[(9.0, 6.0), (20.0, 6.0)], window);
                            stroke(&[(9.0, 12.0), (20.0, 12.0)], window);
                            stroke(&[(9.0, 18.0), (20.0, 18.0)], window);
                            stroke(&[(4.0, 6.0), (4.6, 6.0)], window);
                            stroke(&[(4.0, 12.0), (4.6, 12.0)], window);
                            stroke(&[(4.0, 18.0), (4.6, 18.0)], window);
                        }
                        "read" => {
                            stroke(
                                &[
                                    (3.0, 4.5),
                                    (9.0, 5.0),
                                    (12.0, 6.5),
                                    (15.0, 5.0),
                                    (21.0, 4.5),
                                    (21.0, 18.5),
                                    (15.0, 19.0),
                                    (12.0, 20.5),
                                    (9.0, 19.0),
                                    (3.0, 18.5),
                                    (3.0, 4.5),
                                ],
                                window,
                            );
                            stroke(&[(12.0, 6.5), (12.0, 20.5)], window);
                        }
                        "write" => {
                            stroke(
                                &[
                                    (4.0, 20.0),
                                    (5.0, 15.5),
                                    (17.5, 3.5),
                                    (20.5, 6.5),
                                    (8.5, 19.0),
                                    (4.0, 20.0),
                                ],
                                window,
                            );
                            stroke(&[(13.0, 20.0), (20.0, 20.0)], window);
                        }
                        "check" => {
                            circle(12.0, 12.0, 8.5, window);
                            stroke(&[(8.0, 12.5), (10.5, 15.0), (16.0, 9.0)], window);
                        }
                        _ => {}
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn list_icon(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 16.;
            let p = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            for y in [4.5f32, 8.0, 11.5] {
                let mut pb = PathBuilder::stroke(px(1.3 * s));
                pb.move_to(p(3., y));
                pb.line_to(p(13., y));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn shimmer_inline_el(
    text: SharedString,
    font_family: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    color: Hsla,
    shine: Hsla,
    sweep_frac: Option<f32>,
    window: &mut Window,
) -> AnyElement {
    let mut f = font(font_family);
    f.weight = weight;
    let run = TextRun {
        len: text.len(),
        font: f,
        color,
        ..Default::default()
    };
    let line: Arc<ShapedLine> = Arc::new(window.text_system().shape_line(
        text,
        font_size,
        &[run],
        None,
    ));
    let total_w = line.width.max(px(0.));

    div()
        .flex_none()
        .w(total_w)
        .h(line_height)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let ascent = line.ascent.round();
                    let descent = line.descent.round();
                    let box_h = ascent + descent;
                    let baseline = bounds.top() + (bounds.size.height - box_h) * 0.5 + ascent;
                    let sf = window.scale_factor();
                    let snapped = px((f32::from(baseline) * sf + 0.5).floor() / sf);
                    let origin = point(bounds.left(), snapped);

                    let paint_glyphs = |col: Hsla, win: &mut Window| {
                        for run in &line.runs {
                            for glyph in &run.glyphs {
                                let pos = origin + glyph.position;
                                if !glyph.is_emoji {
                                    let _ =
                                        win.paint_glyph(pos, run.font_id, glyph.id, font_size, col);
                                }
                            }
                        }
                    };

                    paint_glyphs(color, window);

                    if let Some(u) = sweep_frac {
                        let w = bounds.size.width;
                        let center = bounds.left() + w * (-0.5 + 2.0 * u);
                        let half_w = w * 0.36;
                        const LAYERS: usize = 10;
                        for layer in 0..LAYERS {
                            let reached = |k: usize| shine.a * k as f32 / LAYERS as f32;
                            let alpha =
                                1. - (1. - reached(layer + 1)) / (1. - reached(layer)).max(1e-6);
                            let col = Hsla { a: alpha, ..shine };
                            let hw = half_w * (1. - layer as f32 / LAYERS as f32);
                            let left = (center - hw).max(bounds.left());
                            let right = (center + hw).min(bounds.right());
                            if right <= left {
                                continue;
                            }
                            let band = Bounds::from_corners(
                                point(left, bounds.top()),
                                point(right, bounds.bottom()),
                            );
                            window.with_content_mask(Some(ContentMask { bounds: band }), |win| {
                                paint_glyphs(col, win);
                            });
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
