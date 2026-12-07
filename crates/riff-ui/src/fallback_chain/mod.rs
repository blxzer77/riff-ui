//! riff-uiux `FallbackChain`: multi-model failover flow diagram with dotted
//! canvas, cubic Bezier fan-out/fan-in wires (or compact tree rail below 520px),
//! per-attempt block progress meters, live latency/cost rollups, and detail
//! hover popovers.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, Context, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    TestSupportExt as _, Window, canvas, deferred, div, font, point, px, size, svg,
};

use crate::paint::{paint_circle, paint_rounded, tabular_figures};
use crate::theme::RiffTheme;
use style::{
    BADGE_SIZE, BAR_MIN_HEIGHT, COMPACT_PROVIDER_BP, DEFAULT_TIMEOUT_MS, FAN_WIDTH, LOGO_SIZE,
    Look, MAX_WIDTH, NARROW_BP, NODE_HEIGHT, NODE_WIDTH, POPOVER_WIDTH, RAIL_WIDTH, ROW_GAP,
    ROW_HEIGHT,
};

const LIGHT_PERIOD_MS: f32 = 1400.;

pub type RetryHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

/// Attempt lifecycle status inside [`FallbackChain`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FallbackStatus {
    #[default]
    Waiting,
    Trying,
    Failed,
    Answered,
    Skipped,
}

/// One key/value detail line shown inside a hover popover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FallbackDetail {
    pub label: SharedString,
    pub value: SharedString,
}

impl FallbackDetail {
    pub fn new(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Logo shown for a model, provider, request, or response node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FallbackLogo {
    Svg(SharedString),
    Monogram {
        bg: u32,
        fg: u32,
        text: SharedString,
    },
}

/// One model attempt in a [`FallbackChain`].
#[derive(Clone, Debug, PartialEq)]
pub struct FallbackAttempt {
    pub id: SharedString,
    pub model: SharedString,
    pub provider: Option<SharedString>,
    pub provider_logo: Option<FallbackLogo>,
    pub region: Option<SharedString>,
    pub logo: Option<FallbackLogo>,
    pub status: FallbackStatus,
    pub started_at: Option<u64>,
    pub duration: Option<u64>,
    pub timeout: Option<u64>,
    pub cost: Option<f64>,
    pub reason: Option<SharedString>,
    pub note: Option<SharedString>,
    pub details: Vec<FallbackDetail>,
}

impl FallbackAttempt {
    pub fn new(
        id: impl Into<SharedString>,
        model: impl Into<SharedString>,
        status: FallbackStatus,
    ) -> Self {
        Self {
            id: id.into(),
            model: model.into(),
            provider: None,
            provider_logo: None,
            region: None,
            logo: None,
            status,
            started_at: None,
            duration: None,
            timeout: None,
            cost: None,
            reason: None,
            note: None,
            details: Vec::new(),
        }
    }

    pub fn provider(mut self, provider: impl Into<SharedString>) -> Self {
        self.provider = Some(provider.into());
        self
    }

    pub fn provider_logo(mut self, logo: FallbackLogo) -> Self {
        self.provider_logo = Some(logo);
        self
    }

    pub fn region(mut self, region: impl Into<SharedString>) -> Self {
        self.region = Some(region.into());
        self
    }

    pub fn logo(mut self, logo: FallbackLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn logo_svg(mut self, path: impl Into<SharedString>) -> Self {
        self.logo = Some(FallbackLogo::Svg(path.into()));
        self
    }

    pub fn started_at(mut self, epoch_ms: u64) -> Self {
        self.started_at = Some(epoch_ms);
        self
    }

    pub fn duration(mut self, ms: u64) -> Self {
        self.duration = Some(ms);
        self
    }

    pub fn timeout(mut self, ms: u64) -> Self {
        self.timeout = Some(ms);
        self
    }

    pub fn cost(mut self, usd: f64) -> Self {
        self.cost = Some(usd);
        self
    }

    pub fn reason(mut self, reason: impl Into<SharedString>) -> Self {
        self.reason = Some(reason.into());
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn details(mut self, details: impl IntoIterator<Item = FallbackDetail>) -> Self {
        self.details = details.into_iter().collect();
        self
    }
}

/// Endpoint metadata for the Request or Response node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainEnd {
    pub name: SharedString,
    pub logo: Option<FallbackLogo>,
    pub text: Option<SharedString>,
    pub details: Vec<FallbackDetail>,
}

impl ChainEnd {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            logo: None,
            text: None,
            details: Vec::new(),
        }
    }

    pub fn logo(mut self, logo: FallbackLogo) -> Self {
        self.logo = Some(logo);
        self
    }

    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn details(mut self, details: impl IntoIterator<Item = FallbackDetail>) -> Self {
        self.details = details.into_iter().collect();
        self
    }
}

/// Which node's detail popover is currently shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FallbackHoverTarget {
    Request,
    Attempt(usize),
    Response,
}

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct FallbackChainPin {
    pub freeze: Option<Duration>,
    pub hovered: Option<FallbackHoverTarget>,
}

/// Formats latency in milliseconds matching `fallback-chain.tsx`'s `c(ms)`:
/// `<1000` -> rounded to nearest 10ms (`320ms`), `<60s` -> `1.8s`,
/// `<3600s` -> `1m 05s`, else `1h 02m`.
pub fn format_time(ms: f64) -> String {
    let ms = if ms.is_finite() && ms > 0.0 { ms } else { 0.0 };
    if ms < 1000.0 {
        let rounded = ((ms / 10.0).round() as u64) * 10;
        return format!("{rounded}ms");
    }
    if ms < 60_000.0 {
        return format!("{:.1}s", ms / 1000.0);
    }
    let total_s = (ms / 1000.0).floor() as u64;
    if total_s < 3600 {
        return format!("{}m {:02}s", total_s / 60, total_s % 60);
    }
    let total_m = total_s / 60;
    format!("{}h {:02}m", total_m / 60, total_m % 60)
}

