//! riff-uiux `ContextMap`: living treemap of an agent's context window
//! (`system`, `tools`, `memory`, `file`, `chat`, `result`, `summary`, plus
//! hatched `free` space), with agent switcher or static model pill, compacting
//! spinner pill, `Before | After` compaction toggle, compaction fate summary
//! footer, and hover/pinned detail tooltip card.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FocusHandle, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, deferred, div, font, prelude::FluentBuilder as _, px,
    relative, svg,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;
pub use style::format_tokens;
use style::{
    AREA_HEIGHT_NARROW, AREA_HEIGHT_WIDE, AREA_PAD, Look, MENU_WIDTH, NARROW_BP, Rect,
    SPINNER_PERIOD_MS, TILE_GAP, layout_treemap, paint_check, paint_chevron,
    paint_dashed_rounded_rect, paint_diagonal_hatch, paint_spoke_spinner, paint_squeeze_arrows,
};

const FREE_ID: &str = "__free";

fn shared_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Category of one context window block in [`ContextMap`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContextKind {
    System,
    Tools,
    Memory,
    File,
    Chat,
    Result,
    Summary,
}

impl ContextKind {
    pub(crate) fn index(self) -> usize {
        match self {
            Self::System => 0,
            Self::Tools => 1,
            Self::Memory => 2,
            Self::File => 3,
            Self::Chat => 4,
            Self::Result => 5,
            Self::Summary => 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System prompt",
            Self::Tools => "Tools",
            Self::Memory => "Memory",
            Self::File => "File",
            Self::Chat => "Chat",
            Self::Result => "Tool result",
            Self::Summary => "Summary",
        }
    }
}

/// Before/After compaction view in [`ContextMap`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ContextView {
    Before,
    #[default]
    After,
}

/// What happened to a `before` block during compaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContextFate {
    Kept,
    Summarized,
    Dropped,
}

impl ContextFate {
    fn tag(self) -> &'static str {
        match self {
            Self::Kept => "kept",
            Self::Summarized => "summarized",
            Self::Dropped => "dropped",
        }
    }
}

/// Usage fill band for `.ui-cmp__pct`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FillLevel {
    Normal,
    High,
    Full,
}

pub(crate) fn classify_fill(ratio: f64) -> FillLevel {
    if ratio >= 0.95 {
        FillLevel::Full
    } else if ratio >= 0.80 {
        FillLevel::High
    } else {
        FillLevel::Normal
    }
}

/// Icon rendered in model pills, agent switcher items, block tooltips, and item grids.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ContextIcon {
    Svg(SharedString),
    Text(SharedString),
}

impl<T: gpui_kit::assets::IconNamed> From<T> for ContextIcon {
    fn from(icon: T) -> Self {
        Self::Svg(icon.path())
    }
}

impl ContextIcon {
    pub fn path(path: impl Into<SharedString>) -> Self {
        Self::Svg(path.into())
    }

    pub fn lucide(name: &str) -> Self {
        Self::Svg(format!("icons/{name}.svg").into())
    }

    pub fn text(label: impl Into<SharedString>) -> Self {
        Self::Text(label.into())
    }
}

/// One sub-item shown inside a [`ContextBlock`]'s tooltip 2-column grid.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextBlockItem {
    pub label: SharedString,
    pub icon: Option<ContextIcon>,
}

impl ContextBlockItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<ContextIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }
}

/// One block occupying tokens in the context window.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextBlock {
    pub id: SharedString,
    pub label: SharedString,
    pub kind: ContextKind,
    pub tokens: f64,
    pub detail: Option<SharedString>,
    pub icon: Option<ContextIcon>,
    pub items: Vec<ContextBlockItem>,
}

impl ContextBlock {
    pub fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        kind: ContextKind,
        tokens: f64,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            tokens: if tokens.is_finite() {
                tokens.max(0.0)
            } else {
                0.0
            },
            detail: None,
            icon: None,
            items: Vec::new(),
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<ContextIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = ContextBlockItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }
}

/// One selectable agent in [`ContextMap`]'s header switcher menu.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextAgent {
    pub id: SharedString,
    pub name: SharedString,
    pub model: Option<SharedString>,
    pub icon: Option<ContextIcon>,
    pub limit: Option<f64>,
}

impl ContextAgent {
    pub fn new(id: impl Into<SharedString>, name: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            model: None,
            icon: None,
            limit: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<ContextIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn limit(mut self, limit: f64) -> Self {
        if limit.is_finite() && limit > 0.0 {
            self.limit = Some(limit);
        }
        self
    }
}

/// Compaction snapshot allowing Before | After comparison.
#[derive(Clone, Debug, PartialEq)]
pub struct ContextCompaction {
    pub before: Vec<ContextBlock>,
    pub summarized: Vec<SharedString>,
    pub dropped: Vec<SharedString>,
    /// Optional ID of the resulting summary block in `blocks`.
    pub summary: Option<SharedString>,
}

impl ContextCompaction {
    pub fn new(before: impl IntoIterator<Item = ContextBlock>) -> Self {
        Self {
            before: before.into_iter().collect(),
            summarized: Vec::new(),
            dropped: Vec::new(),
            summary: None,
        }
    }

