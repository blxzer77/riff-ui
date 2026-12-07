//! riff-uiux `UsageMeter`: plan usage and AI credits card with period radio
//! switch, stacked category meter bar with floating hover tooltip, interactive
//! category legend, daily sparkline, plan limit meters (including striped
//! unlimited tracks), and state-reactive footer action button.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::base::Progress as BaseProgress;
use gpui_kit::{
    AnyElement, App, Bounds, Context, ElementId, Entity, FocusHandle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, TextRun, Window,
    canvas, div, font, point, prelude::FluentBuilder as _, px, relative,
};

use crate::civil::CivilDate;
use crate::paint;
use crate::theme::RiffTheme;
use style::{
    ACTION_FONT_SIZE, ACTION_HEIGHT, ACTION_PAD_X, BAR_MARGIN_TOP, BAR_PAD_Y, BIG_FONT_SIZE,
    BIG_FONT_SIZE_COMPACT, BIG_LINE_HEIGHT, COMPACT_BREAKPOINT, DAILY_HEAD_FONT_SIZE,
    DAILY_MARGIN_TOP, DOT_SIZE, FIGURE_MARGIN_TOP, FOOT_FONT_SIZE, FOOT_MIN_HEIGHT,
    FOOT_PAD_BOTTOM, FOOT_PAD_LEFT, FOOT_PAD_RIGHT, FOOT_PAD_TOP, INNER_PAD_BOTTOM,
    INNER_PAD_BOTTOM_COMPACT, INNER_PAD_TOP, INNER_PAD_TOP_COMPACT, INNER_PAD_X,
    INNER_PAD_X_COMPACT, LEGEND_GAP, LEGEND_MARGIN_TOP, LEGEND_ROW_HEIGHT, LEGEND_ROW_PAD_X,
    LIMIT_LABEL_SIZE, LIMIT_VALUE_SIZE, LIMITS_GAP_X, LIMITS_GAP_Y, LIMITS_MARGIN_TOP,
    LIMITS_PAD_TOP, Look, MAX_WIDTH, NARROW_BREAKPOINT, OF_FONT_SIZE, OF_FONT_SIZE_NARROW,
    OPTION_FONT_SIZE, OPTION_HEIGHT, OPTION_PAD_X, OPTION_PAD_X_COMPACT, PCT_FONT_SIZE,
    SEG_DIVIDER, SHARE_WIDTH, SHARE_WIDTH_NARROW, SPARK_FUTURE_HEIGHT, SPARK_HEIGHT,
    SPARK_MARGIN_TOP, SUB_FONT_SIZE, SUB_LINE_HEIGHT, SWATCH_RADIUS, SWATCH_SIZE, SWITCH_PAD,
    THIN_HEIGHT, THIN_MARGIN_TOP, TITLE_FONT_SIZE, TITLE_LINE_HEIGHT, TRACK_HEIGHT, TRACK_RADIUS,
    TRAY_PAD,
};

pub type PeriodChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
pub type UpgradeHandler = Rc<dyn Fn(UsageState, &mut Window, &mut App) + 'static>;

/// Alert state of the main meter or a plan limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageState {
    Ok,
    Warn,
    Limit,
}

/// One usage category segment in the stacked bar and legend.
#[derive(Clone, Debug)]
pub struct UsageCategory {
    pub label: SharedString,
    pub value: f64,
    pub color: Option<Hsla>,
}

impl UsageCategory {
    pub fn new(label: impl Into<SharedString>, value: f64) -> Self {
        Self {
            label: label.into(),
            value,
            color: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// One thin plan-limit meter below the main usage bar.
#[derive(Clone, Debug)]
pub struct UsageLimit {
    pub label: SharedString,
    pub used: f64,
    /// `None` denotes unlimited (`"of ∞"` on a diagonal striped track).
    pub total: Option<f64>,
    pub unit: Option<SharedString>,
    pub decimals: Option<usize>,
}

impl UsageLimit {
    pub fn new(label: impl Into<SharedString>, used: f64, total: Option<f64>) -> Self {
        Self {
            label: label.into(),
            used,
            total,
            unit: None,
            decimals: None,
        }
    }

    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = Some(unit.into());
        self
    }

    pub fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = Some(decimals);
        self
    }
}

/// One period option in the header radio switch.
#[derive(Clone, Debug)]
pub struct UsagePeriod {
    pub id: SharedString,
    pub label: SharedString,
}

impl UsagePeriod {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// One daily bar in the sparkline (`value: None` renders a flat future stub).
#[derive(Clone, Debug)]
pub struct UsageDay {
    pub label: SharedString,
    pub value: Option<f64>,
}

impl UsageDay {
    pub fn new(label: impl Into<SharedString>, value: Option<f64>) -> Self {
        Self {
            label: label.into(),
            value,
        }
    }
}

/// Visual state overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct UsageMeterPin {
    pub active_category: Option<SharedString>,
    pub active_day: Option<usize>,
    pub hover_action: bool,
}

struct MeterState {
    initialized: bool,
    inner_period: Option<SharedString>,
    active_category: Option<SharedString>,
    active_day: Option<usize>,
    hovered_action: bool,
    hovered_option: Option<usize>,
    measured_width: Option<f32>,
    switch_focus: FocusHandle,
    bar_focus: FocusHandle,
    spark_focus: FocusHandle,
    /// Keeps a category's assigned palette slot stable across period switches.
    palette_slots: HashMap<SharedString, usize>,
}

impl MeterState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            initialized: false,
            inner_period: None,
            active_category: None,
            active_day: None,
            hovered_action: false,
            hovered_option: None,
            measured_width: None,
            switch_focus: cx.focus_handle(),
            bar_focus: cx.focus_handle(),
            spark_focus: cx.focus_handle(),
            palette_slots: HashMap::new(),
        }
    }

    fn slot_for(&mut self, label: &SharedString) -> usize {
        if let Some(&slot) = self.palette_slots.get(label) {
            return slot;
        }
        let slot = self.palette_slots.len() % 5;
        self.palette_slots.insert(label.clone(), slot);
        slot
    }
}

