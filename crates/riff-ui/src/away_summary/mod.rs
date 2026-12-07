//! riff-uiux `AwaySummary`: catch-up recap of what happened while you were away,
//! with kind priority counts, stable first-seen row ordering, action buttons,
//! overflow toggle, and collapsible hairline divider.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    Point, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, canvas, div, font, point, prelude::FluentBuilder as _, px,
};

use crate::paint::{hex, paint_circle, tabular_figures};
use crate::spinner::Spinner;
use crate::theme::RiffTheme;
use style::{BREATHE_PERIOD_MS, DEFAULT_LIMIT, Look, NARROW_BP};

/// Semantic category of an [`AwayItem`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AwayItemKind {
    NeedsYou,
    Failed,
    Done,
}

impl AwayItemKind {
    pub(crate) fn priority(self) -> usize {
        match self {
            Self::NeedsYou => 0,
            Self::Failed => 1,
            Self::Done => 2,
        }
    }
}

/// Action button configuration on an [`AwayItem`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AwayItemAction {
    #[default]
    Default,
    Custom(SharedString),
    None,
}

/// One activity item in [`AwaySummary`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwayItem {
    pub id: SharedString,
    pub title: SharedString,
    pub kind: AwayItemKind,
    pub detail: Option<SharedString>,
    pub action: AwayItemAction,
}

impl AwayItem {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        kind: AwayItemKind,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            kind,
            detail: None,
            action: AwayItemAction::Default,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn action_label(mut self, label: impl Into<SharedString>) -> Self {
        self.action = AwayItemAction::Custom(label.into());
        self
    }

    pub fn no_action(mut self) -> Self {
        self.action = AwayItemAction::None;
        self
    }
}

/// How the "away since" timestamp is displayed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AwayTimeStyle {
    #[default]
    Duration,
    Clock,
}

pub type StrFormatter = Rc<dyn Fn(&str) -> String + 'static>;
pub type CountFormatter = Rc<dyn Fn(usize) -> String + 'static>;
pub type CollapsedFormatter = Rc<dyn Fn(&str, usize) -> String + 'static>;

/// Customizable text labels for [`AwaySummary`], defaulting to exact upstream copy.
#[derive(Clone)]
pub struct AwaySummaryLabels {
    pub title: SharedString,
    pub since: Option<StrFormatter>,
    pub done: Option<CountFormatter>,
    pub needs_you: Option<CountFormatter>,
    pub failed: Option<CountFormatter>,
    pub action_needs_you: SharedString,
    pub action_done: SharedString,
    pub action_failed: SharedString,
    pub show_more: Option<CountFormatter>,
    pub show_less: SharedString,
    pub got_it: SharedString,
    pub collapsed: Option<CollapsedFormatter>,
    pub empty: SharedString,
}

impl Default for AwaySummaryLabels {
    fn default() -> Self {
        Self {
            title: "While you were away".into(),
            since: None,
            done: None,
            needs_you: None,
            failed: None,
            action_needs_you: "Decide".into(),
            action_done: "Open".into(),
            action_failed: "Retry".into(),
            show_more: None,
            show_less: "Show less".into(),
            got_it: "Got it".into(),
            collapsed: None,
            empty: "Nothing happened while you were away".into(),
        }
    }
}

impl AwaySummaryLabels {
    pub fn format_since(&self, clock: &str) -> String {
        if let Some(f) = &self.since {
            f(clock)
        } else {
            format!("since {clock}")
        }
    }

    pub fn format_done(&self, n: usize) -> String {
        if let Some(f) = &self.done {
            f(n)
        } else {
            format!("{n} done")
        }
    }

    pub fn format_needs_you(&self, n: usize) -> String {
        if let Some(f) = &self.needs_you {
            f(n)
        } else {
            format!("{n} need{} you", if n == 1 { "s" } else { "" })
        }
    }

    pub fn format_failed(&self, n: usize) -> String {
        if let Some(f) = &self.failed {
            f(n)
        } else {
            format!("{n} failed")
        }
    }