    pub fn summarized(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.summarized = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn dropped(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.dropped = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn summary(mut self, block_id: impl Into<SharedString>) -> Self {
        self.summary = Some(block_id.into());
        self
    }

    pub(crate) fn fate_of(&self, id: &str) -> ContextFate {
        if self.dropped.iter().any(|d| d.as_ref() == id) {
            ContextFate::Dropped
        } else if self.summarized.iter().any(|s| s.as_ref() == id) {
            ContextFate::Summarized
        } else {
            ContextFate::Kept
        }
    }
}

pub type AgentChangeHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;
pub type ViewChangeHandler = Rc<dyn Fn(ContextView, &mut Window, &mut App) + 'static>;
pub type SelectHandler = Rc<dyn Fn(Option<&ContextBlock>, &mut Window, &mut App) + 'static>;

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct ContextMapPin {
    pub freeze: Option<Duration>,
    pub active_block: Option<SharedString>,
    pub menu_open: Option<bool>,
}

struct MapState {
    agent: Option<SharedString>,
    view: ContextView,
    menu_open: bool,
    hovered_id: Option<SharedString>,
    pinned_id: Option<SharedString>,
    measured_width: Cell<Pixels>,
    focus_handle: FocusHandle,
}

impl MapState {
    fn new(
        initial_agent: Option<SharedString>,
        initial_view: ContextView,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            agent: initial_agent,
            view: initial_view,
            menu_open: false,
            hovered_id: None,
            pinned_id: None,
            measured_width: Cell::new(px(0.)),
            focus_handle: cx.focus_handle().tab_stop(false),
        }
    }
}

/// Living treemap showing what fills an agent's context window.
#[derive(IntoElement)]
pub struct ContextMap {
    id: ElementId,
    blocks: Vec<ContextBlock>,
    limit: f64,
    model: Option<SharedString>,
    model_icon: Option<ContextIcon>,
    agents: Vec<ContextAgent>,
    agent: Option<SharedString>,
    on_agent_change: Option<AgentChangeHandler>,
    /// `None` = omitted (no footer), `Some(None)` = `compaction={null}` ("Not compacted yet"),
    /// `Some(Some(c))` = compacted with Before | After toggle & summary footer.
    compaction: Option<Option<ContextCompaction>>,
    view: Option<ContextView>,
    default_view: ContextView,
    on_view_change: Option<ViewChangeHandler>,
    status: Option<SharedString>,
    on_select: Option<SelectHandler>,
    title: SharedString,
    width: Option<Pixels>,
    pin: Option<ContextMapPin>,
}

impl ContextMap {
    pub fn new(
        id: impl Into<ElementId>,
        blocks: impl IntoIterator<Item = ContextBlock>,
        limit: f64,
    ) -> Self {
        Self {
            id: id.into(),
            blocks: blocks.into_iter().collect(),
            limit: if limit.is_finite() && limit > 0.0 {
                limit
            } else {
                1.0
            },
            model: None,
            model_icon: None,
            agents: Vec::new(),
            agent: None,
            on_agent_change: None,
            compaction: None,
            view: None,
            default_view: ContextView::After,
            on_view_change: None,
            status: None,
            on_select: None,
            title: "Context".into(),
            width: None,
            pin: None,
        }
    }

    pub fn model(mut self, model: impl Into<SharedString>) -> Self {
        self.model = Some(model.into());
        self
    }

    pub fn model_icon(mut self, icon: impl Into<ContextIcon>) -> Self {
        self.model_icon = Some(icon.into());
        self
    }

    pub fn agents(mut self, agents: impl IntoIterator<Item = ContextAgent>) -> Self {
        self.agents = agents.into_iter().collect();
        self
    }

    pub fn agent(mut self, id: impl Into<SharedString>) -> Self {
        self.agent = Some(id.into());
        self
    }