/// Formats USD cost matching `fallback-chain.tsx`'s `l(usd)`:
/// `0` -> `"$0"`, `<0.0001` -> `"<$0.0001"`, `<0.01` -> `$.4`, `<1` -> `$.3`, else `$.2`.
pub fn format_cost(usd: f64) -> String {
    if !usd.is_finite() || usd <= 0.0 {
        return "$0".to_owned();
    }
    if usd < 0.0001 {
        return "<$0.0001".to_owned();
    }
    if usd < 0.01 {
        return format!("${usd:.4}");
    }
    if usd < 1.0 {
        return format!("${usd:.3}");
    }
    format!("${usd:.2}")
}

fn initials(name: &str) -> String {
    let mut chars = name
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()));
    match (chars.next(), chars.next()) {
        (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b.to_uppercase()),
        (Some(a), None) => a.to_uppercase().to_string(),
        _ => "?".to_owned(),
    }
}

fn current_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

struct ChainState {
    hovered: Option<FallbackHoverTarget>,
    root_width: Cell<Pixels>,
    started: Instant,
    _clock_task: Option<Task<()>>,
}

impl ChainState {
    fn new(initial_width: Pixels) -> Self {
        Self {
            hovered: None,
            root_width: Cell::new(initial_width),
            started: Instant::now(),
            _clock_task: None,
        }
    }

    fn ensure_clock(&mut self, needs_clock: bool, cx: &mut Context<Self>) {
        if needs_clock && self._clock_task.is_none() {
            self._clock_task = Some(cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(120))
                        .await;
                    let alive = weak
                        .update(cx, |_, cx| {
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !alive {
                        break;
                    }
                }
            }));
        } else if !needs_clock {
            self._clock_task = None;
        }
    }
}

/// Multi-model fallback chain diagram matching riff-uiux's `FallbackChain`.
#[derive(IntoElement)]
pub struct FallbackChain {
    id: ElementId,
    attempts: Vec<FallbackAttempt>,
    title: SharedString,
    route: Option<SharedString>,
    request: Option<ChainEnd>,
    response: Option<ChainEnd>,
    now_ms: Option<u64>,
    on_retry: Option<RetryHandler>,
    width: Option<Pixels>,
    pin: Option<FallbackChainPin>,
}

impl FallbackChain {
    pub fn new(
        id: impl Into<ElementId>,
        attempts: impl IntoIterator<Item = FallbackAttempt>,
    ) -> Self {
        Self {
            id: id.into(),
            attempts: attempts.into_iter().collect(),
            title: "Request".into(),
            route: None,
            request: None,
            response: None,
            now_ms: None,
            on_retry: None,
            width: None,
            pin: None,
        }
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn route(mut self, route: impl Into<SharedString>) -> Self {
        self.route = Some(route.into());
        self
    }

    pub fn request(mut self, request: ChainEnd) -> Self {
        self.request = Some(request);
        self
    }

    pub fn response(mut self, response: ChainEnd) -> Self {
        self.response = Some(response);
        self
    }

    /// Deterministic clock in epoch milliseconds for active `Trying` attempts.
    pub fn now(mut self, now_ms: u64) -> Self {
        self.now_ms = Some(now_ms);
        self
    }

    pub fn on_retry(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: FallbackChainPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for FallbackChain {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let pin = self.pin.clone();
        let init_w = self.width.unwrap_or(px(0.));

        let state: Entity<ChainState> = window.use_keyed_state(
            ElementId::Name(format!("{}-st", self.id).into()),
            cx,
            |_, _| ChainState::new(init_w),
        );

        let has_trying = self
            .attempts
            .iter()
            .any(|a| a.status == FallbackStatus::Trying);
        let needs_clock =
            has_trying && self.now_ms.is_none() && pin.as_ref().and_then(|p| p.freeze).is_none();

        let (state_hovered, measured_w, started) = state.update(cx, |s, cx| {
            s.ensure_clock(needs_clock, cx);
            (s.hovered.clone(), s.root_width.get(), s.started)
        });

        let eff_w = if measured_w > px(0.) {
            measured_w
        } else {
            self.width.unwrap_or(px(0.))
        };
        let narrow = eff_w > px(0.) && eff_w <= NARROW_BP;
        let hide_provider = eff_w > px(0.) && eff_w <= COMPACT_PROVIDER_BP;

        let anim_ms = pin
            .as_ref()
            .and_then(|p| p.freeze)
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if has_trying && pin.as_ref().and_then(|p| p.freeze).is_none() {
            window.request_animation_frame();
        }
        let light_phase = (anim_ms % LIGHT_PERIOD_MS) / LIGHT_PERIOD_MS;

        let now_ms = self.now_ms.unwrap_or_else(current_epoch_ms);
        let hovered = pin
            .as_ref()
            .and_then(|p| p.hovered.clone())
            .or(state_hovered);

        let n = self.attempts.len();
        let answered_idx = self
            .attempts
            .iter()
            .position(|a| a.status == FallbackStatus::Answered);
        let trying_idx = self
            .attempts
            .iter()
            .position(|a| a.status == FallbackStatus::Trying);
        let failed_count = self
            .attempts
            .iter()
            .filter(|a| a.status == FallbackStatus::Failed)
            .count();
        let all_failed = n > 0
            && answered_idx.is_none()
            && trying_idx.is_none()
            && failed_count > 0
            && self
                .attempts
                .iter()
                .all(|a| matches!(a.status, FallbackStatus::Failed | FallbackStatus::Skipped));
        let first_waiting_idx =
            if answered_idx.is_none() && (trying_idx.is_some() || failed_count > 0) {
                self.attempts
                    .iter()
                    .position(|a| a.status == FallbackStatus::Waiting)
            } else {
                None
            };

        let elapsed_list: Vec<u64> = self
            .attempts
            .iter()
            .map(|a| match a.status {
                FallbackStatus::Trying => a
                    .started_at
                    .map(|s| now_ms.saturating_sub(s))
                    .or(a.duration)
                    .unwrap_or(0),
                FallbackStatus::Failed | FallbackStatus::Answered => a.duration.unwrap_or(0),
                FallbackStatus::Waiting | FallbackStatus::Skipped => 0,
            })
            .collect();

        let total_ms: u64 = elapsed_list.iter().sum();
        let any_tried = self.attempts.iter().any(|a| {
            matches!(
                a.status,
                FallbackStatus::Trying | FallbackStatus::Failed | FallbackStatus::Answered
            )
        });
        let any_cost = self.attempts.iter().any(|a| a.cost.is_some());
        let total_cost: f64 = self.attempts.iter().filter_map(|a| a.cost).sum();

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Top bar
        let (summary_dot_col, summary_text) = if answered_idx.is_some() {
            (look.ok, "Answered".to_owned())
        } else if all_failed {
            (look.fail, "No model answered".to_owned())
        } else if let Some(z) = trying_idx {
            (look.accent, format!("Attempt {} of {n}", z + 1))
        } else {
            (look.faint, "Waiting".to_owned())
        };

        let mut summary = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(12.))
            .font(tnum_font.clone())
            .text_size(px(13.))
            .line_height(px(18.))
            .text_color(look.muted)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(div().size(px(6.)).rounded_full().bg(summary_dot_col))
                    .child(summary_text),
            );

        if any_tried {
            summary = summary.child(
                div()
                    .pl(px(12.))
                    .border_l_1()
                    .border_color(look.line)
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_color(look.ink)
                    .child(clock_icon(look.muted))
                    .child(format_time(total_ms as f64)),
            );
        }

        if any_cost {
            summary = summary.child(
                div()
                    .pl(px(12.))
                    .border_l_1()
                    .border_color(look.line)
                    .text_color(look.ink)
                    .child(format_cost(total_cost)),
            );
        }

        let retry_btn = if all_failed && self.on_retry.is_some() {
            let cb = self.on_retry.clone();
            Some(
                div()
                    .id(ElementId::Name(format!("{}-retry", self.id).into()))
                    .role(Role::Button)
                    .aria_label("Retry")
                    .test_support()
                    .flex_none()
                    .h(px(28.))
                    .px(px(12.))
                    .rounded(px(9.))
                    .bg(look.card)
                    .shadow(look.btn_shadow.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.strong)
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(look.fill))
                    .on_mouse_down(MouseButton::Left, |_, window, _| {
                        window.prevent_default();
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(f) = &cb {
                            f(window, cx);
                        }
                    })
                    .child("Retry"),
            )
        } else {
            None
        };

