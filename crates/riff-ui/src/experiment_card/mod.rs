//! riff-uiux `ExperimentCard`: compact A/B test summary card that unfolds to
//! show a metric switcher, ranked variant bars linked to the header mini-chart,
//! and one-click winner selection with a tray ship action.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, font, point, prelude::FluentBuilder as _, px,
    relative,
};

use crate::paint::{format_grouped, hex, mix, paint_circle, tabular_figures};
use crate::theme::RiffTheme;
use style::{Look, MAX_WIDTH};

/// Semantic color tone for status tags and lift pills in [`ExperimentCard`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExperimentTone {
    Red,
    Amber,
    Green,
    Blue,
    Violet,
    #[default]
    Gray,
}

/// Status chip displayed below the experiment title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExperimentStatus {
    pub label: SharedString,
    pub tone: ExperimentTone,
}

impl ExperimentStatus {
    pub fn new(label: impl Into<SharedString>, tone: ExperimentTone) -> Self {
        Self {
            label: label.into(),
            tone,
        }
    }
}

pub type MetricFormatter = Rc<dyn Fn(f64) -> String + 'static>;

fn default_metric_fmt(n: f64) -> String {
    if !n.is_finite() {
        return "—".to_owned();
    }
    let tenths = (n * 10.0).round() as i64;
    let neg = tenths < 0;
    let abs = tenths.unsigned_abs();
    let whole = abs / 10;
    let frac = abs % 10;
    let sign = if neg { "-" } else { "" };
    if frac == 0 {
        format!("{sign}{}", format_grouped(whole))
    } else {
        format!("{sign}{}.{frac}", format_grouped(whole))
    }
}

/// One metric offered in the [`ExperimentCard`] switch.
#[derive(Clone)]
pub struct ExperimentMetric {
    pub id: SharedString,
    pub label: SharedString,
    pub lower_is_better: bool,
    format: MetricFormatter,
}

impl ExperimentMetric {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            lower_is_better: false,
            format: Rc::new(default_metric_fmt),
        }
    }

    pub fn lower_is_better(mut self, lower: bool) -> Self {
        self.lower_is_better = lower;
        self
    }

    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Rc::new(f);
        self
    }

    pub fn format_value(&self, v: f64) -> String {
        (self.format)(v)
    }
}

/// One variant tested in [`ExperimentCard`].
#[derive(Clone, Debug)]
pub struct ExperimentVariant {
    pub id: SharedString,
    pub key: SharedString,
    pub name: SharedString,
    pub control: bool,
    pub visitors: Option<u64>,
    pub values: HashMap<SharedString, f64>,
    pub confidence: HashMap<SharedString, f64>,
    pub color: Option<Hsla>,
}

impl ExperimentVariant {
    pub fn new(
        id: impl Into<SharedString>,
        key: impl Into<SharedString>,
        name: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            key: key.into(),
            name: name.into(),
            control: false,
            visitors: None,
            values: HashMap::new(),
            confidence: HashMap::new(),
            color: None,
        }
    }

    pub fn control(mut self, control: bool) -> Self {
        self.control = control;
        self
    }

    pub fn visitors(mut self, visitors: u64) -> Self {
        self.visitors = Some(visitors);
        self
    }

    pub fn value(mut self, metric_id: impl Into<SharedString>, value: f64) -> Self {
        if value.is_finite() {
            self.values.insert(metric_id.into(), value);
        }
        self
    }

    pub fn confidence(mut self, metric_id: impl Into<SharedString>, pct: f64) -> Self {
        if pct.is_finite() {
            self.confidence.insert(metric_id.into(), pct);
        }
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// How [`ExperimentCard`] unfolds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExperimentTrigger {
    #[default]
    Hover,
    Click,
}

pub type MetricChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App) + 'static>;
pub type WinnerChangeHandler = Rc<dyn Fn(Option<&SharedString>, &mut Window, &mut App) + 'static>;
pub type OpenChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;
pub type ActionLabelFn = Rc<dyn Fn(&ExperimentVariant) -> SharedString + 'static>;
pub type ActionClickHandler = Rc<dyn Fn(&ExperimentVariant, &mut Window, &mut App) + 'static>;