    pub fn on_agent_change(
        mut self,
        handler: impl Fn(&str, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_agent_change = Some(Rc::new(handler));
        self
    }

    /// Pass `Some(compaction)` for Before/After comparison, or `None` for the
    /// `"Not compacted yet"` footer state (`compaction={null}` in React).
    pub fn compaction(mut self, compaction: Option<ContextCompaction>) -> Self {
        self.compaction = Some(compaction);
        self
    }

    pub fn view(mut self, view: ContextView) -> Self {
        self.view = Some(view);
        self
    }

    pub fn default_view(mut self, view: ContextView) -> Self {
        self.default_view = view;
        self
    }

    pub fn on_view_change(
        mut self,
        handler: impl Fn(ContextView, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_view_change = Some(Rc::new(handler));
        self
    }

    pub fn status(mut self, status: impl Into<SharedString>) -> Self {
        self.status = Some(status.into());
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(Option<&ContextBlock>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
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

    #[doc(hidden)]
    pub fn pin(mut self, pin: ContextMapPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn render_icon(icon: &ContextIcon, size_px: Pixels, color: Hsla) -> AnyElement {
    match icon {
        ContextIcon::Svg(path) => svg()
            .path(path.clone())
            .size(size_px)
            .text_color(color)
            .into_any_element(),
        ContextIcon::Text(t) => div()
            .text_size(size_px * 0.78)
            .line_height(size_px)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(color)
            .child(t.clone())
            .into_any_element(),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_tooltip(
    block: Option<&ContextBlock>,
    free_tokens: f64,
    limit: f64,
    tile: Rect,
    area_w: f32,
    area_h: f32,
    fate: Option<ContextFate>,
    tnum_font: &gpui_kit::Font,
    look: &Look,
) -> AnyElement {
    let tokens = block.map_or(free_tokens, |b| b.tokens);
    let pct = ((tokens / limit.max(1.0)) * 100.0).round() as u64;

    let (lead_el, label_str, meta_str): (AnyElement, SharedString, String) = match block {
        Some(b) => {
            let kp = look.kind(b.kind);
            let lead = if let Some(ic) = &b.icon {
                render_icon(ic, px(14.), kp.ink)
            } else {
                div()
                    .flex_none()
                    .size(px(10.))
                    .rounded(px(3.))
                    .bg(kp.bg)
                    .border_1()
                    .border_color(kp.edge)
                    .into_any_element()
            };
            let meta = format!(
                "{} · {} tokens · {pct}%",
                b.kind.label(),
                format_grouped(b.tokens.round() as u64)
            );
            (lead, b.label.clone(), meta)
        }
        None => {
            let lead = div()
                .flex_none()
                .size(px(10.))
                .rounded(px(3.))
                .border_1()
                .border_color(look.free_edge)
                .into_any_element();
            let meta = format!(
                "Available · {} tokens · {pct}%",
                format_grouped(free_tokens.round() as u64)
            );
            (lead, "Free".into(), meta)
        }
    };

    let mut card = div()
        .id("context-map-tooltip")
        .role(Role::Tooltip)
        .w(px(280.))
        .max_w(px(320.))
        .pt(px(10.))
        .px(px(14.))
        .pb(px(11.))
        .rounded(px(14.))
        .bg(look.card)
        .shadow(look.pop_shadow.clone())
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(lead_el)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(look.ink)
                        .child(label_str),
                ),
        )
        .child(
            div()
                .mt(px(2.))
                .font(tnum_font.clone())
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(look.muted)
                .child(meta_str),
        );

    if let Some(detail) = block.and_then(|b| b.detail.as_ref()) {
        card = card.child(
            div()
                .mt(px(5.))
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(look.text)
                .child(detail.clone()),
        );
    }

    if let Some(f) = fate {
        let (msg, col) = match f {
            ContextFate::Kept => ("Kept after compaction", look.muted),
            ContextFate::Summarized => (
                "Summarized during compaction",
                look.kind(ContextKind::Summary).ink,
            ),
            ContextFate::Dropped => ("Dropped during compaction", look.full),
        };
        card = card.child(
            div()
                .mt(px(5.))
                .text_size(px(11.5))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(col)
                .child(msg),
        );
    }

    if let Some(items) = block.map(|b| &b.items).filter(|items| !items.is_empty()) {
        let mut display: Vec<(Option<&ContextIcon>, SharedString)> = Vec::new();
        if items.len() > 12 {
            for it in items.iter().take(11) {
                display.push((it.icon.as_ref(), it.label.clone()));
            }
            display.push((None, format!("+{} more", items.len() - 11).into()));
        } else {
            for it in items {
                display.push((it.icon.as_ref(), it.label.clone()));
            }
        }

        let mut grid = div()
            .mt(px(8.))
            .pt(px(7.))
            .border_t_1()
            .border_color(look.line)
            .flex()
            .flex_col()
            .gap(px(4.));

        for pair in display.chunks(2) {
            let mut row = div().w_full().flex().items_center().gap(px(8.));
            for (ic, lbl) in pair {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .when_some(*ic, |d, icon| {
                            d.child(render_icon(icon, px(12.), look.muted))
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(11.5))
                                .line_height(px(16.))
                                .text_color(look.text)
                                .child(lbl.clone()),
                        ),
                );
            }
            if pair.len() == 1 {
                row = row.child(div().flex_1());
            }
            grid = grid.child(row);
        }
        card = card.child(grid);
    }

    // Clamp horizontally within area; place above tile when room above > room below
    let tip_w = 280.0f32.min((area_w - 12.0).max(160.0));
    let left_x = (tile.x + tile.w * 0.5 - tip_w * 0.5).clamp(6.0, (area_w - tip_w - 6.0).max(6.0));
    let room_above = tile.y;
    let room_below = (area_h - (tile.y + tile.h)).max(0.0);
    let place_above = room_above >= 120.0 || room_above > room_below;

    let anchor = if place_above {
        div()
            .absolute()
            .left(px(left_x))
            .bottom(px((area_h - tile.y + 8.0).max(6.0)))
            .child(card)
    } else {
        div()
            .absolute()
            .left(px(left_x))
            .top(px(tile.y + tile.h + 8.0))
            .child(card)
    };

    deferred(anchor).with_priority(2).into_any_element()
}

impl RenderOnce for ContextMap {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);

        let initial_agent = self
            .agent
            .clone()
            .or_else(|| self.agents.first().map(|a| a.id.clone()));

        let state: Entity<MapState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                MapState::new(initial_agent, self.default_view, cx)
            });

        let (inner_agent, inner_view, inner_menu_open, hovered_id, pinned_id, measured_w, focus) = {
            let s = state.read(cx);
            (
                s.agent.clone(),
                s.view,
                s.menu_open,
                s.hovered_id.clone(),
                s.pinned_id.clone(),
                s.measured_width.get(),
                s.focus_handle.clone(),
            )
        };

        let active_agent_id = self.agent.clone().or(inner_agent);
        let active_agent = active_agent_id
            .as_ref()
            .and_then(|id| self.agents.iter().find(|a| &a.id == id))
            .or_else(|| self.agents.first());

        let effective_limit = active_agent
            .and_then(|a| a.limit)
            .unwrap_or(self.limit)
            .max(1.0);

        let compaction_data = self.compaction.as_ref().and_then(|c| c.as_ref());
        let has_compaction = compaction_data.is_some();
        let active_view = if has_compaction {
            self.view.unwrap_or(inner_view)
        } else {
            ContextView::After
        };
        let is_before = has_compaction && active_view == ContextView::Before;
        let menu_open = pin
            .as_ref()
            .and_then(|p| p.menu_open)
            .unwrap_or(inner_menu_open);

        let spinner_phase = if self.status.is_none() || reduce_motion {
            0.0
        } else if let Some(at) = frozen {
            ((at.as_secs_f32() * 1000.0) % SPINNER_PERIOD_MS) / SPINNER_PERIOD_MS
        } else {
            window.request_animation_frame();
            ((shared_epoch().elapsed().as_secs_f32() * 1000.0) % SPINNER_PERIOD_MS)
                / SPINNER_PERIOD_MS
        };

        let container_w = self
            .width
            .map(|w| w.as_f32())
            .filter(|w| *w > 1.0)
            .or_else(|| {
                let mw = measured_w.as_f32();
                (mw > 1.0).then_some(mw)
            })
            .unwrap_or(640.0);
        let is_narrow = container_w <= NARROW_BP;
        let area_w = (container_w - 8.0).max(40.0);
        let area_h = if is_narrow {
            AREA_HEIGHT_NARROW
        } else {
            AREA_HEIGHT_WIDE
        };

        let display_blocks: &[ContextBlock] = if is_before {
            compaction_data.map_or(&self.blocks, |c| &c.before)
        } else {
            &self.blocks
        };

        let used_tokens: f64 = display_blocks
            .iter()
            .map(|b| if b.tokens > 0.0 { b.tokens } else { 0.0 })
            .sum();
        let free_tokens = (effective_limit - used_tokens).max(0.0);
        let fill_ratio = used_tokens / effective_limit;
        let fill_pct = (fill_ratio * 100.0).round() as u64;
        let fill_level = classify_fill(fill_ratio);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Build treemap input preserving block order
        let mut map_items: Vec<(SharedString, f64)> = display_blocks
            .iter()
            .filter(|b| b.tokens > 0.0)
            .map(|b| (b.id.clone(), b.tokens))
            .collect();
        if free_tokens > 0.5 {
            map_items.push((SharedString::from(FREE_ID), free_tokens));
        }

        let inner_rect = Rect {
            x: AREA_PAD,
            y: AREA_PAD,
            w: (area_w - AREA_PAD * 2.0).max(0.0),
            h: (area_h - AREA_PAD * 2.0).max(0.0),
        };
        let rects = layout_treemap(&map_items, inner_rect);

        let active_tile_id: Option<SharedString> = pin
            .as_ref()
            .and_then(|p| p.active_block.clone())
            .or_else(|| hovered_id.clone())
            .or_else(|| pinned_id.clone());

        // ---- Header Bar ----
        let model_or_switcher: Option<AnyElement> = if !self.agents.is_empty() {
            let cur = active_agent.expect("non-empty agents");
            let st_tog = state.clone();
            let chev_col = look.muted;
            let trigger = div()
                .id(ElementId::from((self.id.clone(), "agent-trigger")))
                .role(Role::Button)
                .aria_label(SharedString::from(format!("Switch agent: {}", cur.name)))
                .test_support()
                .h(px(24.))
                .px(px(8.))
                .rounded_full()
                .bg(look.card)
                .shadow(look.pill_shadow.clone())
                .cursor(CursorStyle::PointingHand)
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, _, cx| {
                    st_tog.update(cx, |s, cx| {
                        s.menu_open = !s.menu_open;
                        cx.notify();
                    });
                })
                .when_some(cur.icon.as_ref(), |d, ic| {
                    d.child(render_icon(ic, px(12.), look.ink))
                })
                .child(div().whitespace_nowrap().child(cur.name.clone()))
                .when_some(
                    (!is_narrow).then_some(cur.model.as_ref()).flatten(),
                    |d, m| {
                        d.child(
                            div()
                                .whitespace_nowrap()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(look.muted)
                                .child(m.clone()),
                        )
                    },
                )
                .child(
                    div().flex_none().size(px(11.)).child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                paint_chevron(bounds, menu_open, chev_col, window);
                            },
                        )
                        .size_full(),
                    ),
                );