        let top_bar = div()
            .min_h(BAR_MIN_HEIGHT)
            .pr(px(12.))
            .pb(px(4.))
            .pl(px(14.))
            .flex()
            .items_center()
            .gap(px(12.))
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
            .child(summary)
            .when_some(retry_btn, |d, b| d.child(b));

        // Request node
        let req_title = self
            .request
            .as_ref()
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "Request".into());
        let st_req = state.clone();
        let req_node = div()
            .id(ElementId::Name(format!("{}-req", self.id).into()))
            .role(Role::Button)
            .aria_label(req_title.clone())
            .test_support()
            .flex_none()
            .when(narrow, |d| d.min_w(px(150.)))
            .when(!narrow, |d| d.w(NODE_WIDTH))
            .h(NODE_HEIGHT)
            .px(px(8.))
            .rounded(px(12.))
            .bg(look.card)
            .shadow(look.node_shadow.clone())
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor(CursorStyle::PointingHand)
            .on_hover(move |h, _, cx| {
                st_req.update(cx, |s, cx| {
                    let next = if *h {
                        Some(FallbackHoverTarget::Request)
                    } else if s.hovered == Some(FallbackHoverTarget::Request) {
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
            .child(
                div()
                    .flex_none()
                    .size(px(24.))
                    .rounded(px(7.))
                    .bg(look.accent_bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(match self.request.as_ref().and_then(|r| r.logo.as_ref()) {
                        Some(logo) => render_logo(logo, px(14.), look.accent),
                        None => route_icon(look.accent),
                    }),
            )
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
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(px(16.))
                            .text_color(look.ink)
                            .child(req_title),
                    )
                    .when_some(self.route.as_ref(), |d, route| {
                        d.child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .font_family(theme.font_mono.clone())
                                .text_size(px(10.))
                                .line_height(px(14.))
                                .text_color(look.muted)
                                .child(route.clone()),
                        )
                    }),
            );

        // Model rows
        let mut model_rows: Vec<AnyElement> = Vec::with_capacity(n);
        for (idx, attempt) in self.attempts.iter().enumerate() {
            let elapsed = elapsed_list[idx];
            let timeout = attempt.timeout.unwrap_or(DEFAULT_TIMEOUT_MS).max(1);
            let frac = match attempt.status {
                FallbackStatus::Trying | FallbackStatus::Failed | FallbackStatus::Answered => {
                    (elapsed as f32 / timeout as f32).clamp(0.0, 1.0)
                }
                FallbackStatus::Waiting | FallbackStatus::Skipped => 0.0,
            };

            let (status_text, status_col) = match attempt.status {
                FallbackStatus::Trying => ("Trying…".to_owned(), look.accent),
                FallbackStatus::Failed => (
                    attempt
                        .reason
                        .as_ref()
                        .map(|r| r.to_string())
                        .unwrap_or_else(|| "Failed".to_owned()),
                    look.fail,
                ),
                FallbackStatus::Answered => {
                    let txt = match &attempt.note {
                        Some(note) if !note.is_empty() => format!("Answered · {note}"),
                        _ => "Answered".to_owned(),
                    };
                    (txt, look.ok)
                }
                FallbackStatus::Skipped => ("Not needed".to_owned(), look.muted),
                FallbackStatus::Waiting => {
                    let txt = if first_waiting_idx == Some(idx) {
                        "Up next"
                    } else {
                        "Waiting"
                    };
                    (txt.to_owned(), look.muted)
                }
            };

            let (badge_bg, badge_fg, badge_border) = match attempt.status {
                FallbackStatus::Trying => (look.accent, gpui_kit::white(), None),
                FallbackStatus::Failed => (look.fail, gpui_kit::white(), None),
                FallbackStatus::Answered => (look.ok, gpui_kit::white(), None),
                FallbackStatus::Waiting | FallbackStatus::Skipped => {
                    (look.fill, look.muted, Some(look.line))
                }
            };

            let lit_col = match attempt.status {
                FallbackStatus::Trying => look.accent,
                FallbackStatus::Failed => look.fail_soft,
                FallbackStatus::Answered => look.ok_soft,
                FallbackStatus::Waiting | FallbackStatus::Skipped => look.idle,
            };

            let row_shadow = match attempt.status {
                FallbackStatus::Trying => look.trying_shadow.clone(),
                FallbackStatus::Answered => look.answered_shadow.clone(),
                _ => look.node_shadow.clone(),
            };

            let is_waiting = attempt.status == FallbackStatus::Waiting;
            let is_skipped = attempt.status == FallbackStatus::Skipped;
            let is_tried = matches!(
                attempt.status,
                FallbackStatus::Trying | FallbackStatus::Failed | FallbackStatus::Answered
            );

            let logo_tile = div()
                .relative()
                .flex_none()
                .size(LOGO_SIZE)
                .child(
                    div()
                        .size_full()
                        .rounded(px(7.))
                        .when(attempt.logo.is_some(), |d| {
                            d.bg(look.card).shadow(look.node_shadow.clone())
                        })
                        .when(attempt.logo.is_none(), |d| d.bg(look.fill))
                        .when(is_waiting, |d| d.opacity(0.6))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match &attempt.logo {
                            Some(logo) => render_logo(logo, px(15.), look.ink),
                            None => div()
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.text)
                                .child(initials(attempt.model.as_ref()))
                                .into_any_element(),
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(-4.))
                        .bottom(px(-4.))
                        .size(BADGE_SIZE)
                        .rounded_full()
                        .bg(badge_bg)
                        .when_some(badge_border, |d, bc| d.border_1().border_color(bc))
                        .flex()
                        .items_center()
                        .justify_center()
                        .font(tnum_font.clone())
                        .text_size(px(8.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(badge_fg)
                        .child(format!("{}", idx + 1)),
                );

            let time_text = if is_tried {
                format_time(elapsed as f64)
            } else {
                "–".to_owned()
            };
            let cost_text = if is_tried {
                attempt.cost.map(format_cost)
            } else {
                None
            };

            let idle_col = look.idle;
            let strip = div().w_full().h(px(5.)).child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, (), window, _| {
                        paint_block_strip(bounds, frac, lit_col, idle_col, window);
                    },
                )
                .size_full(),
            );

            let st_row = state.clone();
            let row = div()
                .id(ElementId::Name(
                    format!("{}-att-{}", self.id, attempt.id).into(),
                ))
                .role(Role::Button)
                .aria_label(attempt.model.clone())
                .test_support()
                .w_full()
                .h(ROW_HEIGHT)
                .px(px(10.))
                .rounded(px(12.))
                .bg(look.card)
                .shadow(row_shadow)
                .when(is_skipped, |d| d.opacity(0.5))
                .flex()
                .items_center()
                .gap(px(10.))
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |h, _, cx| {
                    st_row.update(cx, |s, cx| {
                        let target = FallbackHoverTarget::Attempt(idx);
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
                .child(logo_tile)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(5.))
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.))
                                                .when(is_waiting, |d| d.opacity(0.6))
                                                .child(
                                                    div()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_ellipsis()
                                                        .text_size(px(13.))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .line_height(px(17.))
                                                        .text_color(look.ink)
                                                        .child(attempt.model.clone()),
                                                )
                                                .when(!hide_provider, |d| {
                                                    d.when_some(
                                                        attempt.provider.as_ref(),
                                                        |d, prov| {
                                                            d.child(
                                                                div()
                                                                    .flex_none()
                                                                    .text_size(px(12.))
                                                                    .line_height(px(16.))
                                                                    .text_color(look.faint)
                                                                    .whitespace_nowrap()
                                                                    .child(prov.clone()),
                                                            )
                                                        },
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .text_ellipsis()
                                                .text_size(px(12.))
                                                .line_height(px(16.))
                                                .text_color(status_col)
                                                .child(status_text),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .flex_col()
                                        .items_end()
                                        .font(tnum_font.clone())
                                        .text_size(px(12.))
                                        .line_height(px(16.))
                                        .child(
                                            div()
                                                .text_color(if is_tried {
                                                    look.ink
                                                } else {
                                                    look.faint
                                                })
                                                .child(time_text),
                                        )
                                        .when_some(cost_text, |d, ct| {
                                            d.child(div().text_color(look.muted).child(ct))
                                        }),
                                ),
                        )
                        .child(strip),
                )
                .into_any_element();

            model_rows.push(row);
        }

        let statuses: Vec<FallbackStatus> = self.attempts.iter().map(|a| a.status).collect();
        let stack_h = if n == 0 {
            f32::from(ROW_HEIGHT)
        } else {
            n as f32 * f32::from(ROW_HEIGHT) + (n as f32 - 1.0) * f32::from(ROW_GAP)
        };

        let flow_body: AnyElement = if narrow {
            let rail_statuses = statuses.clone();
            let look_rail = look.clone();
            let rail = div().flex_none().w(RAIL_WIDTH).h(px(stack_h)).child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, (), window, _| {
                        paint_narrow_rail(bounds, &rail_statuses, light_phase, &look_rail, window);
                    },
                )
                .size_full(),
            );

            div()
                .w_full()
                .py(px(16.))
                .px(px(14.))
                .flex()
                .flex_col()
                .items_start()
                .child(req_node)
                .child(
                    div().w_full().flex().items_start().child(rail).child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(ROW_GAP)
                            .children(model_rows),
                    ),
                )
                .into_any_element()
        } else {
            let fan_in_statuses = statuses.clone();
            let fan_out_statuses = statuses;
            let look_out = look.clone();
            let look_in = look.clone();

            let fan_out = div().flex_none().w(FAN_WIDTH).h(px(stack_h)).child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, (), window, _| {
                        paint_fan(
                            bounds,
                            &fan_out_statuses,
                            true,
                            light_phase,
                            &look_out,
                            window,
                        );
                    },
                )
                .size_full(),
            );

            let fan_in = div().flex_none().w(FAN_WIDTH).h(px(stack_h)).child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, (), window, _| {
                        paint_fan(
                            bounds,
                            &fan_in_statuses,
                            false,
                            light_phase,
                            &look_in,
                            window,
                        );
                    },
                )
                .size_full(),
            );

            // Response node
            let resp_title: SharedString = self
                .response
                .as_ref()
                .map(|r| r.name.clone())
                .unwrap_or_else(|| {
                    if all_failed {
                        "No answer".into()
                    } else {
                        "Response".into()
                    }
                });
            let resp_sub = if let Some(idx) = answered_idx {
                let a = &self.attempts[idx];
                a.note
                    .as_ref()
                    .filter(|s| !s.is_empty())
                    .cloned()
                    .unwrap_or_else(|| a.model.clone())
            } else if all_failed {
                SharedString::from(format!("{failed_count} failed"))
            } else {
                SharedString::from("Waiting…")
            };

            let (resp_bg, resp_shadow, resp_border, icon_bg, icon_col, resp_title_col) =
                if answered_idx.is_some() {
                    (
                        look.card,
                        Some(look.answered_shadow.clone()),
                        None,
                        look.ok_bg,
                        look.ok,
                        look.ink,
                    )
                } else if all_failed {
                    (
                        look.card,
                        Some(look.failed_node_shadow.clone()),
                        None,
                        look.fail_bg,
                        look.fail,
                        look.ink,
                    )
                } else {
                    (
                        look.wait,
                        None,
                        Some(look.line),
                        look.fill,
                        look.muted,
                        look.muted,
                    )
                };

            let st_resp = state.clone();
            let resp_node = div()
                .id(ElementId::Name(format!("{}-resp", self.id).into()))
                .role(Role::Button)
                .aria_label(resp_title.clone())
                .test_support()
                .flex_none()
                .w(NODE_WIDTH)
                .h(NODE_HEIGHT)
                .px(px(8.))
                .rounded(px(12.))
                .bg(resp_bg)
                .when_some(resp_shadow, |d, sh| d.shadow(sh))
                .when_some(resp_border, |d, bc| d.border_1().border_color(bc))
                .flex()
                .items_center()
                .gap(px(8.))
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |h, _, cx| {
                    st_resp.update(cx, |s, cx| {
                        let next = if *h {
                            Some(FallbackHoverTarget::Response)
                        } else if s.hovered == Some(FallbackHoverTarget::Response) {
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
                .child(
                    div()
                        .flex_none()
                        .size(px(24.))
                        .rounded(px(7.))
                        .bg(icon_bg)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(match self.response.as_ref().and_then(|r| r.logo.as_ref()) {
                            Some(logo) => render_logo(logo, px(14.), icon_col),
                            None => bubble_icon(icon_col),
                        }),
                )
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
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(16.))
                                .text_color(resp_title_col)
                                .child(resp_title),
                        )
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(11.))
                                .line_height(px(15.))
                                .text_color(look.muted)
                                .child(resp_sub),
                        ),
                );

            div()
                .w_full()
                .py(px(22.))
                .px(px(16.))
                .flex()
                .items_center()
                .child(req_node)
                .child(fan_out)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(ROW_GAP)
                        .children(model_rows),
                )
                .child(fan_in)
                .child(resp_node)
                .into_any_element()
        };

        // Optional hover popover
        let popover = hovered.as_ref().and_then(|target| {
            render_popover(
                target,
                &self.attempts,
                &elapsed_list,
                self.route.as_ref(),
                self.request.as_ref(),
                self.response.as_ref(),
                answered_idx,
                all_failed,
                failed_count,
                &tnum_font,
                &look,
            )
        });

        let grid_col = look.grid;
        let dot_grid = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, (), window, _| {
                paint_dot_grid(bounds, grid_col, window);
            },
        )
        .absolute()
        .inset_0();

        let flow_card = div()
            .relative()
            .w_full()
            .rounded(px(16.))
            .bg(look.area)
            .shadow(look.card_shadow.clone())
            .overflow_hidden()
            .child(dot_grid)
            .child(flow_body);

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
            .aria_label(self.title.clone())
            .test_support()
            .relative()
            .p(px(4.))
            .rounded(px(20.))
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_color(look.ink)
            .flex()
            .flex_col()
            .child(width_probe)
            .child(top_bar)
            .child(flow_card)
            .when_some(popover, |d, pop| d.child(deferred(pop).with_priority(10)));

        if let Some(w) = self.width {
            root = root.w(w).max_w(MAX_WIDTH);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root
    }
}

