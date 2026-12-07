//! riff-uiux `ThinkingState`: collapsible AI working panel with a live timer,
//! searched sources with favicons/tooltips and `+N more` expansion, and
//! thinking steps revealed one by one.

mod style;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::base::Easing;
use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, CursorStyle, ElementId, Entity, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, ParentElement as _,
    PathBuilder, Pixels, Point, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, TextRun, Window, canvas, div, font, point,
    prelude::FluentBuilder as _, px, svg,
};

use crate::paint::{format_grouped, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use crate::tooltip::Tooltip;
use style::{
    BODY_FONT_SIZE, BODY_LINE_HEIGHT, CHIP_FONT_SIZE, CHIP_HEIGHT, CHIP_LINE_HEIGHT, DOT_SIZE,
    FAVICON_RADIUS, FAVICON_SIZE, HEAD_FONT_SIZE, HEAD_LINE_HEIGHT, ICON_SIZE, Look, MAX_WIDTH,
    NODE_HEIGHT, NODE_WIDTH,
};

const INITIAL_DELAY_MS: u64 = 700;
const SOURCE_STAGGER_MS: u64 = 160;
const MAX_STAGGERED_SOURCES: usize = 12;
const DEFAULT_STEP_MS: u64 = 1300;
const LOOP_PAUSE_MS: u64 = 4000;
const SWEEP_PERIOD_MS: f32 = 1600.;
const PULSE_PERIOD_MS: f32 = 1200.;

pub type DoneHandler = Rc<dyn Fn(u64, &mut Window, &mut App) + 'static>;
pub type SourceClickHandler = Rc<dyn Fn(&str, &mut Window, &mut App) + 'static>;

/// Icon rendered inside a [`ThinkingSource`] chip's 18×18 favicon slot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThinkingSourceIcon {
    /// Bundled SVG asset path (e.g. `"icons/globe.svg"`).
    Svg(SharedString),
    /// Colored badge with a short text mark (1–2 characters).
    Monogram {
        bg: u32,
        fg: u32,
        text: SharedString,
    },
}

/// One searched source pill inside a [`ThinkingStep::Search`] step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThinkingSource {
    pub label: SharedString,
    pub icon: Option<ThinkingSourceIcon>,
    pub href: Option<SharedString>,
    pub tooltip: Option<SharedString>,
}

impl ThinkingSource {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            icon: None,
            href: None,
            tooltip: None,
        }
    }

    pub fn icon_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.icon = Some(ThinkingSourceIcon::Svg(path.into()));
        self
    }

    pub fn icon_monogram(mut self, bg: u32, fg: u32, text: impl Into<SharedString>) -> Self {
        self.icon = Some(ThinkingSourceIcon::Monogram {
            bg,
            fg,
            text: text.into(),
        });
        self
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    fn effective_tooltip(&self) -> Option<SharedString> {
        if let Some(tip) = &self.tooltip {
            return Some(tip.clone());
        }
        self.href.as_ref().map(|url| {
            let stripped = url
                .as_ref()
                .strip_prefix("https://")
                .or_else(|| url.as_ref().strip_prefix("http://"))
                .unwrap_or(url.as_ref());
            SharedString::from(stripped.to_owned())
        })
    }
}

/// A step displayed inside [`ThinkingState`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThinkingStep {
    Search {
        label: SharedString,
        active_label: Option<SharedString>,
        sources: Vec<ThinkingSource>,
        more_sources: Vec<ThinkingSource>,
    },
    Step {
        label: SharedString,
    },
}

impl ThinkingStep {
    pub fn step(label: impl Into<SharedString>) -> Self {
        Self::Step {
            label: label.into(),
        }
    }

    pub fn search(
        label: impl Into<SharedString>,
        sources: impl IntoIterator<Item = ThinkingSource>,
    ) -> Self {
        Self::Search {
            label: label.into(),
            active_label: None,
            sources: sources.into_iter().collect(),
            more_sources: Vec::new(),
        }
    }

    pub fn active_label(mut self, label: impl Into<SharedString>) -> Self {
        if let Self::Search { active_label, .. } = &mut self {
            *active_label = Some(label.into());
        }
        self
    }