            let dropdown = menu_open.then(|| {
                let controlled_agent = self.agent.is_some();
                let mut list = div()
                    .id(ElementId::from((self.id.clone(), "agent-menu")))
                    .role(Role::Menu)
                    .aria_label("Agents")
                    .test_support()
                    .w(px(MENU_WIDTH))
                    .max_h(px(280.))
                    .overflow_y_scroll()
                    .p(px(4.))
                    .rounded(px(14.))
                    .bg(look.card)
                    .shadow(look.pop_shadow.clone())
                    .flex()
                    .flex_col()
                    .gap(px(2.));

                for ag in &self.agents {
                    let is_cur = ag.id == cur.id;
                    let st_pick = state.clone();
                    let aid = ag.id.clone();
                    let on_ag = self.on_agent_change.clone();
                    let hover_bg = look.hover;
                    let check_col = look.ink;

                    let sub_line: Option<String> = match (&ag.model, ag.limit) {
                        (Some(m), Some(lim)) => Some(format!("{m} · {}", format_tokens(lim))),
                        (Some(m), None) => Some(m.to_string()),
                        (None, Some(lim)) => Some(format!("{} window", format_tokens(lim))),
                        (None, None) => None,
                    };

                    list = list.child(
                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("ag-opt-{}", ag.id),
                            )))
                            .role(Role::MenuItemRadio)
                            .aria_label(ag.name.clone())
                            .test_support()
                            .flex_none()
                            .w_full()
                            .min_h(px(36.))
                            .px(px(8.))
                            .py(px(6.))
                            .rounded(px(9.))
                            .cursor(CursorStyle::PointingHand)
                            .when(is_cur, |d| d.bg(hover_bg))
                            .hover(move |s| s.bg(hover_bg))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                st_pick.update(cx, |s, cx| {
                                    if !controlled_agent {
                                        s.agent = Some(aid.clone());
                                    }
                                    s.menu_open = false;
                                    s.pinned_id = None;
                                    cx.notify();
                                });
                                if let Some(cb) = &on_ag {
                                    cb(aid.as_ref(), window, cx);
                                }
                            })
                            .when_some(ag.icon.as_ref(), |d, ic| {
                                d.child(render_icon(ic, px(14.), look.ink))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_size(px(13.))
                                            .line_height(px(17.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .child(ag.name.clone()),
                                    )
                                    .when_some(sub_line, |d, sub| {
                                        d.child(
                                            div()
                                                .font(tnum_font.clone())
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(11.5))
                                                .line_height(px(15.))
                                                .text_color(look.muted)
                                                .child(sub),
                                        )
                                    }),
                            )
                            .when(is_cur, |d| {
                                d.child(
                                    div().flex_none().size(px(14.)).child(
                                        canvas(
                                            |_, _, _| {},
                                            move |bounds, (), window, _| {
                                                paint_check(bounds, check_col, window);
                                            },
                                        )
                                        .size_full(),
                                    ),
                                )
                            }),
                    );
                }

                let st_out = state.clone();
                deferred(
                    div()
                        .absolute()
                        .top(relative(1.0))
                        .left_0()
                        .mt(px(6.))
                        .on_mouse_down_out(move |_, _, cx| {
                            st_out.update(cx, |s, cx| {
                                if s.menu_open {
                                    s.menu_open = false;
                                    cx.notify();
                                }
                            });
                        })
                        .child(list),
                )
                .with_priority(3)
            });

            Some(
                div()
                    .relative()
                    .child(trigger)
                    .when_some(dropdown, |d, m| d.child(m))
                    .into_any_element(),
            )
        } else {
            self.model.as_ref().map(|model_name| {
                div()
                    .h(px(24.))
                    .px(px(8.))
                    .rounded_full()
                    .bg(look.card)
                    .shadow(look.pill_shadow.clone())
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.text)
                    .when_some(self.model_icon.as_ref(), |d, ic| {
                        d.child(render_icon(ic, px(12.), look.text))
                    })
                    .child(div().whitespace_nowrap().child(model_name.clone()))
                    .into_any_element()
            })
        };

        let status_pill = self.status.as_ref().map(|st| {
            let sum_pal = look.kind(ContextKind::Summary);
            let sp_col = sum_pal.ink;
            div()
                .h(px(24.))
                .px(px(8.))
                .rounded_full()
                .bg(sum_pal.bg)
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(sum_pal.ink)
                .child(
                    div().flex_none().size(px(12.)).child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                paint_spoke_spinner(bounds, sp_col, spinner_phase, window);
                            },
                        )
                        .size_full(),
                    ),
                )
                .child(div().whitespace_nowrap().child(st.clone()))
        });

        let view_toggle = has_compaction.then(|| {
            let controlled_view = self.view.is_some();
            let make_tab = |v: ContextView, lbl: &'static str| {
                let is_sel = active_view == v;
                let st_v = state.clone();
                let on_v = self.on_view_change.clone();
                div()
                    .id(ElementId::from((self.id.clone(), format!("view-{lbl}"))))
                    .role(Role::Tab)
                    .aria_label(lbl)
                    .test_support()
                    .h(px(20.))
                    .px(px(8.))
                    .rounded_full()
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(11.5))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_sel { look.ink } else { look.muted })
                    .when(is_sel, |d| d.bg(look.card).shadow(look.pill_shadow.clone()))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if !controlled_view {
                            st_v.update(cx, |s, cx| {
                                s.view = v;
                                s.pinned_id = None;
                                s.hovered_id = None;
                                cx.notify();
                            });
                        }
                        if v != active_view
                            && let Some(cb) = &on_v
                        {
                            cb(v, window, cx);
                        }
                    })
                    .child(lbl)
            };

            div()
                .id(ElementId::from((self.id.clone(), "view-tabs")))
                .role(Role::TabList)
                .p(px(2.))
                .rounded_full()
                .bg(look.hover)
                .flex()
                .items_center()
                .gap(px(1.))
                .child(make_tab(ContextView::Before, "Before"))
                .child(make_tab(ContextView::After, "After"))
        });

        let (pct_bg, pct_fg, pct_shadow) = match fill_level {
            FillLevel::Full => (look.full_bg, look.full, None),
            FillLevel::High => (look.high_bg, look.high, None),
            FillLevel::Normal => (look.card, look.text, Some(look.pill_shadow.clone())),
        };

        let pct_badge = div()
            .flex_none()
            .min_w(px(44.))
            .h(px(24.))
            .px(px(8.))
            .rounded_full()
            .bg(pct_bg)
            .when_some(pct_shadow, |d, sh| d.shadow(sh))
            .flex()
            .items_center()
            .justify_center()
            .font(tnum_font.clone())
            .text_size(px(12.5))
            .line_height(px(16.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(pct_fg)
            .child(format!("{fill_pct}%"));

        let header = div()
            .pt(px(10.))
            .px(px(12.))
            .pb(px(12.))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_x(px(8.))
            .gap_y(px(6.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(self.title.clone()),
                    )
                    .when_some(model_or_switcher, |d, el| d.child(el))
                    .when_some(status_pill, |d, el| d.child(el)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .when_some(view_toggle, |d, el| d.child(el))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .font(tnum_font.clone())
                            .text_size(px(12.5))
                            .line_height(px(18.))
                            .whitespace_nowrap()
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(format_tokens(used_tokens)),
                            )
                            .child(
                                div()
                                    .text_color(look.muted)
                                    .child(format!(" / {}", format_tokens(effective_limit))),
                            ),
                    )
                    .child(pct_badge),
            );

        // ---- Treemap Area ----
        let mut area = div()
            .relative()
            .w_full()
            .h(px(area_h))
            .rounded(px(16.))
            .bg(look.panel)
            .shadow(look.area_shadow.clone());

        let has_active = active_tile_id.is_some();
        let half_gap = TILE_GAP * 0.5;

        for block in display_blocks.iter().filter(|b| b.tokens > 0.0) {
            let Some(&raw_r) = rects.get(&block.id) else {
                continue;
            };
            let tx = raw_r.x + half_gap;
            let ty = raw_r.y + half_gap;
            let tw = (raw_r.w - TILE_GAP).max(0.0);
            let th = (raw_r.h - TILE_GAP).max(0.0);
            if tw <= 0.5 || th <= 0.5 {
                continue;
            }
            let radius = 9.0f32.min(tw * 0.25).min(th * 0.25).max(0.0);
            let fate = is_before.then(|| compaction_data.unwrap().fate_of(&block.id));
            let is_summarized = fate == Some(ContextFate::Summarized);
            let is_dropped = fate == Some(ContextFate::Dropped);
            let is_pinned = pinned_id.as_ref() == Some(&block.id);
            let is_active = active_tile_id.as_ref() == Some(&block.id);

            let base_pal = look.kind(block.kind);
            let (bg, edge, ink) = if is_dropped {
                (
                    Look::desaturate(base_pal.bg),
                    Look::desaturate(base_pal.edge),
                    Look::desaturate(base_pal.ink),
                )
            } else {
                (base_pal.bg, base_pal.edge, base_pal.ink)
            };

            let mut tile_opacity = if is_dropped { 0.42 } else { 1.0 };
            if has_active && !is_active {
                tile_opacity *= 0.55;
            }

            let show_name = tw >= 54.0 && th >= 28.0;
            let show_tokens = show_name && th >= 44.0;
            let show_kind = show_tokens && tw >= 120.0;
            let show_squeeze = is_summarized && tw >= 40.0 && th >= 28.0;

            let sub_text = if show_kind {
                let suffix = match fate {
                    Some(f) => f.tag(),
                    None => block.kind.label(),
                };
                format!("{} · {suffix}", format_tokens(block.tokens))
            } else {
                format_tokens(block.tokens)
            };

            let ink_sub = Hsla {
                a: ink.a * 0.7,
                ..ink
            };

            let st_h = state.clone();
            let st_c = state.clone();
            let bid_h = block.id.clone();
            let bid_c = block.id.clone();
            let block_c = block.clone();
            let on_sel = self.on_select.clone();

            let dashed_overlay = (is_summarized && !is_pinned).then(|| {
                let dash_col = Look::dashed_summarized_color(ink);
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        paint_dashed_rounded_rect(bounds, radius, 1.5, 5.0, 3.5, dash_col, window);
                    },
                )
                .absolute()
                .inset_0()
            });

            let squeeze_badge = show_squeeze.then(|| {
                let badge_bg = Hsla { a: 0.10, ..ink };
                div()
                    .absolute()
                    .top(px(5.))
                    .right(px(5.))
                    .size(px(18.))
                    .rounded(px(5.))
                    .bg(badge_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div().size(px(12.)).child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    paint_squeeze_arrows(bounds, ink, window);
                                },
                            )
                            .size_full(),
                        ),
                    )
            });

            let mut tile = div()
                .id(ElementId::from((
                    self.id.clone(),
                    format!("blk-{}", block.id),
                )))
                .role(Role::Button)
                .aria_label(SharedString::from(format!(
                    "{} ({})",
                    block.label,
                    format_tokens(block.tokens)
                )))
                .test_support()
                .absolute()
                .left(px(tx))
                .top(px(ty))
                .w(px(tw))
                .h(px(th))
                .rounded(px(radius))
                .bg(bg)
                .opacity(tile_opacity)
                .overflow_hidden()
                .cursor(CursorStyle::PointingHand)
                .when(is_pinned, |d| d.border(px(1.5)).border_color(ink))
                .when(!is_pinned && !is_summarized, |d| {
                    d.border_1().border_color(edge)
                })
                .on_hover(move |hovered, _, cx| {
                    st_h.update(cx, |s, cx| {
                        let next = if *hovered {
                            Some(bid_h.clone())
                        } else if s.hovered_id.as_ref() == Some(&bid_h) {
                            None
                        } else {
                            s.hovered_id.clone()
                        };
                        if s.hovered_id != next {
                            s.hovered_id = next;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    let was_pinned = st_c.read(cx).pinned_id.as_ref() == Some(&bid_c);
                    let next_pin = if was_pinned {
                        None
                    } else {
                        Some(bid_c.clone())
                    };
                    st_c.update(cx, |s, cx| {
                        s.pinned_id = next_pin.clone();
                        cx.notify();
                    });
                    if let Some(cb) = &on_sel {
                        if next_pin.is_some() {
                            cb(Some(&block_c), window, cx);
                        } else {
                            cb(None, window, cx);
                        }
                    }
                })
                .when_some(dashed_overlay, |d, el| d.child(el))
                .when_some(squeeze_badge, |d, el| d.child(el));

            if show_name {
                let pr = if show_squeeze { px(26.) } else { px(9.) };
                tile = tile.child(
                    div()
                        .size_full()
                        .pt(px(6.))
                        .pb(px(6.))
                        .pl(px(9.))
                        .pr(pr)
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(13.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(ink)
                                .when(is_dropped, |d| d.line_through())
                                .child(block.label.clone()),
                        )
                        .when(show_tokens, |d| {
                            d.child(
                                div()
                                    .font(tnum_font.clone())
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(12.5))
                                    .line_height(px(17.))
                                    .text_color(ink_sub)
                                    .child(sub_text),
                            )
                        }),
                );
            }

            area = area.child(tile);
        }

        // Free space tile
        let free_key = SharedString::from(FREE_ID);
        if let Some(&raw_r) = rects.get(&free_key) {
            let tx = raw_r.x + half_gap;
            let ty = raw_r.y + half_gap;
            let tw = (raw_r.w - TILE_GAP).max(0.0);
            let th = (raw_r.h - TILE_GAP).max(0.0);
            if tw > 0.5 && th > 0.5 {
                let radius = 9.0f32.min(tw * 0.25).min(th * 0.25).max(0.0);
                let is_active = active_tile_id.as_ref() == Some(&free_key);
                let tile_opacity = if has_active && !is_active { 0.55 } else { 1.0 };
                let show_name = tw >= 54.0 && th >= 28.0;
                let show_tokens = show_name && th >= 44.0;

                let hatch_col = look.free_hatch;
                let edge_col = look.free_edge;
                let st_h = state.clone();
                let st_c = state.clone();
                let fk_h = free_key.clone();
                let on_sel = self.on_select.clone();

                let mut free_tile = div()
                    .id(ElementId::from((self.id.clone(), "blk-free")))
                    .role(Role::Button)
                    .aria_label(SharedString::from(format!(
                        "Free ({})",
                        format_tokens(free_tokens)
                    )))
                    .test_support()
                    .absolute()
                    .left(px(tx))
                    .top(px(ty))
                    .w(px(tw))
                    .h(px(th))
                    .rounded(px(radius))
                    .opacity(tile_opacity)
                    .overflow_hidden()
                    .on_hover(move |hovered, _, cx| {
                        st_h.update(cx, |s, cx| {
                            let next = if *hovered {
                                Some(fk_h.clone())
                            } else if s.hovered_id.as_ref() == Some(&fk_h) {
                                None
                            } else {
                                s.hovered_id.clone()
                            };
                            if s.hovered_id != next {
                                s.hovered_id = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let had_pin = st_c.read(cx).pinned_id.is_some();
                        if had_pin {
                            st_c.update(cx, |s, cx| {
                                s.pinned_id = None;
                                cx.notify();
                            });
                            if let Some(cb) = &on_sel {
                                cb(None, window, cx);
                            }
                        }
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                paint_diagonal_hatch(bounds, radius, 7.0, 1.0, hatch_col, window);
                                paint_dashed_rounded_rect(
                                    bounds, radius, 1.5, 5.0, 3.5, edge_col, window,
                                );
                            },
                        )
                        .absolute()
                        .inset_0(),
                    );

                if show_name {
                    free_tile = free_tile.child(
                        div()
                            .size_full()
                            .py(px(6.))
                            .px(px(9.))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.))
                                    .line_height(px(17.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.muted)
                                    .child("Free"),
                            )
                            .when(show_tokens, |d| {
                                d.child(
                                    div()
                                        .font(tnum_font.clone())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis()
                                        .text_size(px(12.5))
                                        .line_height(px(17.))
                                        .text_color(look.faint)
                                        .child(format_tokens(free_tokens)),
                                )
                            }),
                    );
                }

                area = area.child(free_tile);
            }
        }

        // Hover / pinned tooltip
        if let Some(tid) = &active_tile_id
            && let Some(&raw_r) = rects.get(tid)
        {
            let tile_rect = Rect {
                x: raw_r.x + half_gap,
                y: raw_r.y + half_gap,
                w: (raw_r.w - TILE_GAP).max(0.0),
                h: (raw_r.h - TILE_GAP).max(0.0),
            };
            let active_blk = if tid.as_ref() == FREE_ID {
                None
            } else {
                display_blocks.iter().find(|b| &b.id == tid)
            };
            let fate = if is_before {
                active_blk.map(|b| compaction_data.unwrap().fate_of(&b.id))
            } else {
                None
            };
            area = area.child(render_tooltip(
                active_blk,
                free_tokens,
                effective_limit,
                tile_rect,
                area_w,
                area_h,
                fate,
                &tnum_font,
                &look,
            ));
        }

        // ---- Footer Row ----
        let footer: Option<AnyElement> = match &self.compaction {
            None => None,
            Some(None) => Some(
                div()
                    .pt(px(8.))
                    .px(px(12.))
                    .pb(px(6.))
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(look.muted)
                    .child("Not compacted yet – once it is, compare before and after here.")
                    .into_any_element(),
            ),
            Some(Some(comp)) => {
                let before_total: f64 = comp.before.iter().map(|b| b.tokens.max(0.0)).sum();
                let after_total: f64 = self.blocks.iter().map(|b| b.tokens.max(0.0)).sum();
                let drop_set: HashSet<&str> =
                    comp.dropped.iter().map(SharedString::as_ref).collect();
                let sum_set: HashSet<&str> =
                    comp.summarized.iter().map(SharedString::as_ref).collect();

                let (mut kept_n, mut kept_tok) = (0usize, 0.0f64);
                let (mut sum_n, mut sum_tok_before) = (0usize, 0.0f64);
                let (mut drop_n, mut drop_tok) = (0usize, 0.0f64);
                for b in &comp.before {
                    let t = b.tokens.max(0.0);
                    if drop_set.contains(b.id.as_ref()) {
                        drop_n += 1;
                        drop_tok += t;
                    } else if sum_set.contains(b.id.as_ref()) {
                        sum_n += 1;
                        sum_tok_before += t;
                    } else {
                        kept_n += 1;
                        kept_tok += t;
                    }
                }

                let summary_after_tok: f64 = comp
                    .summary
                    .as_deref()
                    .and_then(|sid| self.blocks.iter().find(|b| b.id.as_ref() == sid))
                    .or_else(|| self.blocks.iter().find(|b| b.kind == ContextKind::Summary))
                    .map_or(0.0, |b| b.tokens.max(0.0));

                let mut chips = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(px(10.))
                    .gap_y(px(4.))
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(look.muted);

                if kept_n > 0 {
                    chips = chips.child(format!("{kept_n} kept · {}", format_tokens(kept_tok)));
                }
                if sum_n > 0 {
                    let label = if summary_after_tok > 0.0 {
                        format!(
                            "{sum_n} summarized · {} into {}",
                            format_tokens(sum_tok_before),
                            format_tokens(summary_after_tok)
                        )
                    } else {
                        format!("{sum_n} summarized · {}", format_tokens(sum_tok_before))
                    };
                    chips = chips.child(label);
                }
                if drop_n > 0 {
                    chips = chips.child(format!("{drop_n} dropped · {}", format_tokens(drop_tok)));
                }

                Some(
                    div()
                        .pt(px(8.))
                        .px(px(12.))
                        .pb(px(6.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap_x(px(12.))
                        .gap_y(px(4.))
                        .child(
                            div()
                                .font(tnum_font.clone())
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .whitespace_nowrap()
                                .child(format!(
                                    "{} → {}",
                                    format_tokens(before_total),
                                    format_tokens(after_total)
                                )),
                        )
                        .child(chips)
                        .into_any_element(),
                )
            }
        };

        let st_w = state.clone();
        let st_key = state.clone();

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.title)
            .test_support()
            .track_focus(&focus)
            .relative()
            .font_family(theme.font_family)
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .flex()
            .flex_col()
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if ev.keystroke.key == "escape" {
                    st_key.update(cx, |s, cx| {
                        if s.menu_open || s.pinned_id.is_some() {
                            s.menu_open = false;
                            s.pinned_id = None;
                            cx.notify();
                        }
                    });
                }
            })
            .child(header)
            .child(area)
            .when_some(footer, |d, el| d.child(el))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.measured_width.get() - w).abs() > px(1.) {
                            s.measured_width.set(w);
                            let st_n = st_w.clone();
                            window.on_next_frame(move |_, cx| {
                                st_n.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .into_any_element()
    }
}