pub(crate) fn format_lift_pct(pct: f64) -> String {
    let rounded = (pct * 10.0).round() / 10.0;
    let sign = if rounded >= 0.0 { "+" } else { "−" };
    format!("{sign}{:.1}%", rounded.abs())
}

struct ExpState {
    open: bool,
    metric: Option<SharedString>,
    winner: Option<SharedString>,
    hot_id: Option<SharedString>,
    hover_action: bool,
}

/// Compact A/B experiment card with mini-bar summary, metric switch, variant rows,
/// and winner selection.
#[derive(IntoElement)]
pub struct ExperimentCard {
    id: ElementId,
    title: SharedString,
    variants: Vec<ExperimentVariant>,
    metrics: Vec<ExperimentMetric>,
    metric: Option<SharedString>,
    default_metric: Option<SharedString>,
    winner: Option<Option<SharedString>>,
    default_winner: Option<SharedString>,
    status: Option<ExperimentStatus>,
    note: Option<SharedString>,
    action: Option<(ActionLabelFn, ActionClickHandler)>,
    hint: Option<SharedString>,
    trigger: ExperimentTrigger,
    controlled_open: Option<bool>,
    default_open: bool,
    on_metric_change: Option<MetricChangeHandler>,
    on_winner_change: Option<WinnerChangeHandler>,
    on_open_change: Option<OpenChangeHandler>,
}