/// Plan usage and AI credits card matching riff-uiux's `UsageMeter`.
#[derive(IntoElement)]
pub struct UsageMeter {
    id: ElementId,
    total: f64,
    used: Vec<UsageCategory>,
    limits: Vec<UsageLimit>,
    periods: Vec<UsagePeriod>,
    period: Option<SharedString>,
    default_period: Option<SharedString>,
    on_period_change: Option<PeriodChangeHandler>,
    reset_at: Option<CivilDate>,
    reset_label_override: Option<SharedString>,
    daily: Vec<UsageDay>,
    on_upgrade: Option<UpgradeHandler>,
    title: SharedString,
    plan: Option<SharedString>,
    unit: SharedString,
    warn_at: f64,
    upgrade_label: SharedString,
    top_up_label: SharedString,
    width: Option<Pixels>,
    pin: UsageMeterPin,
}

impl UsageMeter {
    pub fn new(id: impl Into<ElementId>, total: f64, used: impl Into<Vec<UsageCategory>>) -> Self {
        Self {
            id: id.into(),
            total,
            used: used.into(),
            limits: Vec::new(),
            periods: Vec::new(),
            period: None,
            default_period: None,
            on_period_change: None,
            reset_at: None,
            reset_label_override: None,
            daily: Vec::new(),
            on_upgrade: None,
            title: "Usage".into(),
            plan: None,
            unit: "credits".into(),
            warn_at: 0.8,
            upgrade_label: "Upgrade".into(),
            top_up_label: "Add credits".into(),
            width: None,
            pin: UsageMeterPin::default(),
        }
    }

    pub fn limits(mut self, limits: impl Into<Vec<UsageLimit>>) -> Self {
        self.limits = limits.into();
        self
    }

    pub fn periods(mut self, periods: impl Into<Vec<UsagePeriod>>) -> Self {
        self.periods = periods.into();
        self
    }

    pub fn period(mut self, id: impl Into<SharedString>) -> Self {
        self.period = Some(id.into());
        self
    }

    pub fn default_period(mut self, id: impl Into<SharedString>) -> Self {
        self.default_period = Some(id.into());
        self
    }

    pub fn on_period_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_period_change = Some(Rc::new(handler));
        self
    }

    pub fn reset_at(mut self, date: CivilDate) -> Self {
        self.reset_at = Some(date);
        self
    }

    pub fn reset_label(mut self, label: impl Into<SharedString>) -> Self {
        self.reset_label_override = Some(label.into());
        self
    }

    pub fn daily(mut self, daily: impl Into<Vec<UsageDay>>) -> Self {
        self.daily = daily.into();
        self
    }

    pub fn on_upgrade(
        mut self,
        handler: impl Fn(UsageState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_upgrade = Some(Rc::new(handler));
        self
    }

    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = title.into();
        self
    }

    pub fn plan(mut self, plan: impl Into<SharedString>) -> Self {
        self.plan = Some(plan.into());
        self
    }

    pub fn unit(mut self, unit: impl Into<SharedString>) -> Self {
        self.unit = unit.into();
        self
    }

    pub fn warn_at(mut self, share: f64) -> Self {
        self.warn_at = share;
        self
    }

    pub fn upgrade_label(mut self, label: impl Into<SharedString>) -> Self {
        self.upgrade_label = label.into();
        self
    }

    pub fn top_up_label(mut self, label: impl Into<SharedString>) -> Self {
        self.top_up_label = label.into();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn pin(mut self, pin: UsageMeterPin) -> Self {
        self.pin = pin;
        self
    }
}

pub(crate) fn finite(v: f64) -> f64 {
    if v.is_finite() { v } else { 0. }
}

pub(crate) fn format_num(value: f64, decimals: usize) -> String {
    let v = finite(value);
    let scale = 10f64.powi(decimals as i32);
    let rounded = (v * scale).round() / scale;
    let clean = if rounded == 0. { 0. } else { rounded };
    let neg = clean.is_sign_negative();
    let abs = clean.abs();
    let raw = format!("{abs:.decimals$}");
    let (int_part, frac_part) = match raw.split_once('.') {
        Some((a, b)) => (a, Some(b)),
        None => (raw.as_str(), None),
    };
    let int_u: u64 = int_part.parse().unwrap_or(0);
    let grouped = paint::format_grouped(int_u);
    let sign = if neg { "-" } else { "" };
    match frac_part {
        Some(frac) => format!("{sign}{grouped}.{frac}"),
        None => format!("{sign}{grouped}"),
    }
}

pub(crate) fn with_unit(val: &str, unit: &str) -> String {
    if unit.is_empty() {
        val.to_owned()
    } else {
        format!("{val}\u{a0}{unit}")
    }
}

pub(crate) fn format_category_value(val: f64) -> String {
    let v = finite(val);
    if v > 0. && v < 1. {
        "<1".to_owned()
    } else {
        format_num(v, 0)
    }
}