#[allow(clippy::too_many_arguments)]
fn render_popover(
    target: &FallbackHoverTarget,
    attempts: &[FallbackAttempt],
    elapsed_list: &[u64],
    route: Option<&SharedString>,
    request: Option<&ChainEnd>,
    response: Option<&ChainEnd>,
    answered_idx: Option<usize>,
    all_failed: bool,
    failed_count: usize,
    tnum_font: &gpui_kit::Font,
    look: &Look,
) -> Option<AnyElement> {
    #[allow(clippy::type_complexity)]
    let (title, sub, badge, badge_bg, badge_col, quote, details, logo): (
        SharedString,
        Option<SharedString>,
        SharedString,
        Hsla,
        Hsla,
        Option<SharedString>,
        Vec<FallbackDetail>,
        Option<&FallbackLogo>,
    ) = match target {
        FallbackHoverTarget::Request => {
            let mut dets = Vec::new();
            if let Some(r) = route {
                dets.push(FallbackDetail::new("Route", r.clone()));
            }
            dets.push(FallbackDetail::new("Models", format!("{}", attempts.len())));
            if let Some(req) = request {
                dets.extend(req.details.iter().cloned());
            }
            (
                request
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| "Request".into()),
                route.cloned(),
                "Input".into(),
                look.accent_bg,
                look.accent,
                request.and_then(|r| r.text.clone()),
                dets,
                request.and_then(|r| r.logo.as_ref()),
            )
        }
        FallbackHoverTarget::Attempt(idx) => {
            let a = attempts.get(*idx)?;
            let elapsed = *elapsed_list.get(*idx).unwrap_or(&0);
            let timeout = a.timeout.unwrap_or(DEFAULT_TIMEOUT_MS);
            let (b_label, b_bg, b_col) = match a.status {
                FallbackStatus::Answered => ("Answered", look.ok_bg, look.ok),
                FallbackStatus::Trying => ("Trying", look.accent_bg, look.accent),
                FallbackStatus::Failed => ("Failed", look.fail_bg, look.fail),
                FallbackStatus::Skipped => ("Skipped", look.fill, look.muted),
                FallbackStatus::Waiting => ("Waiting", look.fill, look.muted),
            };
            let mut dets = Vec::new();
            if let Some(p) = &a.provider {
                dets.push(FallbackDetail::new("Provider", p.clone()));
            }
            if let Some(r) = &a.region {
                dets.push(FallbackDetail::new("Region", r.clone()));
            }
            if elapsed > 0 {
                dets.push(FallbackDetail::new("Latency", format_time(elapsed as f64)));
            }
            dets.push(FallbackDetail::new("Timeout", format_time(timeout as f64)));
            if let Some(c) = a.cost {
                dets.push(FallbackDetail::new("Cost", format_cost(c)));
            }
            dets.extend(a.details.iter().cloned());
            (
                a.model.clone(),
                a.provider.clone(),
                b_label.into(),
                b_bg,
                b_col,
                a.reason.clone().or_else(|| a.note.clone()),
                dets,
                a.logo.as_ref(),
            )
        }
        FallbackHoverTarget::Response => {
            let (b_label, b_bg, b_col, sub_txt) = if let Some(idx) = answered_idx {
                (
                    "Answered",
                    look.ok_bg,
                    look.ok,
                    Some(attempts[idx].model.clone()),
                )
            } else if all_failed {
                (
                    "Failed",
                    look.fail_bg,
                    look.fail,
                    Some(SharedString::from(format!("{failed_count} failed"))),
                )
            } else {
                ("Waiting", look.fill, look.muted, None)
            };
            let dets = response.map(|r| r.details.clone()).unwrap_or_default();
            (
                response
                    .map(|r| r.name.clone())
                    .unwrap_or_else(|| "Response".into()),
                sub_txt,
                b_label.into(),
                b_bg,
                b_col,
                response.and_then(|r| r.text.clone()),
                dets,
                response.and_then(|r| r.logo.as_ref()),
            )
        }
    };

    let pop = div()
        .id(ElementId::Name("fbk-pop".into()))
        .role(Role::Tooltip)
        .aria_label(format!("{title} details"))
        .test_support()
        .absolute()
        .top(px(48.))
        .right(px(16.))
        .w(POPOVER_WIDTH)
        .p(px(12.))
        .rounded(px(14.))
        .bg(look.card)
        .shadow(look.pop_shadow.clone())
        .border_1()
        .border_color(look.line)
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .when_some(logo, |d, l| {
                    d.child(
                        div()
                            .flex_none()
                            .size(px(22.))
                            .rounded(px(6.))
                            .bg(look.fill)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(render_logo(l, px(13.), look.ink)),
                    )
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
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(look.ink)
                                .child(title),
                        )
                        .when_some(sub, |d, s| {
                            d.child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.))
                                    .text_color(look.muted)
                                    .child(s),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_none()
                        .h(px(20.))
                        .px(px(7.))
                        .rounded(px(6.))
                        .bg(badge_bg)
                        .flex()
                        .items_center()
                        .text_size(px(11.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(badge_col)
                        .child(badge),
                ),
        )
        .when_some(quote, |d, q| {
            d.child(
                div()
                    .py(px(6.))
                    .px(px(8.))
                    .rounded(px(8.))
                    .bg(look.fill)
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.text)
                    .child(q),
            )
        })
        .when(!details.is_empty(), |d| {
            let mut list = div()
                .pt(px(6.))
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(px(4.));
            for item in details {
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .child(div().text_color(look.muted).child(item.label))
                        .child(
                            div()
                                .font(tnum_font.clone())
                                .text_color(look.ink)
                                .child(item.value),
                        ),
                );
            }
            d.child(list)
        });

    Some(pop.into_any_element())
}