    pub fn action_for(&self, kind: AwayItemKind) -> SharedString {
        match kind {
            AwayItemKind::NeedsYou => self.action_needs_you.clone(),
            AwayItemKind::Done => self.action_done.clone(),
            AwayItemKind::Failed => self.action_failed.clone(),
        }
    }

    pub fn format_show_more(&self, n: usize) -> String {
        if let Some(f) = &self.show_more {
            f(n)
        } else {
            format!("Show {n} more")
        }
    }

    pub fn format_collapsed(&self, when: &str, n: usize) -> String {
        if let Some(f) = &self.collapsed {
            f(when, n)
        } else {
            format!(
                "You were away {when} · {n} update{}",
                if n == 1 { "" } else { "s" }
            )
        }
    }
}

/// Formats an elapsed duration in ms matching upstream `c(ms)`.
pub fn format_duration(ms: i64) -> String {
    let mins = ms.max(0) / 60_000;
    if mins < 1 {
        "a moment".to_owned()
    } else if mins < 60 {
        format!("{mins}m")
    } else if mins < 24 * 60 {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h}h")
        } else {
            format!("{h}h {m}m")
        }
    } else {
        let d = mins / (24 * 60);
        let h = (mins % (24 * 60)) / 60;
        if h == 0 {
            format!("{d}d")
        } else {
            format!("{d}d {h}h")
        }
    }
}

/// Formats an epoch-ms timestamp as deterministic 12-hour clock (`"9:40 AM"`).
pub fn format_clock(epoch_ms: i64) -> String {
    let total_mins = epoch_ms.div_euclid(60_000);
    let mins_of_day = total_mins.rem_euclid(24 * 60);
    let hour24 = (mins_of_day / 60) as u32;
    let min = (mins_of_day % 60) as u32;
    let (hour12, suffix) = match hour24 {
        0 => (12, "AM"),
        1..=11 => (hour24, "AM"),
        12 => (12, "PM"),
        _ => (hour24 - 12, "PM"),
    };
    format!("{hour12}:{min:02} {suffix}")
}

/// Computes stable first-seen ordering indices: `kind_priority * 1_000_000 + first_seen_seq`.
pub(crate) fn sort_stable(
    items: &[AwayItem],
    seen_order: &mut HashMap<SharedString, usize>,
    next_seq: &mut usize,
) -> Vec<usize> {
    for item in items {
        if !seen_order.contains_key(&item.id) {
            let key = item.kind.priority() * 1_000_000 + *next_seq;
            *next_seq += 1;
            seen_order.insert(item.id.clone(), key);
        }
    }
    let mut indices: Vec<usize> = (0..items.len()).collect();
    indices.sort_by_key(|&i| *seen_order.get(&items[i].id).unwrap_or(&usize::MAX));
    indices
}

fn current_epoch_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn shared_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

pub type ActionHandler = Rc<dyn Fn(&AwayItem, &mut Window, &mut App) + 'static>;
pub type DismissHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type CollapsedChangeHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

#[derive(Clone, PartialEq, Eq)]
enum HoverTarget {
    Row(SharedString),
    Action(SharedString),
    More,
    GotIt,
    Divider,
}

struct AwayState {
    collapsed: bool,
    expanded_all: bool,
    seen_order: HashMap<SharedString, usize>,
    next_seq: usize,
    hovered: Option<HoverTarget>,
    measured_width: Cell<Pixels>,
}

/// Catch-up summary card (and collapsed hairline divider) for activity while away.
#[derive(IntoElement)]
pub struct AwaySummary {
    id: ElementId,
    since: i64,
    now: Option<i64>,
    items: Vec<AwayItem>,
    on_action: Option<ActionHandler>,
    on_dismiss: Option<DismissHandler>,
    collapsed: Option<bool>,
    default_collapsed: bool,
    on_collapsed_change: Option<CollapsedChangeHandler>,
    limit: usize,
    time_style: AwayTimeStyle,
    labels: AwaySummaryLabels,
    busy_ids: Vec<SharedString>,
    width: Option<Pixels>,
    freeze_at: Option<Duration>,
}