impl ExperimentCard {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        metrics: impl IntoIterator<Item = ExperimentMetric>,
        variants: impl IntoIterator<Item = ExperimentVariant>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            variants: variants.into_iter().collect(),
            metrics: metrics.into_iter().collect(),
            metric: None,
            default_metric: None,
            winner: None,
            default_winner: None,
            status: None,
            note: None,
            action: None,
            hint: None,
            trigger: ExperimentTrigger::Hover,
            controlled_open: None,
            default_open: false,
            on_metric_change: None,
            on_winner_change: None,
            on_open_change: None,
        }
    }

    pub fn metric(mut self, id: impl Into<SharedString>) -> Self {
        self.metric = Some(id.into());
        self
    }

    pub fn default_metric(mut self, id: impl Into<SharedString>) -> Self {
        self.default_metric = Some(id.into());
        self
    }

    pub fn winner(mut self, id: Option<impl Into<SharedString>>) -> Self {
        self.winner = Some(id.map(Into::into));
        self
    }

    pub fn default_winner(mut self, id: impl Into<SharedString>) -> Self {
        self.default_winner = Some(id.into());
        self
    }

    pub fn status(mut self, status: ExperimentStatus) -> Self {
        self.status = Some(status);
        self
    }

    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    pub fn action(
        mut self,
        label: impl Fn(&ExperimentVariant) -> SharedString + 'static,
        on_click: impl Fn(&ExperimentVariant, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((Rc::new(label), Rc::new(on_click)));
        self
    }

    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn trigger(mut self, trigger: ExperimentTrigger) -> Self {
        self.trigger = trigger;
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.controlled_open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    pub fn on_metric_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_metric_change = Some(Rc::new(handler));
        self
    }

    pub fn on_winner_change(
        mut self,
        handler: impl Fn(Option<&SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_winner_change = Some(Rc::new(handler));
        self
    }

    pub fn on_open_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ExperimentCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let look = Look::resolve(&theme);
        let init_open = self.default_open;
        let init_metric = self
            .default_metric
            .clone()
            .or_else(|| self.metrics.first().map(|m| m.id.clone()));
        let init_winner = self.default_winner.clone();

        let state: Entity<ExpState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                ExpState {
                    open: init_open,
                    metric: init_metric,
                    winner: init_winner,
                    hot_id: None,
                    hover_action: false,
                }
            });

        let snap = state.read(cx);
        let is_open = self.controlled_open.unwrap_or(snap.open);
        let active_metric_id = self.metric.clone().or_else(|| snap.metric.clone());
        let active_metric = active_metric_id
            .as_ref()
            .and_then(|id| self.metrics.iter().find(|m| &m.id == id))
            .or_else(|| self.metrics.first())
            .cloned();
        let picked_id = self.winner.clone().unwrap_or_else(|| snap.winner.clone());
        let hot_id = snap.hot_id.clone();
        let hover_action = snap.hover_action;

        let metric_key = active_metric
            .as_ref()
            .map(|m| m.id.clone())
            .unwrap_or_default();
        let lower_better = active_metric.as_ref().is_some_and(|m| m.lower_is_better);

        let control_idx = self.variants.iter().position(|v| v.control).unwrap_or(0);
        let base_val = self
            .variants
            .get(control_idx)
            .and_then(|v| v.values.get(&metric_key).copied())
            .filter(|v| v.is_finite())
            .unwrap_or(0.0);

        let raw_lift = |v: &ExperimentVariant| -> Option<f64> {
            let x = v.values.get(&metric_key).copied()?;
            if base_val == 0.0 || !x.is_finite() {
                None
            } else {
                Some(((x - base_val) / base_val.abs()) * 100.0)
            }
        };
        let signed_score = |v: &ExperimentVariant| -> Option<f64> {
            raw_lift(v).map(|l| if lower_better { -l } else { l })
        };

        // Determine leader (best non-control variant with positive signed score)
        let mut best_idx: Option<usize> = None;
        let mut best_score = f64::NEG_INFINITY;
        for (i, v) in self.variants.iter().enumerate() {
            let sc = signed_score(v).unwrap_or(f64::NEG_INFINITY);
            if best_idx.is_none() || sc > best_score {
                best_idx = Some(i);
                best_score = sc;
            }
        }
        let leader = best_idx.and_then(|idx| {
            if idx != control_idx && best_score > 0.0 {
                let v = &self.variants[idx];
                Some((v.clone(), raw_lift(v).unwrap_or(0.0)))
            } else {
                None
            }
        });

        let finite_vals: Vec<f64> = self
            .variants
            .iter()
            .filter_map(|v| v.values.get(&metric_key).copied().filter(|x| x.is_finite()))
            .collect();
        let max_val = finite_vals.iter().copied().fold(1e-4f64, f64::max);
        let min_val = finite_vals.iter().copied().fold(f64::INFINITY, f64::min);
        let min_val = if min_val.is_finite() { min_val } else { 0.0 };

        let col_height_frac = |v: &ExperimentVariant| -> f32 {
            match v.values.get(&metric_key).copied() {
                Some(x) if x.is_finite() => {
                    if max_val > min_val {
                        (0.38 + 0.62 * ((x - min_val) / (max_val - min_val))) as f32
                    } else {
                        0.7
                    }
                }
                _ => 0.1,
            }
        };

        let mut non_ctrl_pos = HashMap::new();
        let mut ch_i = 0usize;
        for (i, v) in self.variants.iter().enumerate() {
            if i != control_idx {
                non_ctrl_pos.insert(v.id.clone(), ch_i);
                ch_i += 1;
            }
        }
        let variant_color = |i: usize, v: &ExperimentVariant| -> Hsla {
            if let Some(c) = v.color {
                return c;
            }
            if i == control_idx {
                look.c0
            } else {
                let ci = non_ctrl_pos.get(&v.id).copied().unwrap_or(0);
                look.palette[ci % look.palette.len()]
            }
        };

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        // Mini bar chart in header (34x34, inner height 23px)
        let many = self.variants.len() > 5;
        let mut mini_chart = div()
            .flex_none()
            .w(px(34.))
            .h(px(34.))
            .pt(px(6.))
            .px(px(5.))
            .pb(px(5.))
            .rounded(px(10.))
            .bg(look.well)
            .shadow(look.chart_shadow.clone())
            .overflow_hidden()
            .flex()
            .items_end()
            .justify_center()
            .gap(if many { px(1.) } else { px(3.) });

        for (i, v) in self.variants.iter().enumerate() {
            let color = variant_color(i, v);
            let h_px = px((col_height_frac(v) * 23.0).clamp(2.0, 23.0));
            let is_hot = hot_id.as_ref() == Some(&v.id);
            let is_dim = hot_id.is_some() && !is_hot;
            let is_passed = picked_id.is_some() && picked_id.as_ref() != Some(&v.id) && !is_hot;
            let st_h = state.clone();
            let st_c = state.clone();
            let vid_h = v.id.clone();
            let vid_c = v.id.clone();
            let on_win = self.on_winner_change.clone();

            mini_chart = mini_chart.child(
                div()
                    .id(ElementId::from((self.id.clone(), format!("col-{}", v.id))))
                    .flex_1()
                    .max_w(px(7.))
                    .h(h_px)
                    .rounded(px(2.5))
                    .bg(color)
                    .when(is_dim, |d| d.opacity(0.30))
                    .when(!is_dim && is_passed, |d| d.opacity(0.35))
                    .when(is_open, |d| {
                        d.cursor(CursorStyle::PointingHand)
                            .on_hover(move |h, _, cx| {
                                st_h.update(cx, |s, cx| {
                                    s.hot_id = if *h { Some(vid_h.clone()) } else { None };
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                let next = st_c.update(cx, |s, cx| {
                                    s.winner = if s.winner.as_ref() == Some(&vid_c) {
                                        None
                                    } else {
                                        Some(vid_c.clone())
                                    };
                                    cx.notify();
                                    s.winner.clone()
                                });
                                if let Some(cb) = &on_win {
                                    cb(next.as_ref(), window, cx);
                                }
                            })
                    }),
            );
        }

        // Title + status/note sub-row
        let mut sub = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .h(px(20.))
            .mt(px(1.))
            .overflow_hidden()
            .text_size(px(12.))
            .line_height(px(20.))
            .text_color(look.muted);

        if let Some(st) = &self.status {
            let tone = look.tone(st.tone);
            sub = sub.child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .h(px(20.))
                    .pl(px(5.))
                    .pr(px(7.))
                    .rounded(look.tag_radius)
                    .bg(tone.bg)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(tone.fg)
                    .child(icon_running(tone.fg))
                    .child(st.label.clone()),
            );
        }

        if let Some(note) = &self.note {
            sub = sub.child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(note.clone()),
            );
        }

        let titles = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(20.))
                    .text_color(look.ink)
                    .child(self.title.clone()),
            )
            .child(sub);

        // Lead badge
        let lead_el: AnyElement = if let Some((lv, lift)) = &leader {
            let tone = look.tone(ExperimentTone::Green);
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(24.))
                .px(px(8.))
                .rounded(look.lead_radius)
                .bg(tone.bg)
                .font(tnum_font.clone())
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(tone.fg)
                .whitespace_nowrap()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(lv.key.clone()),
                )
                .child(icon_spark_trend(tone.fg, *lift < 0.0))
                .child(format_lift_pct(*lift))
                .into_any_element()
        } else {
            let tone = look.tone(ExperimentTone::Gray);
            div()
                .flex_none()
                .flex()
                .items_center()
                .h(px(24.))
                .px(px(8.))
                .rounded(look.lead_radius)
                .bg(tone.bg)
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(tone.fg)
                .whitespace_nowrap()
                .child("No lift yet")
                .into_any_element()
        };

        let st_toggle = state.clone();
        let on_open_c = self.on_open_change.clone();
        let head = div()
            .id(ElementId::from((self.id.clone(), "head")))
            .role(Role::Button)
            .aria_label(self.title.clone())
            .test_support()
            .relative()
            .flex()
            .items_center()
            .gap(px(10.))
            .py(px(10.))
            .px(px(12.))
            .rounded(look.card_radius)
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                let next = !is_open;
                st_toggle.update(cx, |s, cx| {
                    s.open = next;
                    if !next {
                        s.hot_id = None;
                    }
                    cx.notify();
                });
                if let Some(cb) = &on_open_c {
                    cb(next, window, cx);
                }
            })
            .child(mini_chart)
            .child(titles)
            .child(lead_el);

        let mut card = div()
            .rounded(look.card_radius)
            .bg(look.card)
            .shadow(look.card_shadow.clone())
            .child(head);

        if is_open {
            let mut body = div().px(px(12.)).pb(px(10.));

            // Metric switch
            if self.metrics.len() > 1 {
                let mut sw = div()
                    .w_full()
                    .p(px(2.))
                    .rounded(look.switch_radius)
                    .bg(look.well)
                    .shadow(look.switch_shadow.clone())
                    .flex()
                    .items_center();

                let controlled = self.metric.is_some();
                for m in &self.metrics {
                    let is_on = active_metric.as_ref().is_some_and(|am| am.id == m.id);
                    let st_m = state.clone();
                    let mid = m.id.clone();
                    let on_mc = self.on_metric_change.clone();

                    sw = sw.child(
                        div()
                            .id(ElementId::from((self.id.clone(), format!("met-{}", m.id))))
                            .role(Role::Button)
                            .aria_label(m.label.clone())
                            .test_support()
                            .flex_1()
                            .h(px(26.))
                            .px(px(8.))
                            .rounded(look.metric_radius)
                            .when(is_on, |d| d.bg(look.card).shadow(look.thumb_shadow.clone()))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .whitespace_nowrap()
                            .text_color(if is_on { look.ink } else { look.muted })
                            .cursor(CursorStyle::PointingHand)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                if !controlled {
                                    st_m.update(cx, |s, cx| {
                                        s.metric = Some(mid.clone());
                                        cx.notify();
                                    });
                                }
                                if let Some(cb) = &on_mc {
                                    cb(&mid, window, cx);
                                }
                            })
                            .child(m.label.clone()),
                    );
                }
                body = body.child(sw);
            }

            // Variant rows
            let mut rows = div().mt(px(8.)).flex().flex_col().gap(px(2.));
            for (i, v) in self.variants.iter().enumerate() {
                let color = variant_color(i, v);
                let is_ctrl = i == control_idx;
                let is_picked = picked_id.as_ref() == Some(&v.id);
                let is_hot = hot_id.as_ref() == Some(&v.id);
                let is_dim = hot_id.is_some() && !is_hot;

                let val_opt = v.values.get(&metric_key).copied().filter(|x| x.is_finite());
                let val_str = match (val_opt, &active_metric) {
                    (Some(x), Some(m)) => m.format_value(x),
                    (Some(x), None) => default_metric_fmt(x),
                    _ => "—".to_owned(),
                };
                let bar_frac = val_opt
                    .map(|x| (x / max_val).clamp(0.02, 1.0) as f32)
                    .unwrap_or(0.02);

                let lift_tone = if is_ctrl {
                    ExperimentTone::Gray
                } else {
                    match signed_score(v) {
                        Some(sc) if sc > 0.05 => ExperimentTone::Green,
                        Some(sc) if sc < -0.05 => ExperimentTone::Red,
                        _ => ExperimentTone::Gray,
                    }
                };
                let lift_txt = if is_ctrl {
                    "Base".to_owned()
                } else {
                    raw_lift(v)
                        .map(format_lift_pct)
                        .unwrap_or_else(|| "—".to_owned())
                };
                let lift_style = look.tone(lift_tone);

                let badge_bg = if is_picked {
                    color
                } else {
                    mix(Hsla::transparent_black(), color, 0.16)
                };
                let badge_fg = if is_picked {
                    if look.dark {
                        hex(0x111113)
                    } else {
                        hex(0xffffff)
                    }
                } else {
                    mix(look.ink, color, 0.72)
                };

                let st_h = state.clone();
                let st_c = state.clone();
                let vid_h = v.id.clone();
                let vid_c = v.id.clone();
                let cur_picked = picked_id.clone();
                let controlled_win = self.winner.is_some();
                let on_win = self.on_winner_change.clone();

                let row = div()
                    .id(ElementId::from((self.id.clone(), format!("var-{}", v.id))))
                    .role(Role::Button)
                    .aria_label(v.name.clone())
                    .test_support()
                    .mx(px(-6.))
                    .pt(px(7.))
                    .px(px(6.))
                    .pb(px(8.))
                    .rounded(look.row_radius)
                    .when(is_hot || is_picked, |d| d.bg(look.well))
                    .when(is_picked, |d| d.shadow(look.picked_row_shadow.clone()))
                    .when(is_dim, |d| d.opacity(0.5))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |h, _, cx| {
                        st_h.update(cx, |s, cx| {
                            s.hot_id = if *h { Some(vid_h.clone()) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let next = if cur_picked.as_ref() == Some(&vid_c) {
                            None
                        } else {
                            Some(vid_c.clone())
                        };
                        if !controlled_win {
                            st_c.update(cx, |s, cx| {
                                s.winner = next.clone();
                                cx.notify();
                            });
                        }
                        if let Some(cb) = &on_win {
                            cb(next.as_ref(), window, cx);
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(20.))
                                    .max_w(px(56.))
                                    .h(px(20.))
                                    .px(px(4.))
                                    .rounded(look.badge_radius)
                                    .bg(badge_bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(11.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_height(px(11.))
                                    .text_color(badge_fg)
                                    .child(if is_picked {
                                        icon_check10(badge_fg)
                                    } else {
                                        div().child(v.key.clone()).into_any_element()
                                    }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_color(look.text)
                                    .child(v.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font(tnum_font.clone())
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(look.ink)
                                    .child(val_str),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(50.))
                                    .h(px(20.))
                                    .px(px(6.))
                                    .rounded(look.tag_radius)
                                    .bg(lift_style.bg)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .font(tnum_font.clone())
                                    .text_size(px(11.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .line_height(px(20.))
                                    .text_color(lift_style.fg)
                                    .child(lift_txt),
                            ),
                    )
                    .child(
                        div()
                            .ml(px(29.))
                            .h(px(4.))
                            .rounded(px(2.))
                            .overflow_hidden()
                            .bg(look.track)
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(bar_frac))
                                    .rounded(px(2.))
                                    .bg(color),
                            ),
                    );

                rows = rows.child(row);
            }

            body = body.child(rows);
            card = card.child(body);
        }

        // Tray footer when open
        let picked_variant = picked_id
            .as_ref()
            .and_then(|id| self.variants.iter().find(|v| &v.id == id))
            .cloned();
        let hot_variant = hot_id
            .as_ref()
            .and_then(|id| self.variants.iter().find(|v| &v.id == id))
            .cloned();

        let foot = if is_open {
            let caption: AnyElement = if let Some(hv) = &hot_variant {
                let is_ctrl = self
                    .variants
                    .get(control_idx)
                    .is_some_and(|c| c.id == hv.id);
                let mut suffix = String::new();
                if let Some(vis) = hv.visitors {
                    let noun = if vis == 1 { "visitor" } else { "visitors" };
                    suffix.push_str(&format!(" · {} {noun}", format_grouped(vis)));
                }
                if is_ctrl {
                    suffix.push_str(" · baseline");
                } else if let Some(conf) = hv.confidence.get(&metric_key).copied() {
                    suffix.push_str(&format!(
                        " · {}% confidence",
                        format_grouped(conf.round() as u64)
                    ));
                }
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(hv.key.clone()),
                    )
                    .child(suffix)
                    .into_any_element()
            } else if let Some(pv) = &picked_variant {
                div()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(look.ink)
                            .child(pv.name.clone()),
                    )
                    .child(" picked")
                    .into_any_element()
            } else {
                div()
                    .child(self.hint.unwrap_or_else(|| "Pick a winner".into()))
                    .into_any_element()
            };

            let mut foot_row = div()
                .h(px(38.))
                .pt(px(4.))
                .pr(px(4.))
                .pl(px(10.))
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .font(tnum_font)
                        .text_size(px(12.5))
                        .text_color(look.muted)
                        .child(caption),
                );

            if let (Some(pv), Some((label_fn, click_fn))) = (picked_variant, self.action) {
                let lbl = label_fn(&pv);
                let st_h = state.clone();
                let pv_c = pv.clone();
                foot_row = foot_row.child(
                    div()
                        .id(ElementId::from((self.id.clone(), "action")))
                        .role(Role::Button)
                        .aria_label(lbl.clone())
                        .test_support()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .h(px(26.))
                        .pl(px(10.))
                        .pr(px(7.))
                        .rounded(look.action_radius)
                        .bg(look.primary)
                        .when(hover_action, |d| d.opacity(0.88))
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .whitespace_nowrap()
                        .text_color(look.on_primary)
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |h, _, cx| {
                            st_h.update(cx, |s, cx| {
                                s.hover_action = *h;
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| click_fn(&pv_c, window, cx))
                        .child(lbl)
                        .child(icon_arrow12(look.on_primary)),
                );
            }
            Some(foot_row)
        } else {
            None
        };

        let st_root_h = state.clone();
        let on_open_h = self.on_open_change.clone();
        let hover_mode = self.trigger == ExperimentTrigger::Hover;

        div()
            .id(self.id)
            .w_full()
            .max_w(MAX_WIDTH)
            .p(px(4.))
            .rounded(look.tray_radius)
            .bg(look.tray)
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text)
            .when(hover_mode && self.controlled_open.is_none(), |d| {
                d.on_hover(move |h, window, cx| {
                    let hov = *h;
                    st_root_h.update(cx, |s, cx| {
                        s.open = hov;
                        if !hov {
                            s.hot_id = None;
                        }
                        cx.notify();
                    });
                    if let Some(cb) = &on_open_h {
                        cb(hov, window, cx);
                    }
                })
            })
            .child(card)
            .when_some(foot, |d, f| d.child(f))
    }
}