fn render_logo(logo: &FallbackLogo, sz: Pixels, color: Hsla) -> AnyElement {
    match logo {
        FallbackLogo::Svg(path) => svg()
            .path(path.clone())
            .size(sz)
            .text_color(color)
            .into_any_element(),
        FallbackLogo::Monogram { bg, fg, text } => div()
            .flex_none()
            .size(sz)
            .rounded(px(4.))
            .bg(gpui_kit::rgb(*bg))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(gpui_kit::rgb(*fg))
            .child(text.clone())
            .into_any_element(),
    }
}

fn paint_dot_grid(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    if w <= 0. || h <= 0. {
        return;
    }
    let step = 12.0f32;
    let mut y = 6.0f32;
    while y < h {
        let mut x = 6.0f32;
        while x < w {
            paint_circle(
                point(bounds.origin.x + px(x), bounds.origin.y + px(y)),
                px(0.8),
                color,
                window,
            );
            x += step;
        }
        y += step;
    }
}

fn paint_block_strip(
    bounds: Bounds<Pixels>,
    frac: f32,
    lit_col: Hsla,
    idle_col: Hsla,
    window: &mut Window,
) {
    let w = f32::from(bounds.size.width);
    let blk = 5.0f32;
    let gap = 2.0f32;
    let step = blk + gap;
    let count = ((w + gap) / step).floor().max(0.) as usize;
    if count == 0 {
        return;
    }
    let lit = ((frac.clamp(0., 1.) * count as f32).round() as usize).min(count);
    for i in 0..count {
        let x = bounds.origin.x + px(i as f32 * step);
        let col = if i < lit { lit_col } else { idle_col };
        paint_rounded(
            Bounds::new(point(x, bounds.origin.y), size(px(blk), px(blk))),
            px(1.25),
            col,
            window,
        );
    }
}

