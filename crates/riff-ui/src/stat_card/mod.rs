//! Stat Card — single KPI metric with optional delta, lower-is-better polarity,
//! inline or stacked chart slot, footer, loading skeletons, and selection/click support.

mod style;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, canvas, div, font, point, px,
    relative, svg,
};

use crate::paint::{tabular_figures, tracked_font_text_el};
use crate::theme::RiffTheme;

use style::{DEFAULT_SKEL_CHART_H, Look};

/// Arrangement of the chart slot relative to the KPI text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StatCardLayout {
    #[default]
    Stacked,
    Inline,
}

/// Numeric or pre-formatted value on a [`StatCard`].
#[derive(Clone, Debug)]
pub enum StatValue {
    Number(f64),
    Text(SharedString),
}

impl From<f64> for StatValue {
    fn from(v: f64) -> Self {
        Self::Number(v)
    }
}

impl From<i64> for StatValue {
    fn from(v: i64) -> Self {
        Self::Number(v as f64)
    }
}

impl From<&str> for StatValue {
    fn from(s: &str) -> Self {
        Self::Text(SharedString::from(s.to_owned()))
    }
}

impl From<String> for StatValue {
    fn from(s: String) -> Self {
        Self::Text(SharedString::from(s))
    }
}

impl From<SharedString> for StatValue {
    fn from(s: SharedString) -> Self {
        Self::Text(s)
    }
}

type FormatFn = Arc<dyn Fn(f64) -> String + 'static>;
type ClickCb = Arc<dyn Fn(&mut Window, &mut App) + 'static>;