pub(crate) fn classify_state(ratio: f64, warn_at: f64) -> UsageState {
    if ratio >= 1. {
        UsageState::Limit
    } else if ratio >= warn_at {
        UsageState::Warn
    } else {
        UsageState::Ok
    }
}

pub(crate) fn format_reset_date(date: CivilDate, now_ms: i64) -> String {
    // Compare against noon UTC of the target civil date so day rounding matches
    // `"YYYY-MM-DDT12:00:00Z"` across timezones.
    let target_ms = date.days_since_epoch() * 86_400_000 + 43_200_000;
    let diff = ((target_ms - now_ms) as f64 / 86_400_000.).ceil() as i64;
    if diff <= 0 {
        "Resets today".to_owned()
    } else if diff == 1 {
        "Resets tomorrow".to_owned()
    } else if diff > 60 {
        format!("Resets {}", date.format_short_year())
    } else {
        format!("Resets in {diff}\u{a0}days")
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn status_dot(color: Hsla, halo: Option<gpui_kit::BoxShadow>) -> AnyElement {
    div()
        .flex_none()
        .size(DOT_SIZE)
        .rounded(px(999.))
        .bg(color)
        .when_some(halo, |el, s| el.shadow(vec![s]))
        .into_any_element()
}

fn unlimited_stripe_bar(track_color: Hsla, margin_top: Pixels) -> AnyElement {
    div()
        .w_full()
        .h(THIN_HEIGHT)
        .mt(margin_top)
        .rounded(px(2.))
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window, _| {
                    // CSS: repeating-linear-gradient(-45deg, track 0 3px, transparent 3px 6px)
                    // Along the horizontal axis, 3px perpendicular = 3 * sqrt(2) ≈ 4.2426px.
                    let w = f32::from(bounds.size.width);
                    let h = f32::from(bounds.size.height);
                    let step = 6. * std::f32::consts::SQRT_2;
                    let band = 3. * std::f32::consts::SQRT_2;
                    let mut pb = PathBuilder::fill();
                    let mut x = -h;
                    while x < w + h {
                        let p0 = bounds.origin + point(px(x), px(h));
                        let p1 = bounds.origin + point(px(x + band), px(h));
                        let p2 = bounds.origin + point(px(x + band + h), px(0.));
                        let p3 = bounds.origin + point(px(x + h), px(0.));
                        pb.move_to(p0);
                        pb.line_to(p1);
                        pb.line_to(p2);
                        pb.line_to(p3);
                        pb.close();
                        x += step;
                    }
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, track_color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

impl RenderOnce for UsageMeter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();

        let state: Entity<MeterState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| MeterState::new(cx));

        let initial_period = self
            .default_period
            .clone()
            .or_else(|| self.periods.first().map(|p| p.id.clone()));

        // Resolve category colors stably through state.
        let resolved_cats: Vec<(SharedString, f64, Hsla)> = state.update(cx, |s, _| {
            if !s.initialized {
                s.initialized = true;
                s.inner_period = initial_period;
            }
            self.used
                .iter()
                .map(|c| {
                    let color = c
                        .color
                        .unwrap_or_else(|| look.palette[s.slot_for(&c.label)]);
                    (c.label.clone(), finite(c.value).max(0.), color)
                })
                .collect()
        });

        let (
            current_period,
            active_category_state,
            active_day_state,
            hovered_action,
            hovered_option,
            measured_width,
            switch_focus,
            bar_focus,
            spark_focus,
        ) = {
            let s = state.read(cx);
            (
                self.period.clone().or_else(|| s.inner_period.clone()),
                s.active_category.clone(),
                s.active_day,
                s.hovered_action,
                s.hovered_option,
                s.measured_width,
                s.switch_focus.clone(),
                s.bar_focus.clone(),
                s.spark_focus.clone(),
            )
        };

        let active_category = self.pin.active_category.clone().or(active_category_state);
        let active_day = self.pin.active_day.or(active_day_state);
        let width_px = self.width.map(f32::from).or(measured_width);
        let compact = width_px.map(|w| w <= COMPACT_BREAKPOINT).unwrap_or(false);
        let narrow = width_px.map(|w| w <= NARROW_BREAKPOINT).unwrap_or(false);

        let total = finite(self.total).max(0.);
        let used_sum: f64 = resolved_cats.iter().map(|(_, v, _)| *v).sum();
        let ratio = if total > 0. {
            used_sum / total
        } else if used_sum > 0. {
            f64::INFINITY
        } else {
            0.
        };
        let usage_state = classify_state(ratio, self.warn_at);
        let strong = usage_state != UsageState::Ok;
        let denom = total.max(used_sum).max(1.);
        let pct_val = (ratio * 100.).min(1000.);
        let pct_text = if pct_val > 999. {
            ">999%".to_owned()
        } else {
            format!("{}%", format_num(pct_val, 0))
        };

        let reset_text = self.reset_label_override.clone().or_else(|| {
            self.reset_at
                .map(|d| SharedString::from(format_reset_date(d, now_millis())))
        });

        // ---- Header ----
        let heading = div()
            .flex_1()
            .min_w_0()
            .pt(px(2.))
            .flex()
            .flex_col()
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(TITLE_FONT_SIZE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(TITLE_LINE_HEIGHT)
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .when(self.plan.is_some() || reset_text.is_some(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(SUB_FONT_SIZE)
                        .line_height(SUB_LINE_HEIGHT)
                        .text_color(look.muted)
                        .when_some(self.plan.clone(), |sub, plan| sub.child(plan))
                        .when(self.plan.is_some() && reset_text.is_some(), |sub| {
                            sub.child(div().mx(px(6.)).text_color(look.faint).child("·"))
                        })
                        .when_some(reset_text.clone(), |sub, r| {
                            sub.child(
                                div()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(r),
                            )
                        }),
                )
            });

        let switch_el = if self.periods.len() > 1 {
            let controlled_period = self.period.is_some();
            let periods_key = Rc::new(self.periods.clone());
            let cur_p_key = current_period.clone();
            let state_key = state.clone();
            let on_change_key = self.on_period_change.clone();

            let mut sw = div()
                .id((self.id.clone(), "switch"))
                .role(Role::RadioGroup)
                .aria_label("Period")
                .track_focus(&switch_focus)
                .relative()
                .flex_none()
                .flex()
                .flex_row()
                .items_center()
                .p(SWITCH_PAD)
                .rounded(look.switch_radius)
                .bg(look.well)
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(look.switch_radius)
                        .border_1()
                        .border_color(look.line),
                )
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let key = ev.keystroke.key.as_str();
                    let idx = periods_key
                        .iter()
                        .position(|p| Some(&p.id) == cur_p_key.as_ref())
                        .unwrap_or(0);
                    let len = periods_key.len();
                    let next_idx = match key {
                        "right" | "down" => Some((idx + 1) % len),
                        "left" | "up" => Some((idx + len - 1) % len),
                        _ => None,
                    };
                    if let Some(ni) = next_idx {
                        let next_id = periods_key[ni].id.clone();
                        if !controlled_period {
                            let nid = next_id.clone();
                            state_key.update(cx, |s, cx| {
                                s.inner_period = Some(nid);
                                s.active_category = None;
                                s.active_day = None;
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_change_key {
                            cb(&next_id, window, cx);
                        }
                        cx.stop_propagation();
                    }
                });

            for (i, period) in self.periods.iter().enumerate() {
                let is_checked = current_period.as_ref() == Some(&period.id);
                let is_hovered = hovered_option == Some(i);
                let pid = period.id.clone();
                let st_click = state.clone();
                let st_hover = state.clone();
                let on_change = self.on_period_change.clone();
                let fg = if is_checked || is_hovered {
                    look.ink
                } else {
                    look.muted
                };

                let mut opt = div()
                    .id((self.id.clone(), format!("period-{i}")))
                    .role(Role::RadioButton)
                    .aria_label(period.label.clone())
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(OPTION_HEIGHT)
                    .px(if compact {
                        OPTION_PAD_X_COMPACT
                    } else {
                        OPTION_PAD_X
                    })
                    .rounded(look.pill_radius)
                    .text_size(OPTION_FONT_SIZE)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .on_hover(move |hovered, _, cx| {
                        st_hover.update(cx, |s, cx| {
                            let next = if *hovered {
                                Some(i)
                            } else if s.hovered_option == Some(i) {
                                None
                            } else {
                                s.hovered_option
                            };
                            if s.hovered_option != next {
                                s.hovered_option = next;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(move |_, window, cx| {
                        if !is_checked {
                            if !controlled_period {
                                let p = pid.clone();
                                st_click.update(cx, |s, cx| {
                                    s.inner_period = Some(p);
                                    s.active_category = None;
                                    s.active_day = None;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &on_change {
                                cb(&pid, window, cx);
                            }
                        }
                    })
                    .child(period.label.clone());

                if compact {
                    opt = opt.flex_grow(1.).min_w_0();
                }
                if is_checked {
                    opt = opt.bg(look.pill_bg).shadow(look.pill_shadow.clone());
                }

                sw = sw.child(opt);
            }
            Some(sw)
        } else {
            None
        };

        let head = div()
            .flex()
            .when(compact, |el| el.flex_col().items_stretch())
            .when(!compact, |el| el.flex_row().items_start().justify_between())
            .gap(px(12.))
            .child(heading)
            .when_some(switch_el, |el, sw| el.child(sw));

        // ---- Big Figure Row ----
        let big_size = if compact {
            BIG_FONT_SIZE_COMPACT
        } else {
            BIG_FONT_SIZE
        };
        let of_size = if narrow {
            OF_FONT_SIZE_NARROW
        } else {
            OF_FONT_SIZE
        };
        let pct_color = match usage_state {
            UsageState::Ok => look.text,
            UsageState::Warn => look.warn_text,
            UsageState::Limit => look.ink,
        };
        let pct_halo = (usage_state == UsageState::Limit).then(|| look.warn_halo.clone());

        let big_text_el = tracked_tabular_text_el(
            format_num(used_sum, 0),
            font_family.clone(),
            big_size,
            BIG_LINE_HEIGHT,
            FontWeight::SEMIBOLD,
            big_size * -0.02,
            look.ink,
            window,
        );

        let figure = div()
            .mt(FIGURE_MARGIN_TOP)
            .flex()
            .flex_row()
            .items_end()
            .justify_between()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_end()
                    .gap_x(px(6.))
                    .min_w_0()
                    .child(big_text_el)
                    .child(
                        div()
                            .mb(px(2.))
                            .text_size(of_size)
                            .line_height(px(19.))
                            .text_color(look.muted)
                            .font_features(paint::tabular_figures())
                            .whitespace_nowrap()
                            .child(format!(
                                "of {}",
                                with_unit(&format_num(total, 0), &self.unit)
                            )),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .mb(px(2.))
                    .h(px(19.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.))
                    .text_size(PCT_FONT_SIZE)
                    .line_height(px(19.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(pct_color)
                    .font_features(paint::tabular_figures())
                    .when(strong, |el| el.child(status_dot(look.warn, pct_halo)))
                    .child(pct_text),
            );

        // ---- Stacked Category Bar ----
        let mut segments = Vec::with_capacity(resolved_cats.len());
        let mut cursor_frac = 0.0f32;
        for (label, val, color) in &resolved_cats {
            let frac = (*val / denom) as f32;
            segments.push((label.clone(), *val, *color, cursor_frac, frac));
            cursor_frac += frac;
        }
        let has_active_cat = active_category
            .as_ref()
            .map(|ac| segments.iter().any(|(l, _, _, _, _)| l == ac))
            .unwrap_or(false);

        let mut track = div()
            .id((self.id.clone(), "track"))
            .role(Role::Meter)
            .aria_label(format!(
                "{} of {} {}",
                format_num(used_sum, 0),
                format_num(total, 0),
                self.unit
            ))
            .flex()
            .flex_row()
            .w_full()
            .h(TRACK_HEIGHT)
            .rounded(TRACK_RADIUS)
            .overflow_hidden()
            .bg(look.track);

        for (i, (label, _val, color, _left, frac)) in segments.iter().enumerate() {
            let is_active = active_category.as_ref() == Some(label);
            let dimmed = has_active_cat && !is_active;
            let st_h = state.clone();
            let lbl = label.clone();

            track = track.child(
                div()
                    .id((self.id.clone(), format!("seg-{i}")))
                    .relative()
                    .flex_none()
                    .h_full()
                    .w(relative(*frac))
                    .bg(*color)
                    .overflow_hidden()
                    .when(dimmed, |el| el.opacity(0.28))
                    .on_hover(move |hovered, _, cx| {
                        st_h.update(cx, |s, cx| {
                            let next = if *hovered {
                                Some(lbl.clone())
                            } else if s.active_category.as_ref() == Some(&lbl) {
                                None
                            } else {
                                s.active_category.clone()
                            };
                            if s.active_category != next {
                                s.active_category = next;
                                cx.notify();
                            }
                        });
                    })
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .w(SEG_DIVIDER)
                            .bg(look.card),
                    ),
            );
        }

        // Floating tooltip above active segment
        let active_seg = active_category
            .as_ref()
            .and_then(|ac| segments.iter().find(|(l, _, _, _, _)| l == ac).cloned());
        let bar_tip = active_seg.map(|(label, val, color, left, frac)| {
            let center_pct = (left + frac * 0.5).clamp(0.15, 0.85);
            let share = if used_sum > 0. {
                (val / used_sum) * 100.
            } else {
                0.
            };
            div()
                .absolute()
                .bottom(px(18. + 6.))
                .left(relative(center_pct))
                .ml(px(-72.))
                .py(px(7.))
                .px(px(10.))
                .bg(look.tip_bg)
                .border_1()
                .border_color(look.tip_border)
                .rounded(look.tip_radius)
                .shadow(look.tip_shadow.clone())
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(12.))
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(
                            div()
                                .flex_none()
                                .size(SWATCH_SIZE)
                                .rounded(SWATCH_RADIUS)
                                .bg(color),
                        )
                        .child(label),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .font_features(paint::tabular_figures())
                        .whitespace_nowrap()
                        .child(with_unit(&format_category_value(val), &self.unit))
                        .child(
                            div()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(look.muted)
                                .child(format!(" · {}%", format_num(share, 0))),
                        ),
                )
        });

        let cats_for_bar_key: Rc<Vec<SharedString>> = Rc::new(
            resolved_cats
                .iter()
                .filter(|(_, v, _)| *v > 0.)
                .map(|(l, _, _)| l.clone())
                .collect(),
        );
        let st_bar_key = state.clone();
        let active_cat_key = active_category.clone();

        let bar_focused = bar_focus.is_focused(window);
        let bar = div()
            .id((self.id.clone(), "bar"))
            .role(Role::Group)
            .track_focus(&bar_focus)
            .relative()
            .mt(BAR_MARGIN_TOP)
            .py(BAR_PAD_Y)
            .rounded(px(6.))
            .when(bar_focused, |el| {
                el.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(6.))
                        .border_2()
                        .border_color(look.focus),
                )
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                if cats_for_bar_key.is_empty() {
                    return;
                }
                let key = ev.keystroke.key.as_str();
                let idx = active_cat_key
                    .as_ref()
                    .and_then(|ac| cats_for_bar_key.iter().position(|l| l == ac));
                let next = match key {
                    "right" => Some(Some(
                        cats_for_bar_key
                            [(idx.map(|i| i + 1).unwrap_or(0)) % cats_for_bar_key.len()]
                        .clone(),
                    )),
                    "left" => Some(Some(
                        cats_for_bar_key[(idx
                            .map(|i| i + cats_for_bar_key.len() - 1)
                            .unwrap_or(cats_for_bar_key.len() - 1))
                            % cats_for_bar_key.len()]
                        .clone(),
                    )),
                    "escape" => Some(None),
                    _ => None,
                };
                if let Some(val) = next {
                    st_bar_key.update(cx, |s, cx| {
                        s.active_category = val;
                        cx.notify();
                    });
                    cx.stop_propagation();
                }
            })
            .child(track)
            .when_some(bar_tip, |el, tip| el.child(tip));

        // ---- Category Legend ----
        let share_w = if narrow {
            SHARE_WIDTH_NARROW
        } else {
            SHARE_WIDTH
        };
        let mut legend = div()
            .id((self.id.clone(), "legend"))
            .role(Role::List)
            .aria_label("By category")
            .mt(LEGEND_MARGIN_TOP)
            .flex()
            .flex_col();

        for (i, (label, val, color)) in resolved_cats.iter().enumerate() {
            let is_active = active_category.as_ref() == Some(label);
            let dimmed = has_active_cat && !is_active;
            let share = if used_sum > 0. {
                (*val / used_sum) * 100.
            } else {
                0.
            };
            let st_h = state.clone();
            let lbl = label.clone();

            legend = legend.child(
                div()
                    .id((self.id.clone(), format!("leg-{i}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(LEGEND_GAP)
                    .h(LEGEND_ROW_HEIGHT)
                    .mx(-LEGEND_ROW_PAD_X)
                    .px(LEGEND_ROW_PAD_X)
                    .rounded(look.item_radius)
                    .bg(if is_active {
                        look.hover
                    } else {
                        Hsla::transparent_black()
                    })
                    .when(dimmed, |el| el.opacity(0.45))
                    .on_hover(move |hovered, _, cx| {
                        st_h.update(cx, |s, cx| {
                            let next = if *hovered {
                                Some(lbl.clone())
                            } else if s.active_category.as_ref() == Some(&lbl) {
                                None
                            } else {
                                s.active_category.clone()
                            };
                            if s.active_category != next {
                                s.active_category = next;
                                cx.notify();
                            }
                        });
                    })
                    .child(
                        div()
                            .flex_none()
                            .size(SWATCH_SIZE)
                            .rounded(SWATCH_RADIUS)
                            .bg(*color),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_color(look.text)
                            .child(label.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .font_features(paint::tabular_figures())
                            .child(format_category_value(*val)),
                    )
                    .child(
                        div()
                            .flex_none()
                            .w(share_w)
                            .flex()
                            .justify_end()
                            .text_color(look.muted)
                            .font_features(paint::tabular_figures())
                            .child(format!("{}%", format_num(share, 0))),
                    ),
            );
        }

        // ---- Daily Sparkline ----
        let daily_el = if !self.daily.is_empty() {
            let max_day = self
                .daily
                .iter()
                .filter_map(|d| d.value.map(finite))
                .fold(1.0f64, f64::max);
            let present: Vec<f64> = self
                .daily
                .iter()
                .filter_map(|d| d.value.map(finite))
                .collect();
            let avg = if present.is_empty() {
                0.
            } else {
                present.iter().sum::<f64>() / present.len() as f64
            };
            let spark_gap = if self.daily.len() <= 14 {
                px(5.)
            } else if self.daily.len() > 120 {
                px(0.)
            } else if self.daily.len() > 45 {
                px(1.)
            } else {
                px(2.)
            };

            let read_el = if let Some(d) = active_day.and_then(|i| self.daily.get(i)) {
                let val_txt = match d.value {
                    None => "–".to_owned(),
                    Some(v) => with_unit(&format_num(v, 0), &self.unit),
                };
                div()
                    .flex()
                    .flex_row()
                    .font_features(paint::tabular_figures())
                    .child(format!("{} · ", d.label))
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(val_txt),
                    )
            } else {
                div()
                    .flex()
                    .flex_row()
                    .font_features(paint::tabular_figures())
                    .child("Avg ")
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(format_num(avg, 0)),
                    )
                    .child(" / day")
            };

            let day_len = self.daily.len();
            let st_spark_key = state.clone();
            let mut spark = div()
                .id((self.id.clone(), "spark"))
                .role(Role::Image)
                .track_focus(&spark_focus)
                .mt(SPARK_MARGIN_TOP)
                .h(SPARK_HEIGHT)
                .flex()
                .flex_row()
                .items_stretch()
                .gap(spark_gap)
                .rounded(px(4.))
                .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                    let key = ev.keystroke.key.as_str();
                    let next = match key {
                        "right" => Some(Some(
                            active_day
                                .map(|i| (i + 1).min(day_len.saturating_sub(1)))
                                .unwrap_or(0),
                        )),
                        "left" => Some(Some(
                            active_day
                                .map(|i| i.saturating_sub(1))
                                .unwrap_or(day_len.saturating_sub(1)),
                        )),
                        "escape" => Some(None),
                        _ => None,
                    };
                    if let Some(val) = next {
                        st_spark_key.update(cx, |s, cx| {
                            s.active_day = val;
                            cx.notify();
                        });
                        cx.stop_propagation();
                    }
                });

            let has_day_hover = active_day.is_some();
            for (i, day) in self.daily.iter().enumerate() {
                let is_active = active_day == Some(i);
                let dimmed = has_day_hover && !is_active;
                let st_day = state.clone();

                let bar_child = match day.value {
                    None => div()
                        .w_full()
                        .h(SPARK_FUTURE_HEIGHT)
                        .rounded(px(2.))
                        .bg(if is_active { look.accent } else { look.track })
                        .when(dimmed, |el| el.opacity(0.6)),
                    Some(v) => {
                        let frac = ((finite(v) / max_day) as f32).clamp(0.04, 1.);
                        div()
                            .w_full()
                            .h(relative(frac))
                            .rounded(px(2.))
                            .bg(if is_active { look.accent } else { look.spark })
                            .when(dimmed, |el| el.opacity(0.6))
                    }
                };

                spark = spark.child(
                    div()
                        .id((self.id.clone(), format!("day-{i}")))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_end()
                        .on_hover(move |hovered, _, cx| {
                            st_day.update(cx, |s, cx| {
                                let next = if *hovered {
                                    Some(i)
                                } else if s.active_day == Some(i) {
                                    None
                                } else {
                                    s.active_day
                                };
                                if s.active_day != next {
                                    s.active_day = next;
                                    cx.notify();
                                }
                            });
                        })
                        .child(bar_child),
                );
            }

            Some(
                div()
                    .mt(DAILY_MARGIN_TOP)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .justify_between()
                            .gap(px(12.))
                            .text_size(DAILY_HEAD_FONT_SIZE)
                            .text_color(look.muted)
                            .whitespace_nowrap()
                            .child("Per day")
                            .child(read_el),
                    )
                    .child(spark),
            )
        } else {
            None
        };

        // ---- Plan Limits ----
        let limits_el = if !self.limits.is_empty() {
            let cols = if compact { 1 } else { self.limits.len().min(3) };
            let mut rows_wrap = div()
                .id((self.id.clone(), "limits"))
                .role(Role::List)
                .aria_label("Plan limits")
                .mt(LIMITS_MARGIN_TOP)
                .pt(LIMITS_PAD_TOP)
                .border_t_1()
                .border_color(look.line)
                .flex()
                .flex_col()
                .gap(LIMITS_GAP_Y);

            for (row_idx, chunk) in self.limits.chunks(cols).enumerate() {
                let mut row_el = div().flex().flex_row().gap(LIMITS_GAP_X).w_full();
                for (col_idx, lim) in chunk.iter().enumerate() {
                    let unlimited = lim.total.map(|t| !t.is_finite()).unwrap_or(true);
                    let used_val = finite(lim.used);
                    let total_val = lim.total.filter(|t| t.is_finite()).unwrap_or(0.);
                    let decimals = lim.decimals.unwrap_or_else(|| {
                        let used_int = used_val.fract() == 0.;
                        let total_int = unlimited || total_val.fract() == 0.;
                        if used_int && total_int { 0 } else { 1 }
                    });
                    let lim_ratio = if unlimited {
                        0.
                    } else {
                        used_val / total_val.max(1e-9)
                    };
                    let lim_state = if unlimited {
                        UsageState::Ok
                    } else {
                        classify_state(lim_ratio, self.warn_at)
                    };
                    let total_str = if unlimited {
                        "∞".to_owned()
                    } else {
                        let t_dec = if total_val.fract() == 0. { 0 } else { decimals };
                        format_num(total_val, t_dec)
                    };
                    let of_str = if unlimited {
                        " of ∞".to_owned()
                    } else {
                        let unit = lim.unit.as_deref().unwrap_or("");
                        format!(" of {}", with_unit(&total_str, unit))
                    };

                    let lim_halo = (lim_state == UsageState::Limit).then(|| look.warn_halo.clone());

                    let label_row = div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .min_w_0()
                        .text_size(LIMIT_LABEL_SIZE)
                        .text_color(look.muted)
                        .whitespace_nowrap()
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(lim.label.clone()),
                        )
                        .when(lim_state != UsageState::Ok, |el| {
                            el.child(status_dot(look.warn, lim_halo))
                        });

                    let val_row = div()
                        .flex()
                        .flex_row()
                        .items_baseline()
                        .text_size(if compact { px(12.5) } else { LIMIT_VALUE_SIZE })
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.ink)
                        .font_features(paint::tabular_figures())
                        .child(format_num(used_val, decimals))
                        .child(
                            div()
                                .font_weight(FontWeight::NORMAL)
                                .text_color(look.muted)
                                .child(of_str),
                        );

                    let thin_mt = if compact { px(6.) } else { THIN_MARGIN_TOP };
                    let thin_bar = if unlimited {
                        unlimited_stripe_bar(look.track, thin_mt)
                    } else {
                        let frac = (used_val / total_val.max(1e-9)).clamp(0., 1.) as f32;
                        let pct = (frac * 100.).round();
                        BaseProgress::new((self.id.clone(), format!("lim-{row_idx}-{col_idx}")))
                            .value(pct)
                            .accessibility_label(lim.label.clone())
                            .w_full()
                            .h(THIN_HEIGHT)
                            .mt(thin_mt)
                            .rounded(px(2.))
                            .bg(look.track)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(frac))
                                    .rounded(px(2.))
                                    .bg(look.fill),
                            )
                            .into_any_element()
                    };

                    let cell = if compact {
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(12.))
                                    .child(label_row)
                                    .child(val_row),
                            )
                            .child(thin_bar)
                    } else {
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(label_row)
                            .child(val_row)
                            .child(thin_bar)
                    };

                    row_el = row_el.child(cell);
                }
                // Fill remaining slots in partial last row so columns keep equal widths
                for _ in chunk.len()..cols {
                    row_el = row_el.child(div().flex_1().min_w_0());
                }
                rows_wrap = rows_wrap.child(row_el);
            }
            Some(rows_wrap)
        } else {
            None
        };

        // ---- Inner White Card ----
        let card = div()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow)
            .overflow_hidden()
            .child(
                div()
                    .pt(if compact {
                        INNER_PAD_TOP_COMPACT
                    } else {
                        INNER_PAD_TOP
                    })
                    .px(if compact {
                        INNER_PAD_X_COMPACT
                    } else {
                        INNER_PAD_X
                    })
                    .pb(if compact {
                        INNER_PAD_BOTTOM_COMPACT
                    } else {
                        INNER_PAD_BOTTOM
                    })
                    .flex()
                    .flex_col()
                    .child(head)
                    .child(figure)
                    .child(bar)
                    .child(legend)
                    .when_some(daily_el, |el, d| el.child(d))
                    .when_some(limits_el, |el, l| el.child(l)),
            );

        // ---- Footer ----
        let left_val = (total - used_sum).max(0.);
        let foot_halo = (usage_state == UsageState::Limit).then(|| look.warn_halo.clone());
        let status_el = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(7.))
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .font_features(paint::tabular_figures())
            .when(strong, |el| el.child(status_dot(look.warn, foot_halo)))
            .map(|el| match usage_state {
                UsageState::Limit => el
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Limit reached"),
                    )
                    .when(used_sum > total, |el| {
                        el.child(
                            div()
                                .text_color(look.muted)
                                .child(with_unit(&format_num(used_sum - total, 0), "over")),
                        )
                    }),
                UsageState::Warn => el
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child("Running low"),
                    )
                    .child(div().text_color(look.muted).child(format!(
                        "{} left",
                        with_unit(&format_num(left_val, 0), &self.unit)
                    ))),
                UsageState::Ok => el.child(format!(
                    "{} left",
                    with_unit(&format_num(left_val, 0), &self.unit)
                )),
            });

        let act_hovered = hovered_action || self.pin.hover_action;
        let st_act_hover = state.clone();
        let on_upgrade = self.on_upgrade.clone();
        let act_label = if strong {
            self.top_up_label
        } else {
            self.upgrade_label
        };

        let mut act_btn = div()
            .id((self.id.clone(), "action"))
            .role(Role::Button)
            .flex_none()
            .h(ACTION_HEIGHT)
            .px(ACTION_PAD_X)
            .rounded(look.action_radius)
            .flex()
            .items_center()
            .justify_center()
            .text_size(ACTION_FONT_SIZE)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .cursor_pointer()
            .on_hover(move |hovered, _, cx| {
                st_act_hover.update(cx, |s, cx| {
                    if s.hovered_action != *hovered {
                        s.hovered_action = *hovered;
                        cx.notify();
                    }
                });
            })
            .on_click(move |_, window, cx| {
                if let Some(cb) = &on_upgrade {
                    cb(usage_state, window, cx);
                }
            })
            .child(act_label);

        if strong {
            act_btn = act_btn
                .bg(look.action_strong_bg)
                .text_color(look.action_strong_fg)
                .shadow(look.action_strong_shadow)
                .when(act_hovered, |el| el.opacity(0.88));
        } else {
            act_btn = act_btn
                .bg(if act_hovered { look.hover } else { look.card })
                .text_color(look.ink)
                .shadow(look.action_shadow);
        }

        let foot = div()
            .min_h(FOOT_MIN_HEIGHT)
            .pt(FOOT_PAD_TOP)
            .pr(FOOT_PAD_RIGHT)
            .pb(FOOT_PAD_BOTTOM)
            .pl(FOOT_PAD_LEFT)
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .text_size(FOOT_FONT_SIZE)
            .text_color(look.muted)
            .child(status_el)
            .child(act_btn);

        let st_measure = state.clone();
        let measure_layer = canvas(
            move |bounds, _, cx| {
                let w = f32::from(bounds.size.width);
                if w > 0. {
                    let prev = st_measure.read(cx).measured_width;
                    if prev.map(|p| (p - w).abs() > 0.5).unwrap_or(true) {
                        let st = st_measure.clone();
                        cx.defer(move |cx| {
                            st.update(cx, |s, cx| {
                                s.measured_width = Some(w);
                                cx.notify();
                            });
                        });
                    }
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let mut root = div()
            .id(self.id)
            .relative()
            .p(TRAY_PAD)
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(font_family)
            .text_size(px(13.))
            .line_height(relative(1.45))
            .text_color(look.text)
            .flex()
            .flex_col()
            .child(measure_layer)
            .child(card)
            .child(foot);

        if let Some(w) = self.width {
            root = root.w(w);
        } else {
            root = root.w_full().max_w(MAX_WIDTH);
        }

        root
    }
}

#[allow(clippy::too_many_arguments)]
fn tracked_tabular_text_el(
    text: impl Into<SharedString>,
    font_family: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    letter_spacing: Pixels,
    color: Hsla,
    window: &mut Window,
) -> AnyElement {
    let text: SharedString = text.into();
    let mut f = font(font_family);
    f.weight = weight;
    f.features = paint::tabular_figures();
    let run = TextRun {
        len: text.len(),
        font: f,
        color,
        ..Default::default()
    };
    let line = window
        .text_system()
        .shape_line(text, font_size, &[run], None);
    let glyph_count: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
    let total_w = (line.width + letter_spacing * glyph_count as f32).max(px(0.));
    let line_rc = std::sync::Arc::new(line);

    div()
        .flex_none()
        .w(total_w)
        .h(line_height)
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let ascent = line_rc.ascent.round();
                    let descent = line_rc.descent.round();
                    let box_h = ascent + descent;
                    let baseline = bounds.top() + (bounds.size.height - box_h) * 0.5 + ascent;
                    let sf = window.scale_factor();
                    let snapped = px((f32::from(baseline) * sf + 0.5).floor() / sf);
                    let origin = point(bounds.left(), snapped);
                    let mut idx = 0usize;
                    for run in &line_rc.runs {
                        for glyph in &run.glyphs {
                            let pos = origin
                                + glyph.position
                                + point(letter_spacing * idx as f32, px(0.));
                            let _ =
                                window.paint_glyph(pos, run.font_id, glyph.id, font_size, color);
                            idx += 1;
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