fn eval_cubic(
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    p3: (f32, f32),
    t: f32,
) -> (f32, f32) {
    let u = 1. - t;
    let u2 = u * u;
    let t2 = t * t;
    (
        u2 * u * p0.0 + 3. * u2 * t * p1.0 + 3. * u * t2 * p2.0 + t2 * t * p3.0,
        u2 * u * p0.1 + 3. * u2 * t * p1.1 + 3. * u * t2 * p2.1 + t2 * t * p3.1,
    )
}

fn paint_polyline(
    origin: Point<Pixels>,
    pts: &[(f32, f32)],
    width: f32,
    color: Hsla,
    dashed: bool,
    window: &mut Window,
) {
    if pts.len() < 2 {
        return;
    }
    let to_pt = |(x, y): (f32, f32)| point(origin.x + px(x), origin.y + px(y));
    if !dashed {
        let mut pb = PathBuilder::stroke(px(width));
        pb.move_to(to_pt(pts[0]));
        for &p in &pts[1..] {
            pb.line_to(to_pt(p));
        }
        if let Ok(path) = pb.build() {
            window.paint_path(path, color);
        }
        return;
    }

    // Arc-length dash sampling: 3.5px dash, 3.5px gap
    let dash_len = 3.5f32;
    let gap_len = 3.5f32;
    let cycle = dash_len + gap_len;
    let mut dist = 0.0f32;
    for w in pts.windows(2) {
        let (x0, y0) = w[0];
        let (x1, y1) = w[1];
        let seg_len = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        if seg_len <= 1e-4 {
            continue;
        }
        let mut s = 0.0f32;
        while s < seg_len {
            let phase = (dist + s) % cycle;
            if phase < dash_len {
                let rem = (dash_len - phase).min(seg_len - s);
                let t0 = s / seg_len;
                let t1 = (s + rem) / seg_len;
                let a = (x0 + (x1 - x0) * t0, y0 + (y1 - y0) * t0);
                let b = (x0 + (x1 - x0) * t1, y0 + (y1 - y0) * t1);
                let mut pb = PathBuilder::stroke(px(width));
                pb.move_to(to_pt(a));
                pb.line_to(to_pt(b));
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color);
                }
                s += rem;
            } else {
                let skip = (cycle - phase).min(seg_len - s);
                s += skip.max(0.01);
            }
        }
        dist += seg_len;
    }
}