fn format_commas_i64(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + usize::from(neg));
    if neg {
        out.push('-');
    }
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn trim_decimals(v: f64, max_dec: usize) -> String {
    let s = format!("{v:.max_dec$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

/// Default numeric formatter matching `stat-card.tsx`'s `s$1`.
pub fn format_stat_value(n: f64) -> String {
    if !n.is_finite() {
        return "—".to_owned();
    }
    let abs = n.abs();
    if abs >= 1e12 {
        format!("{}T", trim_decimals(n / 1e12, 1))
    } else if abs >= 1e9 {
        format!("{}B", trim_decimals(n / 1e9, 1))
    } else if abs >= 1e6 {
        format!("{}M", trim_decimals(n / 1e6, 1))
    } else if abs < 10.0 {
        trim_decimals(n, 2)
    } else {
        format_commas_i64(n.round() as i64)
    }
}

/// Default percentage change formatter matching `stat-card.tsx`'s `c$1`.
pub fn format_stat_change(abs_pct: f64) -> String {
    if !abs_pct.is_finite() {
        return "0%".to_owned();
    }
    let a = abs_pct.abs();
    let s = if a >= 100.0 {
        format_commas_i64(a.round() as i64)
    } else if a < 1.0 {
        trim_decimals(a, 2)
    } else {
        trim_decimals(a, 1)
    };
    format!("{s}%")
}

fn change_triangle(color: Hsla, up: bool) -> AnyElement {
    div()
        .flex_none()
        .w(px(8.))
        .h(px(8.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| {
                        let yy = if up { y } else { 8.0 - y };
                        point(
                            b.origin.x + b.size.width * (x / 8.0),
                            b.origin.y + b.size.height * (yy / 8.0),
                        )
                    };
                    let mut pb = PathBuilder::fill();
                    pb.move_to(pt(4.0, 1.2));
                    pb.line_to(pt(7.2, 6.4));
                    pb.line_to(pt(0.8, 6.4));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

/// Single KPI stat card with optional sparkline/chart slot, delta, and footer.
#[derive(IntoElement)]
pub struct StatCard {
    id: ElementId,
    label: SharedString,
    value: StatValue,
    format: FormatFn,
    change: Option<f64>,
    change_format: FormatFn,
    change_label: Option<SharedString>,
    lower_is_better: bool,
    icon_path: Option<SharedString>,
    icon: Option<AnyElement>,
    chart: Option<AnyElement>,
    layout: StatCardLayout,
    footer: Option<AnyElement>,
    loading: bool,
    skel_chart_height: Pixels,
    action: Option<AnyElement>,
    selected: Option<bool>,
    on_click: Option<ClickCb>,
}

impl StatCard {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        value: impl Into<StatValue>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            format: Arc::new(format_stat_value),
            change: None,
            change_format: Arc::new(format_stat_change),
            change_label: None,
            lower_is_better: false,
            icon_path: None,
            icon: None,
            chart: None,
            layout: StatCardLayout::Stacked,
            footer: None,
            loading: false,
            skel_chart_height: DEFAULT_SKEL_CHART_H,
            action: None,
            selected: None,
            on_click: None,
        }
    }

    pub fn format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.format = Arc::new(f);
        self
    }

    pub fn change(mut self, pct: f64) -> Self {
        if pct.is_finite() {
            self.change = Some(pct);
        }
        self
    }

    pub fn change_format(mut self, f: impl Fn(f64) -> String + 'static) -> Self {
        self.change_format = Arc::new(f);
        self
    }

    pub fn change_label(mut self, label: impl Into<SharedString>) -> Self {
        self.change_label = Some(label.into());
        self
    }

    pub fn lower_is_better(mut self, lower_is_better: bool) -> Self {
        self.lower_is_better = lower_is_better;
        self
    }

    pub fn icon_path(mut self, path: impl Into<SharedString>) -> Self {
        self.icon_path = Some(path.into());
        self
    }

    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    pub fn chart(mut self, chart: impl IntoElement) -> Self {
        self.chart = Some(chart.into_any_element());
        self
    }

    pub fn layout(mut self, layout: StatCardLayout) -> Self {
        self.layout = layout;
        self
    }

    pub fn footer_text(mut self, text: impl Into<SharedString>) -> Self {
        self.footer = Some(div().child(text.into()).into_any_element());
        self
    }

    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    pub fn skel_chart_height(mut self, height: Pixels) -> Self {
        self.skel_chart_height = height;
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    pub fn on_click(mut self, cb: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Arc::new(cb));
        self
    }
}

impl RenderOnce for StatCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let is_dim = self.selected == Some(false);
        let is_link = self.on_click.is_some();

        let formatted_val: SharedString = match &self.value {
            StatValue::Number(v) if v.is_finite() => SharedString::from((self.format)(*v)),
            StatValue::Number(_) => "—".into(),
            StatValue::Text(s) if !s.is_empty() => s.clone(),
            StatValue::Text(_) => "—".into(),
        };

        let icon_el: Option<AnyElement> = self.icon.or_else(|| {
            self.icon_path.map(|p| {
                svg()
                    .path(p)
                    .size(px(16.))
                    .text_color(look.muted)
                    .flex_none()
                    .into_any_element()
            })
        });

        let label_row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.muted)
            .when_some(icon_el, |d, ic| d.child(ic))
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.label.clone()),
            );

        let mut text_col = div()
            .relative()
            .min_w_0()
            .when(self.layout == StatCardLayout::Inline, |d| d.flex_1())
            .child(label_row)
            .when_some(self.action, |d, act| {
                d.child(div().absolute().top(px(-4.)).right(px(-6.)).child(act))
            });

        if self.loading {
            text_col = text_col.child(
                div()
                    .mt(px(6.))
                    .h(px(34.))
                    .flex()
                    .items_center()
                    .child(div().w(px(112.)).h(px(28.)).rounded(px(6.)).bg(look.skel)),
            );
            if self.change.is_some() || self.change_label.is_some() {
                text_col = text_col.child(
                    div()
                        .mt(px(4.))
                        .h(px(20.))
                        .flex()
                        .items_center()
                        .child(div().w(px(132.)).h(px(16.)).rounded(px(6.)).bg(look.skel)),
                );
            }
        } else {
            let mut val_font = tnum_font.clone();
            val_font.weight = FontWeight::MEDIUM;
            let val_el = tracked_font_text_el(
                formatted_val.clone(),
                val_font,
                px(28.),
                px(34.),
                px(28. * -0.02),
                look.ink,
                window,
            );
            text_col = text_col.child(div().mt(px(6.)).child(val_el));

            if self.change.is_some() || self.change_label.is_some() {
                let mut meta = div()
                    .mt(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .min_w_0()
                    .text_size(px(13.))
                    .line_height(px(20.))
                    .text_color(look.muted);

                if let Some(chg) = self.change {
                    let dir = if chg > 0.0 {
                        Some(true)
                    } else if chg < 0.0 {
                        Some(false)
                    } else {
                        None
                    };
                    let color = match dir {
                        None => look.muted,
                        Some(up) => {
                            if up != self.lower_is_better {
                                look.good
                            } else {
                                look.bad
                            }
                        }
                    };
                    let pct_str = (self.change_format)(chg.abs());
                    meta = meta.child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .font(tnum_font.clone())
                            .text_size(px(14.))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(px(20.))
                            .whitespace_nowrap()
                            .text_color(color)
                            .when_some(dir, |d, up| d.child(change_triangle(color, up)))
                            .child(pct_str),
                    );
                }

                if let Some(vs) = self.change_label {
                    meta = meta.child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(vs),
                    );
                }
                text_col = text_col.child(meta);
            }
        }

        let chart_slot: Option<AnyElement> = if self.loading {
            Some(
                div()
                    .w_full()
                    .h(self.skel_chart_height)
                    .rounded(px(6.))
                    .bg(look.skel)
                    .into_any_element(),
            )
        } else {
            self.chart
        };

        let body = div()
            .p(px(20.))
            .when(self.layout == StatCardLayout::Stacked, |d| {
                d.flex().flex_col().gap(px(16.))
            })
            .when(self.layout == StatCardLayout::Inline, |d| {
                d.flex().items_end().gap(px(20.))
            })
            .child(
                div()
                    .when(is_dim, |d| d.opacity(0.45))
                    .min_w_0()
                    .when(self.layout == StatCardLayout::Inline, |d| d.flex_1())
                    .child(text_col),
            )
            .when_some(chart_slot, |d, cs| {
                d.child(
                    div()
                        .min_w_0()
                        .when(is_dim, |d| d.opacity(0.45))
                        .when(self.layout == StatCardLayout::Inline, |d| {
                            d.flex_none().w(relative(0.44))
                        })
                        .when(self.layout == StatCardLayout::Stacked, |d| d.w_full())
                        .child(cs),
                )
            });

        let shadow_hover = look.shadow_hover.clone();
        let on_click = self.on_click;

        div()
            .id(self.id)
            .when(is_link, |d| {
                d.role(Role::Button)
                    .aria_label(SharedString::from(format!(
                        "{}: {}",
                        self.label, formatted_val
                    )))
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.shadow(shadow_hover.clone()))
            })
            .test_support()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .rounded(look.radius)
            .shadow(look.shadow)
            .font_family(theme.font_family)
            .text_size(px(14.))
            .line_height(px(20.))
            .text_color(look.ink)
            .when_some(on_click, |d, cb| {
                d.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| cb(window, cx))
            })
            .child(body)
            .when_some(self.footer, |d, ft| {
                d.child(
                    div()
                        .mt_auto()
                        .px(px(20.))
                        .pb(px(18.))
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .text_color(look.muted)
                        .when(is_dim, |d| d.opacity(0.45))
                        .child(ft),
                )
            })
    }
}