impl AwaySummary {
    pub fn new(
        id: impl Into<ElementId>,
        since: i64,
        items: impl IntoIterator<Item = AwayItem>,
    ) -> Self {
        Self {
            id: id.into(),
            since,
            now: None,
            items: items.into_iter().collect(),
            on_action: None,
            on_dismiss: None,
            collapsed: None,
            default_collapsed: false,
            on_collapsed_change: None,
            limit: DEFAULT_LIMIT,
            time_style: AwayTimeStyle::Duration,
            labels: AwaySummaryLabels::default(),
            busy_ids: Vec::new(),
            width: None,
            freeze_at: None,
        }
    }

    pub fn now(mut self, epoch_ms: i64) -> Self {
        self.now = Some(epoch_ms);
        self
    }

    pub fn on_action(
        mut self,
        handler: impl Fn(&AwayItem, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_action = Some(Rc::new(handler));
        self
    }

    pub fn on_dismiss(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = Some(collapsed);
        self
    }

    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.default_collapsed = collapsed;
        self
    }

    pub fn on_collapsed_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }

    pub fn limit(mut self, limit: usize) -> Self {
        self.limit = limit.max(1);
        self
    }

    pub fn time_style(mut self, style: AwayTimeStyle) -> Self {
        self.time_style = style;
        self
    }

    pub fn labels(mut self, labels: AwaySummaryLabels) -> Self {
        self.labels = labels;
        self
    }

    pub fn busy_ids(mut self, ids: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.busy_ids = ids.into_iter().map(Into::into).collect();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

impl RenderOnce for AwaySummary {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let init_collapsed = self.default_collapsed;
        let init_w = self.width.unwrap_or(px(560.));

        let state: Entity<AwayState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                AwayState {
                    collapsed: init_collapsed,
                    expanded_all: false,
                    seen_order: HashMap::new(),
                    next_seq: 0,
                    hovered: None,
                    measured_width: Cell::new(init_w),
                }
            });

        let (inner_collapsed, expanded_all, hovered, measured_w, sorted_indices) =
            state.update(cx, |s, _| {
                let order = sort_stable(&self.items, &mut s.seen_order, &mut s.next_seq);
                (
                    s.collapsed,
                    s.expanded_all,
                    s.hovered.clone(),
                    s.measured_width.get(),
                    order,
                )
            });

        let collapsed_controlled = self.collapsed.is_some();
        let is_collapsed = self.collapsed.unwrap_or(inner_collapsed);
        let width_now = self.width.unwrap_or(measured_w);
        let narrow = width_now <= NARROW_BP;

        let now_ms = self.now.unwrap_or_else(current_epoch_ms);
        let when_str = match self.time_style {
            AwayTimeStyle::Duration => format_duration(now_ms - self.since),
            AwayTimeStyle::Clock => self.labels.format_since(&format_clock(self.since)),
        };

        let mut needs_count = 0usize;
        let mut failed_count = 0usize;
        let mut done_count = 0usize;
        for item in &self.items {
            match item.kind {
                AwayItemKind::NeedsYou => needs_count += 1,
                AwayItemKind::Failed => failed_count += 1,
                AwayItemKind::Done => done_count += 1,
            }
        }

        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.features = tabular_figures();

        let reduce_motion = cx.reduce_motion();
        let breathe_phase = if is_collapsed || needs_count == 0 || reduce_motion {
            None
        } else if let Some(at) = self.freeze_at {
            if at == Duration::ZERO {
                None
            } else {
                Some(((at.as_secs_f32() * 1000.0) % BREATHE_PERIOD_MS) / BREATHE_PERIOD_MS)
            }
        } else {
            window.request_animation_frame();
            Some(
                ((shared_epoch().elapsed().as_secs_f32() * 1000.0) % BREATHE_PERIOD_MS)
                    / BREATHE_PERIOD_MS,
            )
        };

        let content: AnyElement = if is_collapsed {
            let divider_text = self.labels.format_collapsed(&when_str, self.items.len());
            let is_hov = hovered == Some(HoverTarget::Divider);
            let st_h = state.clone();
            let st_c = state.clone();
            let cb_col = self.on_collapsed_change.clone();

            div()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().flex_1().min_w(px(8.)).h(px(1.)).bg(look.rule))
                .child(
                    div()
                        .id(ElementId::from((self.id.clone(), "expand")))
                        .role(Role::Button)
                        .aria_label(SharedString::from(divider_text.clone()))
                        .flex_none()
                        .h(px(28.))
                        .pl(px(10.))
                        .pr(px(8.))
                        .rounded(look.divider_radius)
                        .bg(if is_hov { look.fill } else { look.tray })
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .font(tnum_font.clone())
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(if is_hov { look.ink } else { look.muted })
                        .cursor(CursorStyle::PointingHand)
                        .on_hover(move |over, _, cx| {
                            st_h.update(cx, |s, cx| {
                                s.hovered = if *over {
                                    Some(HoverTarget::Divider)
                                } else {
                                    None
                                };
                                cx.notify();
                            });
                        })
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, window, cx| {
                            if !collapsed_controlled {
                                st_c.update(cx, |s, cx| {
                                    s.collapsed = false;
                                    cx.notify();
                                });
                            }
                            if let Some(cb) = &cb_col {
                                cb(false, window, cx);
                            }
                        })
                        .when(needs_count > 0, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .w(px(6.))
                                    .h(px(6.))
                                    .rounded_full()
                                    .bg(look.needs),
                            )
                        })
                        .child(divider_text)
                        .child(icon_chevron(false, look.faint))
                        .test_support(),
                )
                .child(div().flex_1().min_w(px(8.)).h(px(1.)).bg(look.rule))
                .into_any_element()
        } else {
            // Header
            let title_el = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_baseline()
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(look.strong)
                        .child(self.labels.title.clone()),
                )
                .child(
                    div()
                        .font(tnum_font.clone())
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(look.muted)
                        .child(format!(" · {when_str}")),
                );

            let mut count_parts: Vec<(Hsla, String)> = Vec::new();
            if needs_count > 0 {
                count_parts.push((look.needs, self.labels.format_needs_you(needs_count)));
            }
            if failed_count > 0 {
                count_parts.push((look.failed, self.labels.format_failed(failed_count)));
            }
            if done_count > 0 {
                count_parts.push((look.done, self.labels.format_done(done_count)));
            }

            let counts_el = (!count_parts.is_empty()).then(|| {
                let mut row = div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .font(tnum_font.clone())
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted);

                for (i, (dot_col, txt)) in count_parts.into_iter().enumerate() {
                    if i > 0 {
                        row = row.child(div().text_color(look.faint).child("·"));
                    }
                    row = row.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .whitespace_nowrap()
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(6.))
                                    .h(px(6.))
                                    .rounded_full()
                                    .bg(dot_col),
                            )
                            .child(txt),
                    );
                }
                row
            });

            let head = div()
                .w_full()
                .pt(px(6.))
                .pb(px(8.))
                .when(narrow, |d| d.px(px(8.)).flex().flex_col().gap(px(2.)))
                .when(!narrow, |d| {
                    d.px(px(10.))
                        .flex()
                        .flex_wrap()
                        .items_baseline()
                        .gap_x(px(12.))
                        .gap_y(px(2.))
                })
                .child(title_el)
                .when_some(counts_el, |d, c| d.child(c));

            // Rows body
            let total_items = sorted_indices.len();
            let visible_count = if expanded_all || total_items <= self.limit {
                total_items
            } else {
                self.limit
            };
            let hidden_count = total_items.saturating_sub(self.limit);

            let rows_card = if total_items == 0 {
                div()
                    .w_full()
                    .rounded(look.rows_radius)
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .p(px(14.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(look.muted)
                    .child(self.labels.empty.clone())
            } else {
                let mut rows_box = div()
                    .w_full()
                    .p(px(4.))
                    .rounded(look.rows_radius)
                    .bg(look.card)
                    .shadow(look.card_shadow.clone())
                    .flex()
                    .flex_col();

                for &idx in &sorted_indices[..visible_count] {
                    let item = &self.items[idx];
                    let has_detail = item.detail.is_some();
                    let row_hov = hovered == Some(HoverTarget::Row(item.id.clone()))
                        || hovered == Some(HoverTarget::Action(item.id.clone()));
                    let act_hov = hovered == Some(HoverTarget::Action(item.id.clone()));
                    let is_busy = self.busy_ids.iter().any(|b| b == &item.id);

                    let mark_el = div()
                        .flex_none()
                        .when(has_detail, |d| d.self_start().mt(px(9.)))
                        .when(!has_detail, |d| d.self_center())
                        .child(icon_item_mark(item.kind, &look, breathe_phase));

                    let text_col = div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(look.ink)
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(item.title.clone()),
                        )
                        .when_some(item.detail.clone(), |d, detail| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(look.muted)
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(detail),
                            )
                        });

                    let action_label: Option<SharedString> = match &item.action {
                        AwayItemAction::None => None,
                        AwayItemAction::Default => Some(self.labels.action_for(item.kind)),
                        AwayItemAction::Custom(lbl) => Some(lbl.clone()),
                    };

                    let action_btn = action_label.map(|lbl| {
                        let st_ah = state.clone();
                        let aid_ah = item.id.clone();
                        let cb_act = self.on_action.clone();
                        let item_cb = item.clone();
                        let is_needs = item.kind == AwayItemKind::NeedsYou;
                        let bg = if is_needs {
                            if act_hov { look.hover } else { look.card }
                        } else if act_hov {
                            look.hover
                        } else {
                            Hsla::transparent_black()
                        };
                        let fg = if is_needs || act_hov {
                            look.ink
                        } else {
                            look.text
                        };

                        let mut spinner = Spinner::new().size(px(12.)).color(fg);
                        if let Some(at) = self.freeze_at {
                            spinner = spinner.freeze_motion_at(at);
                        }

                        div()
                            .id(ElementId::from((
                                self.id.clone(),
                                format!("act-{}", item.id),
                            )))
                            .role(Role::Button)
                            .aria_label(SharedString::from(format!("{lbl} {}", item.title)))
                            .flex_none()
                            .min_w(px(56.))
                            .h(px(26.))
                            .px(px(10.))
                            .rounded(look.act_radius)
                            .bg(bg)
                            .when(is_needs, |d| d.shadow(look.card_shadow.clone()))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .whitespace_nowrap()
                            .cursor(if is_busy {
                                CursorStyle::Arrow
                            } else {
                                CursorStyle::PointingHand
                            })
                            .on_hover(move |over, _, cx| {
                                st_ah.update(cx, |s, cx| {
                                    if *over {
                                        s.hovered = Some(HoverTarget::Action(aid_ah.clone()));
                                    } else if s.hovered == Some(HoverTarget::Action(aid_ah.clone()))
                                    {
                                        s.hovered = None;
                                    }
                                    cx.notify();
                                });
                            })
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                if !is_busy && let Some(cb) = &cb_act {
                                    cb(&item_cb, window, cx);
                                }
                            })
                            .when(is_busy, |d| d.child(spinner))
                            .when(!is_busy, |d| d.child(lbl))
                            .test_support()
                    });

                    let st_rh = state.clone();
                    let aid_rh = item.id.clone();

                    let row_el = div()
                        .id(ElementId::from((
                            self.id.clone(),
                            format!("row-{}", item.id),
                        )))
                        .w_full()
                        .h(px(48.))
                        .pl(if narrow { px(8.) } else { px(10.) })
                        .pr(if narrow { px(6.) } else { px(8.) })
                        .rounded(look.row_radius)
                        .when(row_hov, |d| d.bg(look.hover))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .on_hover(move |over, _, cx| {
                            st_rh.update(cx, |s, cx| {
                                if *over {
                                    s.hovered = Some(HoverTarget::Row(aid_rh.clone()));
                                } else if s.hovered == Some(HoverTarget::Row(aid_rh.clone())) {
                                    s.hovered = None;
                                }
                                cx.notify();
                            });
                        })
                        .child(mark_el)
                        .child(text_col)
                        .when_some(action_btn, |d, btn| d.child(btn));

                    rows_box = rows_box.child(row_el);
                }
                rows_box
            };

            // Footer
            let more_btn = (hidden_count > 0).then(|| {
                let more_label = if expanded_all {
                    self.labels.show_less.to_string()
                } else {
                    self.labels.format_show_more(hidden_count)
                };
                let is_hov = hovered == Some(HoverTarget::More);
                let st_mh = state.clone();
                let st_mc = state.clone();
                div()
                    .id(ElementId::from((self.id.clone(), "more")))
                    .role(Role::Button)
                    .aria_label(SharedString::from(more_label.clone()))
                    .h(px(28.))
                    .px(px(8.))
                    .rounded(look.foot_btn_radius)
                    .when(is_hov, |d| d.bg(look.hover))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_hov { look.ink } else { look.text })
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |over, _, cx| {
                        st_mh.update(cx, |s, cx| {
                            s.hovered = if *over { Some(HoverTarget::More) } else { None };
                            cx.notify();
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, _, cx| {
                        st_mc.update(cx, |s, cx| {
                            s.expanded_all = !s.expanded_all;
                            cx.notify();
                        });
                    })
                    .child(more_label)
                    .child(icon_chevron(expanded_all, look.faint))
                    .test_support()
            });

            let got_it_hov = hovered == Some(HoverTarget::GotIt);
            let st_gh = state.clone();
            let st_gc = state.clone();
            let cb_col = self.on_collapsed_change.clone();
            let cb_dis = self.on_dismiss.clone();
            let got_it_btn = div()
                .id(ElementId::from((self.id.clone(), "got-it")))
                .role(Role::Button)
                .aria_label(self.labels.got_it.clone())
                .ml_auto()
                .h(px(28.))
                .pl(px(8.))
                .pr(px(10.))
                .rounded(look.foot_btn_radius)
                .when(got_it_hov, |d| d.bg(look.hover))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if got_it_hov { look.ink } else { look.text })
                .cursor(CursorStyle::PointingHand)
                .on_hover(move |over, _, cx| {
                    st_gh.update(cx, |s, cx| {
                        s.hovered = if *over {
                            Some(HoverTarget::GotIt)
                        } else {
                            None
                        };
                        cx.notify();
                    });
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |_, window, cx| {
                    if !collapsed_controlled {
                        st_gc.update(cx, |s, cx| {
                            s.collapsed = true;
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &cb_col {
                        cb(true, window, cx);
                    }
                    if let Some(cb) = &cb_dis {
                        cb(window, cx);
                    }
                })
                .child(icon_check(look.muted))
                .child(self.labels.got_it.clone())
                .test_support();

            let foot = div()
                .w_full()
                .pt(px(4.))
                .px(px(2.))
                .pb(px(0.))
                .flex()
                .items_center()
                .gap(px(4.))
                .when_some(more_btn, |d, b| d.child(b))
                .child(got_it_btn);

            div()
                .w_full()
                .p(px(4.))
                .rounded(look.card_radius)
                .bg(look.tray)
                .flex()
                .flex_col()
                .child(head)
                .child(rows_card)
                .child(foot)
                .into_any_element()
        };

        let st_m = state;
        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.labels.title)
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .font_family(theme.font_family)
            .text_size(px(13.))
            .line_height(px(20.))
            .text_color(look.text)
            .child(
                div().absolute().inset_0().child(
                    canvas(
                        move |b, _, cx| {
                            if b.size.width > px(0.) {
                                st_m.update(cx, |s, _| s.measured_width.set(b.size.width));
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .size_full(),
                ),
            )
            .child(content)
            .test_support()
    }
}

fn p_box(b: Bounds<Pixels>, x: f32, y: f32, vb: f32) -> Point<Pixels> {
    point(
        b.origin.x + b.size.width * (x / vb),
        b.origin.y + b.size.height * (y / vb),
    )
}

fn icon_item_mark(kind: AwayItemKind, look: &Look, breathe_phase: Option<f32>) -> AnyElement {
    let needs = look.needs;
    let failed = look.failed;
    let done = look.done;
    let card = look.card;

    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 14.0);
                    let white = hex(0xffffff);
                    match kind {
                        AwayItemKind::Done => {
                            paint_circle(pt(7.0, 7.0), b.size.width * (6.0 / 14.0), done, window);
                            let sw = b.size.width * (1.5 / 14.0);
                            let mut chk = PathBuilder::stroke(sw);
                            chk.move_to(pt(4.3, 7.2));
                            chk.line_to(pt(6.1, 9.0));
                            chk.line_to(pt(9.7, 5.2));
                            if let Ok(p) = chk.build() {
                                window.paint_path(p, white);
                            }
                            let cap = sw * 0.5;
                            paint_circle(pt(4.3, 7.2), cap, white, window);
                            paint_circle(pt(6.1, 9.0), cap, white, window);
                            paint_circle(pt(9.7, 5.2), cap, white, window);
                        }
                        AwayItemKind::Failed => {
                            paint_circle(pt(7.0, 7.0), b.size.width * (6.0 / 14.0), failed, window);
                            let sw = b.size.width * (1.5 / 14.0);
                            let mut stem = PathBuilder::stroke(sw);
                            stem.move_to(pt(7.0, 4.0));
                            stem.line_to(pt(7.0, 7.4));
                            if let Ok(p) = stem.build() {
                                window.paint_path(p, white);
                            }
                            let cap = sw * 0.5;
                            paint_circle(pt(7.0, 4.0), cap, white, window);
                            paint_circle(pt(7.0, 7.4), cap, white, window);
                            paint_circle(pt(7.0, 9.8), b.size.width * (0.85 / 14.0), white, window);
                        }
                        AwayItemKind::NeedsYou => {
                            if let Some(p) = breathe_phase {
                                let halo_r = b.size.width * ((5.25 + p * 3.5) / 14.0);
                                let halo_col = Hsla {
                                    a: needs.a * ((1.0 - p) * 0.35),
                                    ..needs
                                };
                                paint_circle(pt(7.0, 7.0), halo_r, halo_col, window);
                            }
                            // Outer ring r=5.25, stroke 1.5px -> outer 6.0, inner 4.5
                            paint_circle(pt(7.0, 7.0), b.size.width * (6.0 / 14.0), needs, window);
                            paint_circle(pt(7.0, 7.0), b.size.width * (4.5 / 14.0), card, window);
                            // Center dot r=2.25
                            paint_circle(pt(7.0, 7.0), b.size.width * (2.25 / 14.0), needs, window);
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_chevron(up: bool, color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(12.))
        .h(px(12.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, if up { 12.0 - y } else { y }, 12.0);
                    let sw = b.size.width * (1.4 / 12.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(pt(3.0, 4.5));
                    pb.line_to(pt(6.0, 7.5));
                    pb.line_to(pt(9.0, 4.5));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}

fn icon_check(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(14.))
        .h(px(14.))
        .child(
            canvas(
                |_, _, _| {},
                move |b: Bounds<Pixels>, _, window: &mut Window, _| {
                    let pt = |x: f32, y: f32| p_box(b, x, y, 14.0);
                    let sw = b.size.width * (1.5 / 14.0);
                    let mut pb = PathBuilder::stroke(sw);
                    pb.move_to(pt(3.0, 7.3));
                    pb.line_to(pt(5.8, 10.1));
                    pb.line_to(pt(11.2, 4.4));
                    if let Ok(p) = pb.build() {
                        window.paint_path(p, color);
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