fn paint_traveling_light(
    origin: Point<Pixels>,
    pts: &[(f32, f32)],
    phase: f32,
    color: Hsla,
    window: &mut Window,
) {
    if pts.len() < 2 {
        return;
    }
    let to_pt = |(x, y): (f32, f32)| point(origin.x + px(x), origin.y + px(y));
    let mut dists = Vec::with_capacity(pts.len());
    dists.push(0.0f32);
    for w in pts.windows(2) {
        let last = *dists.last().unwrap_or(&0.);
        dists.push(last + ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt());
    }
    let total = *dists.last().unwrap_or(&0.);
    if total <= 1. {
        return;
    }
    let head = phase * (total + 20.) - 10.;
    let half = 12.0f32;
    for i in 0..pts.len() - 1 {
        let mid = (dists[i] + dists[i + 1]) * 0.5;
        let d = (mid - head).abs();
        if d < half {
            let alpha = (1. - d / half) * 0.95;
            let mut pb = PathBuilder::stroke(px(2.0));
            pb.move_to(to_pt(pts[i]));
            pb.line_to(to_pt(pts[i + 1]));
            if let Ok(path) = pb.build() {
                window.paint_path(path, Hsla { a: alpha, ..color });
            }
        }
    }
}

fn paint_fan(
    bounds: Bounds<Pixels>,
    statuses: &[FallbackStatus],
    is_fan_out: bool,
    light_phase: f32,
    look: &Look,
    window: &mut Window,
) {
    let w = f32::from(bounds.size.width);
    let h = f32::from(bounds.size.height);
    let mid_y = h * 0.5;
    let step_y = f32::from(ROW_HEIGHT) + f32::from(ROW_GAP);
    let half_row = f32::from(ROW_HEIGHT) * 0.5;

    for (i, &st) in statuses.iter().enumerate() {
        let ry = i as f32 * step_y + half_row;
        let (p0, p1, p2, p3) = if is_fan_out {
            ((0., mid_y), (w * 0.5, mid_y), (w * 0.5, ry), (w, ry))
        } else {
            ((0., ry), (w * 0.5, ry), (w * 0.5, mid_y), (w, mid_y))
        };

        let mut pts = Vec::with_capacity(25);
        for k in 0..=24 {
            pts.push(eval_cubic(p0, p1, p2, p3, k as f32 / 24.));
        }

        if is_fan_out {
            match st {
                FallbackStatus::Answered => {
                    paint_polyline(bounds.origin, &pts, 1.5, look.ok, false, window);
                }
                FallbackStatus::Trying => {
                    paint_polyline(bounds.origin, &pts, 1.5, look.accent_soft, false, window);
                    paint_traveling_light(bounds.origin, &pts, light_phase, look.accent, window);
                }
                FallbackStatus::Failed => {
                    paint_polyline(bounds.origin, &pts, 1.25, look.fail_soft, true, window);
                }
                FallbackStatus::Skipped => {
                    paint_polyline(
                        bounds.origin,
                        &pts,
                        1.25,
                        look.link.opacity(0.5),
                        true,
                        window,
                    );
                }
                FallbackStatus::Waiting => {
                    paint_polyline(bounds.origin, &pts, 1.25, look.link, true, window);
                }
            }
        } else if st == FallbackStatus::Answered {
            paint_polyline(bounds.origin, &pts, 1.5, look.ok, false, window);
        } else {
            let col = if st == FallbackStatus::Skipped {
                look.link.opacity(0.5)
            } else {
                look.link
            };
            paint_polyline(bounds.origin, &pts, 1.25, col, true, window);
        }
    }
}