    pub fn more_sources(mut self, more: impl IntoIterator<Item = ThinkingSource>) -> Self {
        if let Self::Search { more_sources, .. } = &mut self {
            *more_sources = more.into_iter().collect();
        }
        self
    }
}

/// Formats elapsed seconds matching `thinking-state.tsx`'s `c(e)`:
/// `0s`, `1m 05s`, `2h 05m`, `3d 4h`.
pub fn format_duration(seconds: u64) -> String {
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let m = seconds / 60;
    if m < 60 {
        return format!("{m}m {:02}s", seconds % 60);
    }
    let h = m / 60;
    if h < 24 {
        format!("{h}h {:02}m", m % 60)
    } else {
        format!("{}d {}h", h / 24, h % 24)
    }
}

/// Pinned visual/state overrides for stories and deterministic tests.
#[derive(Clone, Debug, Default)]
pub struct ThinkingStatePin {
    pub revealed: Option<usize>,
    pub done: Option<bool>,
    pub elapsed_secs: Option<u64>,
    pub open: Option<bool>,
    pub expanded_more: Vec<usize>,
    pub head_hovered: bool,
    pub head_focused: bool,
    pub freeze: Option<Duration>,
}

struct State {
    started: Instant,
    revealed: usize,
    done: bool,
    took_secs: u64,
    open: bool,
    expanded_more: BTreeSet<usize>,
    interacted: bool,
    cycle: u64,
    config_sig: (usize, u64, bool),
    initialized: bool,
    pending_done: Option<u64>,
    _timeline_task: Option<Task<()>>,
    _clock_task: Option<Task<()>>,
}