fn p_box(b: Bounds<Pixels>, scale: f32, x: f32, y: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / scale),
        b.origin.y + b.size.height * (y / scale),
    )
}

fn icon_running(color: Hsla) -> AnyElement {
    div()
        .w(px(12.))
        .h(px(12.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let c = b.center();
                    let r = b.size.width * (4.25 / 12.0);
                    let mut pb = PathBuilder::stroke(b.size.width * (1.5 / 12.0));
                    pb.move_to(point(c.x + r, c.y));
                    pb.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y + r));
                    pb.arc_to(point(r, r), px(0.), false, true, point(c.x - r, c.y));
                    pb.arc_to(point(r, r), px(0.), false, true, point(c.x, c.y - r));
                    pb.arc_to(point(r, r), px(0.), false, true, point(c.x + r, c.y));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                    paint_circle(c, b.size.width * (1.5 / 12.0), color, window);
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_spark_trend(color: Hsla, down: bool) -> AnyElement {
    div()
        .w(px(10.))
        .h(px(10.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let y = |v: f32| if down { 10.0 - v } else { v };
                    let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 10.0));
                    pb.move_to(p_box(b, 10.0, 1.5, y(7.0)));
                    pb.line_to(p_box(b, 10.0, 4.0, y(4.5)));
                    pb.line_to(p_box(b, 10.0, 5.6, y(6.1)));
                    pb.line_to(p_box(b, 10.0, 8.5, y(3.0)));
                    pb.move_to(p_box(b, 10.0, 6.2, y(3.0)));
                    pb.line_to(p_box(b, 10.0, 8.5, y(3.0)));
                    pb.line_to(p_box(b, 10.0, 8.5, y(5.3)));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check10(color: Hsla) -> AnyElement {
    div()
        .w(px(10.))
        .h(px(10.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.7 / 10.0));
                    pb.move_to(p_box(b, 10.0, 2.2, 5.2));
                    pb.line_to(p_box(b, 10.0, 4.1, 7.1));
                    pb.line_to(p_box(b, 10.0, 7.8, 3.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_arrow12(color: Hsla) -> AnyElement {
    div()
        .w(px(12.))
        .h(px(12.))
        .flex_none()
        .child(
            canvas(
                |_, _, _| (),
                move |b, _, window, _| {
                    let mut pb = PathBuilder::stroke(b.size.width * (1.4 / 12.0));
                    pb.move_to(p_box(b, 12.0, 2.5, 6.0));
                    pb.line_to(p_box(b, 12.0, 9.5, 6.0));
                    pb.move_to(p_box(b, 12.0, 6.5, 3.0));
                    pb.line_to(p_box(b, 12.0, 9.5, 6.0));
                    pb.line_to(p_box(b, 12.0, 6.5, 9.0));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