fn paint_narrow_rail(
    bounds: Bounds<Pixels>,
    statuses: &[FallbackStatus],
    light_phase: f32,
    look: &Look,
    window: &mut Window,
) {
    let step_y = f32::from(ROW_HEIGHT) + f32::from(ROW_GAP);
    let half_row = f32::from(ROW_HEIGHT) * 0.5;

    for (i, &st) in statuses.iter().enumerate() {
        let y = i as f32 * step_y + half_row;
        let corner_y = (y - 10.).max(0.);
        let mut pts = Vec::with_capacity(20);
        pts.push((20., 0.));
        pts.push((20., corner_y));
        // Quadratic bend Q20 y 30 y
        for k in 1..=8 {
            let t = k as f32 / 8.;
            let u = 1. - t;
            let qx = u * u * 20. + 2. * u * t * 20. + t * t * 30.;
            let qy = u * u * corner_y + 2. * u * t * y + t * t * y;
            pts.push((qx, qy));
        }
        pts.push((42., y));

        match st {
            FallbackStatus::Answered => {
                paint_polyline(bounds.origin, &pts, 1.5, look.ok, false, window);
            }
            FallbackStatus::Trying => {
                paint_polyline(bounds.origin, &pts, 1.5, look.accent_soft, false, window);
                paint_traveling_light(bounds.origin, &pts, light_phase, look.accent, window);
            }
            FallbackStatus::Failed => {
                paint_polyline(bounds.origin, &pts, 1.25, look.fail_soft, true, window);
            }
            FallbackStatus::Skipped => {
                paint_polyline(
                    bounds.origin,
                    &pts,
                    1.25,
                    look.link.opacity(0.5),
                    true,
                    window,
                );
            }
            FallbackStatus::Waiting => {
                paint_polyline(bounds.origin, &pts, 1.25, look.link, true, window);
            }
        }
    }
}

fn clock_icon(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 16.;
            let p = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            // Circle
            let mut pb = PathBuilder::stroke(px(1.3 * s));
            for i in 0..=20 {
                let a = (i as f32 / 20.) * std::f32::consts::TAU;
                let pt = p(8. + 6. * a.cos(), 8. + 6. * a.sin());
                if i == 0 {
                    pb.move_to(pt);
                } else {
                    pb.line_to(pt);
                }
            }
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
            let mut hands = PathBuilder::stroke(px(1.3 * s));
            hands.move_to(p(8., 4.5));
            hands.line_to(p(8., 8.));
            hands.line_to(p(10.5, 9.5));
            if let Ok(path) = hands.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(12.))
    .into_any_element()
}

fn route_icon(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 16.;
            let p = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::stroke(px(1.5 * s));
            pb.move_to(p(2.5, 8.));
            pb.line_to(p(13.5, 8.));
            pb.move_to(p(9.5, 4.));
            pb.line_to(p(13.5, 8.));
            pb.line_to(p(9.5, 12.));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}

fn bubble_icon(color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window, _| {
            let s = f32::from(b.size.width) / 16.;
            let p = |x: f32, y: f32| b.origin + point(px(x * s), px(y * s));
            let mut pb = PathBuilder::stroke(px(1.4 * s));
            pb.move_to(p(3., 4.5));
            pb.line_to(p(13., 4.5));
            pb.line_to(p(13., 10.5));
            pb.line_to(p(6.5, 10.5));
            pb.line_to(p(3.5, 13.));
            pb.line_to(p(3.5, 10.5));
            pb.line_to(p(3., 10.5));
            pb.close();
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(14.))
    .into_any_element()
}