impl State {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            started: Instant::now(),
            revealed: 0,
            done: false,
            took_secs: 0,
            open: true,
            expanded_more: BTreeSet::new(),
            interacted: false,
            cycle: 0,
            config_sig: (0, 0, false),
            initialized: false,
            pending_done: None,
            _timeline_task: None,
            _clock_task: None,
        }
    }

    fn start_cycle(
        &mut self,
        schedule: Vec<u64>,
        loop_steps: bool,
        step_ms: u64,
        cx: &mut Context<Self>,
    ) {
        self.started = Instant::now();
        self.revealed = 0;
        self.done = false;
        self.took_secs = 0;
        self.open = true;
        self.expanded_more.clear();
        self.config_sig = (schedule.len(), step_ms, loop_steps);
        self.initialized = true;

        let total_steps = schedule.len();
        let cycle = self.cycle;

        self._timeline_task = Some(cx.spawn(async move |weak, cx| {
            let mut prev_ms = 0u64;
            for (idx, at_ms) in schedule.into_iter().enumerate() {
                let wait = at_ms.saturating_sub(prev_ms);
                prev_ms = at_ms;
                if wait > 0 {
                    cx.background_executor()
                        .timer(Duration::from_millis(wait))
                        .await;
                }
                let alive = weak
                    .update(cx, |this, cx| {
                        if this.cycle != cycle {
                            return false;
                        }
                        this.revealed = idx + 1;
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !alive {
                    return;
                }
            }

            // Final wait before done state.
            let done_wait = step_ms;
            if done_wait > 0 {
                cx.background_executor()
                    .timer(Duration::from_millis(done_wait))
                    .await;
            }
            let should_loop = weak
                .update(cx, |this, cx| {
                    if this.cycle != cycle {
                        return false;
                    }
                    let secs = this.started.elapsed().as_secs().max(1);
                    this.revealed = total_steps;
                    this.took_secs = secs;
                    this.done = true;
                    this.pending_done = Some(secs);
                    this._clock_task = None;
                    cx.notify();
                    loop_steps && !this.interacted
                })
                .unwrap_or(false);

            if should_loop {
                cx.background_executor()
                    .timer(Duration::from_millis(LOOP_PAUSE_MS))
                    .await;
                let _ = weak.update(cx, |this, cx| {
                    if this.cycle == cycle && !this.interacted {
                        this.cycle += 1;
                        this.initialized = false;
                        cx.notify();
                    }
                });
            }
        }));

        self._clock_task = Some(cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let keep_going = weak
                    .update(cx, |this, cx| {
                        if this.done || this.cycle != cycle {
                            return false;
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        }));
    }

    fn toggle_open(&mut self, cx: &mut Context<Self>) {
        self.open = !self.open;
        cx.notify();
    }

    fn toggle_more(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.interacted = true;
        if !self.expanded_more.remove(&idx) {
            self.expanded_more.insert(idx);
        }
        cx.notify();
    }
}

/// AI working panel with a live elapsed timer, searched source chips, and
/// step-by-step progress timeline.
#[derive(IntoElement)]
pub struct ThinkingState {
    id: ElementId,
    steps: Vec<ThinkingStep>,
    done_label: SharedString,
    step_ms: u64,
    loop_steps: bool,
    width: Option<Pixels>,
    on_done: Option<DoneHandler>,
    on_source_click: Option<SourceClickHandler>,
    pin: Option<ThinkingStatePin>,
}

impl ThinkingState {
    pub fn new(id: impl Into<ElementId>, steps: impl IntoIterator<Item = ThinkingStep>) -> Self {
        Self {
            id: id.into(),
            steps: steps.into_iter().collect(),
            done_label: "Finished thinking".into(),
            step_ms: DEFAULT_STEP_MS,
            loop_steps: false,
            width: None,
            on_done: None,
            on_source_click: None,
            pin: None,
        }
    }

    pub fn done_label(mut self, label: impl Into<SharedString>) -> Self {
        self.done_label = label.into();
        self
    }

    pub fn step_ms(mut self, ms: u64) -> Self {
        self.step_ms = ms;
        self
    }

    pub fn loop_steps(mut self, loop_steps: bool) -> Self {
        self.loop_steps = loop_steps;
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_done(mut self, f: impl Fn(u64, &mut Window, &mut App) + 'static) -> Self {
        self.on_done = Some(Rc::new(f));
        self
    }

    pub fn on_source_click(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_source_click = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ThinkingStatePin) -> Self {
        self.pin = Some(pin);
        self
    }

    fn compute_schedule(&self) -> Vec<u64> {
        let mut t = INITIAL_DELAY_MS;
        let mut out = Vec::with_capacity(self.steps.len());
        for step in &self.steps {
            out.push(t);
            let extra = match step {
                ThinkingStep::Search { sources, .. } => {
                    (sources.len().min(MAX_STAGGERED_SOURCES) as u64 + 1) * SOURCE_STAGGER_MS
                }
                ThinkingStep::Step { .. } => 0,
            };
            t += self.step_ms + extra;
        }
        out
    }
}

impl RenderOnce for ThinkingState {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let is_pinned_timeline = pin
            .as_ref()
            .is_some_and(|p| p.revealed.is_some() || p.done.is_some());

        let state: Entity<State> = window.use_keyed_state(self.id.clone(), cx, |_, cx| {
            let mut s = State::new(cx);
            if let Some(p) = &pin {
                if let Some(open) = p.open {
                    s.open = open;
                }
                for idx in &p.expanded_more {
                    s.expanded_more.insert(*idx);
                }
            }
            s
        });

        let sig = (self.steps.len(), self.step_ms, self.loop_steps);
        let schedule = self.compute_schedule();
        let on_done_cb = self.on_done.clone();

        let (revealed, done, elapsed_secs, open, expanded_more, started, fire_done) =
            state.update(cx, |s, cx| {
                if !is_pinned_timeline && (!s.initialized || s.config_sig != sig) {
                    s.cycle += 1;
                    s.start_cycle(schedule, self.loop_steps, self.step_ms, cx);
                }
                let fire_done = s.pending_done.take();
                let rev = pin
                    .as_ref()
                    .and_then(|p| p.revealed)
                    .unwrap_or(s.revealed)
                    .min(self.steps.len());
                let is_done = pin.as_ref().and_then(|p| p.done).unwrap_or(s.done);
                let secs = pin
                    .as_ref()
                    .and_then(|p| p.elapsed_secs)
                    .unwrap_or_else(|| {
                        if is_done {
                            s.took_secs.max(1)
                        } else {
                            s.started.elapsed().as_secs()
                        }
                    });
                let is_open = s.open;
                let expanded = s.expanded_more.clone();
                (rev, is_done, secs, is_open, expanded, s.started, fire_done)
            });

        if let (Some(secs), Some(cb)) = (fire_done, on_done_cb) {
            cb(secs, window, cx);
        }

        let active_idx: Option<usize> = if done || revealed == 0 {
            None
        } else {
            Some(revealed - 1)
        };

        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if !done && pin.as_ref().and_then(|p| p.freeze).is_none() {
            window.request_animation_frame();
        }

        let sweep_frac = (anim_ms % SWEEP_PERIOD_MS) / SWEEP_PERIOD_MS;
        let pulse_phase = (anim_ms % PULSE_PERIOD_MS) / PULSE_PERIOD_MS;

        let head_hovered = pin.as_ref().is_some_and(|p| p.head_hovered);
        let head_focused = pin.as_ref().is_some_and(|p| p.head_focused);

        let head_id = ElementId::Name(format!("{}-head", self.id).into());
        let state_for_head = state.clone();
        let state_for_head_key = state.clone();

        let title_el: AnyElement = if done {
            div()
                .flex()
                .items_center()
                .text_size(HEAD_FONT_SIZE)
                .line_height(HEAD_LINE_HEIGHT)
                .child(format!("Worked for {}", format_duration(elapsed_secs)))
                .into_any_element()
        } else {
            let mut time_style = font(theme.font_family.clone());
            time_style.features = tabular_figures();
            let head_color = if head_hovered { look.text } else { look.muted };
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(shimmer_inline_el(
                    "Thinking".into(),
                    theme.font_family.clone(),
                    HEAD_FONT_SIZE,
                    HEAD_LINE_HEIGHT,
                    head_color,
                    look.shine,
                    Some(sweep_frac),
                    window,
                ))
                .child(
                    div()
                        .font(time_style)
                        .text_size(HEAD_FONT_SIZE)
                        .line_height(HEAD_LINE_HEIGHT)
                        .child(format_duration(elapsed_secs)),
                )
                .into_any_element()
        };

        let head = div()
            .id(head_id)
            .role(Role::Button)
            .flex()
            .items_center()
            .gap(px(10.))
            .ml(px(-4.))
            .pt(px(4.))
            .pb(px(4.))
            .pl(px(4.))
            .pr(px(8.))
            .rounded(look.head_radius)
            .cursor(CursorStyle::PointingHand)
            .text_size(HEAD_FONT_SIZE)
            .line_height(HEAD_LINE_HEIGHT)
            .text_color(if head_hovered { look.text } else { look.muted })
            .when(head_hovered, |d| d.bg(look.chip))
            .hover(move |s| s.bg(look.chip).text_color(look.text))
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(move |_, _, cx| {
                state_for_head.update(cx, |s, cx| s.toggle_open(cx));
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if matches!(ev.keystroke.key.as_str(), "enter" | "space") {
                    state_for_head_key.update(cx, |s, cx| s.toggle_open(cx));
                }
            })
            .child(chevron_el(
                open,
                if head_hovered { look.text } else { look.muted },
            ))
            .child(title_el)
            .when(head_focused, |d| {
                let r = look.head_radius;
                let col = look.focus;
                d.child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            let scale = crate::paint::Scale {
                                center: bounds.center(),
                                factor: 1.,
                            };
                            crate::paint::paint_focus_ring(bounds, r, col, scale, window);
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            });

        let total_visible_rows = revealed + usize::from(done);
        let mut rows: Vec<AnyElement> = Vec::with_capacity(total_visible_rows);

        for (idx, step) in self.steps.iter().take(revealed).enumerate() {
            let is_active = active_idx == Some(idx);
            let is_last = idx + 1 == total_visible_rows;

            let (node_el, label_text, sources_block): (
                AnyElement,
                SharedString,
                Option<AnyElement>,
            ) = match step {
                ThinkingStep::Search {
                    label,
                    active_label,
                    sources,
                    more_sources,
                } => {
                    let shown_label = if is_active {
                        active_label
                            .clone()
                            .unwrap_or_else(|| SharedString::from("Searching"))
                    } else {
                        label.clone()
                    };
                    let is_more_open = expanded_more.contains(&idx);
                    let mut chips: Vec<AnyElement> = Vec::new();
                    let shown_iter = sources.iter().chain(if is_more_open {
                        more_sources.as_slice().iter()
                    } else {
                        [].iter()
                    });

                    for (s_idx, src) in shown_iter.enumerate() {
                        chips.push(source_chip_el(
                            &self.id,
                            idx,
                            s_idx,
                            src,
                            look,
                            self.on_source_click.clone(),
                        ));
                    }

                    if !more_sources.is_empty() {
                        let more_id = ElementId::Name(format!("{}-more-{idx}", self.id).into());
                        let state_more = state.clone();
                        let more_text = if is_more_open {
                            "Show less".to_owned()
                        } else {
                            format!("+{} more", format_grouped(more_sources.len() as u64))
                        };
                        chips.push(
                            div()
                                .id(more_id)
                                .role(Role::Button)
                                .flex()
                                .items_center()
                                .h(CHIP_HEIGHT)
                                .px(px(10.))
                                .rounded(look.chip_radius)
                                .cursor(CursorStyle::PointingHand)
                                .text_size(CHIP_FONT_SIZE)
                                .line_height(CHIP_LINE_HEIGHT)
                                .text_color(look.muted)
                                .hover(move |s| s.bg(look.chip).text_color(look.text))
                                .on_mouse_down(MouseButton::Left, |_, window, _| {
                                    window.prevent_default();
                                })
                                .on_click(move |_, _, cx| {
                                    state_more.update(cx, |s, cx| s.toggle_more(idx, cx));
                                })
                                .child(more_text)
                                .into_any_element(),
                        );
                    }

                    let block = div()
                        .w_full()
                        .mt(px(8.))
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(chips)
                        .into_any_element();

                    (globe_search_el(look.muted), shown_label, Some(block))
                }
                ThinkingStep::Step { label } => {
                    let dot_el = step_dot_el(is_active, look, pulse_phase);
                    (dot_el, label.clone(), None)
                }
            };

            let label_color = if is_active { look.text } else { look.muted };
            let label_el: AnyElement = if is_active {
                shimmer_inline_el(
                    label_text,
                    theme.font_family.clone(),
                    BODY_FONT_SIZE,
                    BODY_LINE_HEIGHT,
                    label_color,
                    look.shine,
                    Some(sweep_frac),
                    window,
                )
            } else {
                div()
                    .text_size(BODY_FONT_SIZE)
                    .line_height(BODY_LINE_HEIGHT)
                    .text_color(label_color)
                    .child(label_text)
                    .into_any_element()
            };

            rows.push(timeline_row_el(
                node_el,
                label_el,
                sources_block,
                !is_last,
                look.line,
            ));
        }

        if done {
            let label_el = div()
                .text_size(BODY_FONT_SIZE)
                .line_height(BODY_LINE_HEIGHT)
                .text_color(look.text)
                .child(self.done_label.clone())
                .into_any_element();
            rows.push(timeline_row_el(
                done_check_el(look.done),
                label_el,
                None,
                false,
                look.line,
            ));
        }

        let mut root = div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .items_start()
            .font_family(theme.font_family.clone())
            .text_size(BODY_FONT_SIZE)
            .line_height(BODY_LINE_HEIGHT)
            .text_color(look.text);

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root.child(head).when(open, |d| {
            d.child(div().w_full().pt(px(10.)).flex().flex_col().children(rows))
        })
    }
}

fn timeline_row_el(
    node: AnyElement,
    label: AnyElement,
    extra: Option<AnyElement>,
    draw_line: bool,
    line_color: Hsla,
) -> AnyElement {
    div()
        .relative()
        .w_full()
        .flex()
        .items_start()
        .gap(px(12.))
        .pb(px(12.))
        .when(draw_line, |d| {
            d.child(
                div()
                    .absolute()
                    .left(px(9.5))
                    .top(px(24.))
                    .bottom(px(2.))
                    .w(px(1.))
                    .bg(line_color),
            )
        })
        .child(
            div()
                .flex_none()
                .w(NODE_WIDTH)
                .h(NODE_HEIGHT)
                .flex()
                .items_center()
                .justify_center()
                .child(node),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pt(px(0.5))
                .flex()
                .flex_col()
                .items_start()
                .child(label)
                .when_some(extra, |d, el| d.child(el)),
        )
        .into_any_element()
}

fn source_chip_el(
    root_id: &ElementId,
    step_idx: usize,
    source_idx: usize,
    source: &ThinkingSource,
    look: Look,
    on_click: Option<SourceClickHandler>,
) -> AnyElement {
    let has_icon = source.icon.is_some();
    let chip_id = ElementId::Name(format!("{root_id}-src-{step_idx}-{source_idx}").into());

    let favicon = source.icon.as_ref().map(|icon| match icon {
        ThinkingSourceIcon::Svg(path) => div()
            .flex_none()
            .size(FAVICON_SIZE)
            .rounded(FAVICON_RADIUS)
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center()
            .child(svg().path(path.clone()).size(px(14.)).text_color(look.text))
            .into_any_element(),
        ThinkingSourceIcon::Monogram { bg, fg, text } => div()
            .flex_none()
            .size(FAVICON_SIZE)
            .rounded(FAVICON_RADIUS)
            .overflow_hidden()
            .bg(gpui_kit::rgb(*bg))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(gpui_kit::rgb(*fg))
            .child(text.clone())
            .into_any_element(),
    });

    let mut chip = div()
        .id(chip_id.clone())
        .flex()
        .items_center()
        .gap(px(6.))
        .max_w_full()
        .h(CHIP_HEIGHT)
        .rounded(look.chip_radius)
        .text_size(CHIP_FONT_SIZE)
        .line_height(CHIP_LINE_HEIGHT);

    if has_icon {
        chip = chip
            .pl(px(6.))
            .pr(px(10.))
            .bg(look.chip)
            .text_color(look.text);
    } else {
        chip = chip.px(px(10.)).text_color(look.muted);
    }

    if let Some(href) = source.href.clone() {
        chip = chip
            .role(Role::Link)
            .cursor(CursorStyle::PointingHand)
            .when(has_icon, |d| d.hover(move |s| s.bg(look.chip_hover)))
            .on_mouse_down(MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(move |_, window, cx| {
                if let Some(cb) = &on_click {
                    cb(href.as_ref(), window, cx);
                }
            });
    }

    let chip = chip.when_some(favicon, |d, f| d.child(f)).child(
        div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis()
            .child(source.label.clone()),
    );

    if let Some(tip) = source.effective_tooltip() {
        let tip_id = ElementId::Name(format!("{root_id}-tip-{step_idx}-{source_idx}").into());
        Tooltip::new(tip_id)
            .content(tip)
            .delay(Duration::from_millis(250))
            .child(chip)
            .into_any_element()
    } else {
        chip.into_any_element()
    }
}

fn chevron_el(open: bool, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let rot = if open { 0. } else { -FRAC_PI_2 };
            let (sr, cr) = rot.sin_cos();
            let p = |x: f32, y: f32| -> Point<Pixels> {
                let dx = x - 12.;
                let dy = y - 12.;
                let rx = 12. + dx * cr - dy * sr;
                let ry = 12. + dx * sr + dy * cr;
                bounds.origin + point(px(rx * s), px(ry * s))
            };
            // M18 9 s -4.419 6 -6 6 c -1.581 0 -6 -6 -6 -6
            let mut pb = PathBuilder::stroke(px(1.6 * s));
            pb.move_to(p(18., 9.));
            pb.cubic_bezier_to(p(12., 15.), p(18., 9.), p(13.581, 15.));
            pb.cubic_bezier_to(p(6., 9.), p(10.419, 15.), p(6., 9.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(ICON_SIZE)
    .into_any_element()
}

fn globe_search_el(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let sw = px(1.5 * s);

            // 1. M22 12 A10 10 0 1 0 12 22 (270° counter-clockwise arc via three 90° quarter arcs)
            let mut pb1 = PathBuilder::stroke(sw);
            let r10 = point(px(10. * s), px(10. * s));
            pb1.move_to(p(22., 12.));
            pb1.arc_to(r10, px(0.), false, false, p(12., 2.));
            pb1.arc_to(r10, px(0.), false, false, p(2., 12.));
            pb1.arc_to(r10, px(0.), false, false, p(12., 22.));
            if let Ok(path) = pb1.build() {
                window.paint_path(path, color);
            }

            // 2. M20 5.7 c -.93 .07 -2.13 .43 -2.96 1.5 -1.5 1.94 -3 2.1 -4 1.46 -1.5 -.97 -.24 -2.54 -2 -3.4 -1.15 -.56 -1.31 -2.07 -.67 -3.26
            let mut pb2 = PathBuilder::stroke(sw);
            pb2.move_to(p(20., 5.7));
            pb2.cubic_bezier_to(p(17.04, 7.2), p(19.07, 5.77), p(17.87, 6.13));
            pb2.cubic_bezier_to(p(13.04, 8.66), p(15.54, 9.14), p(14.04, 9.3));
            pb2.cubic_bezier_to(p(11.04, 5.26), p(11.54, 7.69), p(12.80, 6.12));
            pb2.cubic_bezier_to(p(10.37, 2.0), p(9.89, 4.70), p(9.73, 3.19));
            if let Ok(path) = pb2.build() {
                window.paint_path(path, color);
            }

            // 3. M2 11 c .76 .66 1.83 1.27 3.09 1.27 2.6 0 3.12 .5 3.12 2.48 s 0 1.99 .52 3.48 c .34 .97 .46 1.94 -.22 2.77
            let mut pb3 = PathBuilder::stroke(sw);
            pb3.move_to(p(2., 11.));
            pb3.cubic_bezier_to(p(5.09, 12.27), p(2.76, 11.66), p(3.83, 12.27));
            pb3.cubic_bezier_to(p(8.21, 14.75), p(7.69, 12.27), p(8.21, 12.77));
            // Reflected cp1 of (8.21, 12.77) across (8.21, 14.75) is (8.21, 16.73)
            pb3.cubic_bezier_to(p(8.73, 18.23), p(8.21, 16.73), p(8.21, 16.74));
            pb3.cubic_bezier_to(p(8.51, 21.0), p(9.07, 19.20), p(9.19, 20.17));
            if let Ok(path) = pb3.build() {
                window.paint_path(path, color);
            }

            // 4. Magnifier handle + lens circle: m19.9 19.93 2.1 2.07; circle cx=17.055 cy=17.05 r=4.055
            let mut pb4 = PathBuilder::stroke(sw);
            pb4.move_to(p(19.9, 19.93));
            pb4.line_to(p(22.0, 22.0));
            if let Ok(path) = pb4.build() {
                window.paint_path(path, color);
            }

            let mut pb5 = PathBuilder::stroke(sw);
            let rm = point(px(4.055 * s), px(4.055 * s));
            pb5.move_to(p(21.11, 17.05));
            pb5.arc_to(rm, px(0.), false, true, p(17.055, 21.105));
            pb5.arc_to(rm, px(0.), false, true, p(13.0, 17.05));
            pb5.arc_to(rm, px(0.), false, true, p(17.055, 12.995));
            pb5.arc_to(rm, px(0.), false, true, p(21.11, 17.05));
            pb5.close();
            if let Ok(path) = pb5.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(ICON_SIZE)
    .into_any_element()
}

fn step_dot_el(active: bool, look: Look, pulse_phase: f32) -> AnyElement {
    let (scale, alpha) = if active {
        let half = if pulse_phase < 0.5 {
            pulse_phase * 2.
        } else {
            (1. - pulse_phase) * 2.
        };
        let eased = Easing::EaseInOut.sample(half);
        (1. - 0.3 * eased, 1. - 0.5 * eased)
    } else {
        (1., 1.)
    };
    let color = if active {
        look.ink.opacity(alpha)
    } else {
        look.dot
    };

    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let r = (bounds.size.width * 0.5) * scale;
            paint_circle(bounds.center(), r, color, window);
        },
    )
    .flex_none()
    .size(DOT_SIZE)
    .into_any_element()
}

fn done_check_el(bg: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 24.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            paint_circle(p(12., 12.), px(10. * s), bg, window);

            let mut pb = PathBuilder::stroke(px(2.2 * s));
            pb.move_to(p(8., 12.5));
            pb.line_to(p(10.5, 15.));
            pb.line_to(p(16., 9.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, gpui_kit::white());
            }
        },
    )
    .flex_none()
    .size(ICON_SIZE)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn shimmer_inline_el(
    text: SharedString,
    font_family: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    color: Hsla,
    shine: Hsla,
    sweep_frac: Option<f32>,
    window: &mut Window,
) -> AnyElement {
    let f = font(font_family);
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
                        const LAYERS: usize = 12;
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
