//! riff-uiux `Toaster`: calm toast notifications — a peeking stack that fans
//! out on hover/focus, status icons (success, error, info, loading spinner),
//! action buttons, close button on hover, and a 1px countdown hairline.

mod style;
#[cfg(test)]
mod tests;

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, Bounds, CursorStyle, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, PathBuilder, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, point, px, relative, svg,
};

use crate::a11y::A11yLabel;
use crate::button::ButtonIcon;
use crate::theme::RiffTheme;
use style::{
    DEFAULT_DURATION, DEFAULT_GAP, DEFAULT_OFFSET, DEFAULT_VISIBLE, DEFAULT_WIDTH, INLINE_OFFSET,
    Look, PEEK_OFFSET_PX, PEEK_SCALE_STEP, SPIN_PERIOD_MS,
};

fn shared_epoch() -> Instant {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

/// Visual status variant of one toast.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum ToastKind {
    #[default]
    Default,
    Success,
    Error,
    Info,
    Loading,
}

/// Corner or edge where [`Toaster`] anchors its stack.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum ToastPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

impl ToastPosition {
    pub fn is_top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }
}

pub type ToastClickCallback = Rc<dyn Fn(&mut Window, &mut App)>;
type ToastDismissCallback = Rc<dyn Fn(&str, &mut Window, &mut App)>;

/// Optional inline action button inside a toast.
#[derive(Clone)]
pub struct ToastAction {
    pub label: SharedString,
    pub on_click: Option<ToastClickCallback>,
}

impl ToastAction {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            on_click: None,
        }
    }

    pub fn on_click(mut self, f: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(f));
        self
    }
}

/// One toast entry rendered inside [`Toaster`].
#[derive(Clone)]
pub struct ToastItem {
    pub id: SharedString,
    pub kind: ToastKind,
    pub title: SharedString,
    pub description: Option<SharedString>,
    pub action: Option<ToastAction>,
    pub icon: Option<ButtonIcon>,
    /// `Some(Duration)` for timed auto-dismiss + hairline; `None` keeps open.
    pub duration: Option<Duration>,
    /// Optional explicit progress fraction (`0.0..=1.0`) for deterministic shots.
    pub timer_remaining: Option<f32>,
}

impl ToastItem {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            kind: ToastKind::Default,
            title: title.into(),
            description: None,
            action: None,
            icon: None,
            duration: Some(DEFAULT_DURATION),
            timer_remaining: None,
        }
    }

    pub fn success(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::new(id, title).kind(ToastKind::Success)
    }

    pub fn error(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::new(id, title).kind(ToastKind::Error)
    }

    pub fn info(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::new(id, title).kind(ToastKind::Info)
    }

    pub fn loading(id: impl Into<SharedString>, title: impl Into<SharedString>) -> Self {
        Self::new(id, title).kind(ToastKind::Loading).persistent()
    }

    pub fn kind(mut self, kind: ToastKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        let s = description.into();
        self.description = (!s.is_empty()).then_some(s);
        self
    }

    pub fn action(mut self, action: ToastAction) -> Self {
        self.action = Some(action);
        self
    }

    pub fn icon(mut self, icon: impl Into<ButtonIcon>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    pub fn persistent(mut self) -> Self {
        self.duration = None;
        self
    }

    pub fn timer_remaining(mut self, fraction: f32) -> Self {
        self.timer_remaining = Some(fraction.clamp(0.0, 1.0));
        self
    }
}

/// Imperative toast collection that can back a live [`Toaster`].
#[derive(Clone, Default)]
pub struct ToasterStore {
    items: Vec<ToastItem>,
    seq: usize,
}

impl ToasterStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn items(&self) -> &[ToastItem] {
        &self.items
    }

    pub fn push(&mut self, mut item: ToastItem) -> SharedString {
        if item.id.is_empty() {
            self.seq += 1;
            item.id = format!("toast-{}", self.seq).into();
        }
        if let Some(existing) = self.items.iter_mut().find(|t| t.id == item.id) {
            *existing = item.clone();
            return existing.id.clone();
        }
        let id = item.id.clone();
        self.items.push(item);
        id
    }

    pub fn update(&mut self, id: &str, f: impl FnOnce(&mut ToastItem)) -> bool {
        if let Some(existing) = self.items.iter_mut().find(|t| t.id.as_ref() == id) {
            f(existing);
            true
        } else {
            false
        }
    }

    pub fn dismiss(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|t| t.id.as_ref() != id);
        self.items.len() != before
    }

    pub fn dismiss_all(&mut self) {
        self.items.clear();
    }
}

#[derive(Default)]
struct ToasterLocalState {
    hovered: bool,
    dismissed: Vec<SharedString>,
}

/// A riff-uiux `Toaster` notification stack.
#[derive(IntoElement)]
pub struct Toaster {
    id: ElementId,
    toasts: Vec<ToastItem>,
    position: ToastPosition,
    inline: bool,
    visible_toasts: usize,
    expand: bool,
    offset: Option<Pixels>,
    gap: Pixels,
    hairline: bool,
    close_button: bool,
    label: SharedString,
    hotkey: Option<SharedString>,
    width: Pixels,
    pinned_hover: bool,
    freeze: Option<Duration>,
    on_dismiss: Option<ToastDismissCallback>,
}

impl Toaster {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            toasts: Vec::new(),
            position: ToastPosition::default(),
            inline: false,
            visible_toasts: DEFAULT_VISIBLE,
            expand: false,
            offset: None,
            gap: px(DEFAULT_GAP),
            hairline: true,
            close_button: true,
            label: "Notifications".into(),
            hotkey: Some("F8".into()),
            width: px(DEFAULT_WIDTH),
            pinned_hover: false,
            freeze: None,
            on_dismiss: None,
        }
    }

    pub fn toasts(mut self, toasts: impl IntoIterator<Item = ToastItem>) -> Self {
        self.toasts = toasts.into_iter().collect();
        self
    }

    pub fn toast(mut self, toast: ToastItem) -> Self {
        self.toasts.push(toast);
        self
    }

    pub fn position(mut self, position: ToastPosition) -> Self {
        self.position = position;
        self
    }

    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    pub fn visible_toasts(mut self, count: usize) -> Self {
        self.visible_toasts = count.max(1);
        self
    }

    pub fn expand(mut self, expand: bool) -> Self {
        self.expand = expand;
        self
    }

    pub fn offset(mut self, offset: Pixels) -> Self {
        self.offset = Some(offset);
        self
    }

    pub fn gap(mut self, gap: Pixels) -> Self {
        self.gap = gap;
        self
    }

    pub fn hairline(mut self, hairline: bool) -> Self {
        self.hairline = hairline;
        self
    }

    pub fn close_button(mut self, show: bool) -> Self {
        self.close_button = show;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn hotkey(mut self, hotkey: Option<SharedString>) -> Self {
        self.hotkey = hotkey;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    pub fn pinned_hover(mut self, hovered: bool) -> Self {
        self.pinned_hover = hovered;
        self
    }

    pub fn freeze_motion_at(mut self, elapsed: Duration) -> Self {
        self.freeze = Some(elapsed);
        self
    }

    pub fn on_dismiss(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }
}

fn paint_status_icon(kind: ToastKind, color: Hsla, spin_angle: f32) -> AnyElement {
    canvas(
        |bounds, _, _| bounds,
        move |bounds: Bounds<Pixels>, _, window: &mut Window, _cx: &mut App| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let scale = f32::from(bounds.size.width).min(f32::from(bounds.size.height)) / 24.0;
            let r = 9.25 * scale;
            let sw = 1.8 * scale;

            let stroke_arc = |start: f32, sweep: f32, col: Hsla, win: &mut Window| {
                let segs = 32;
                let mut pb = PathBuilder::stroke(px(sw));
                for i in 0..=segs {
                    let a = start + sweep * (i as f32 / segs as f32);
                    let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                    if i == 0 {
                        pb.move_to(pt);
                    } else {
                        pb.line_to(pt);
                    }
                }
                if let Ok(path) = pb.build() {
                    win.paint_path(path, col);
                }
            };

            let mut ring_col = color;
            ring_col.a *= 0.28;

            match kind {
                ToastKind::Loading => {
                    stroke_arc(spin_angle - FRAC_PI_2, TAU * 0.28, color, window);
                }
                ToastKind::Success => {
                    stroke_arc(0.0, TAU, ring_col, window);
                    let mut pb = PathBuilder::stroke(px(sw));
                    let p = |x: f32, y: f32| {
                        point(px(cx + (x - 12.0) * scale), px(cy + (y - 12.0) * scale))
                    };
                    pb.move_to(p(8.3, 12.4));
                    pb.line_to(p(10.8, 14.9));
                    pb.line_to(p(15.7, 9.6));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                }
                ToastKind::Error => {
                    stroke_arc(0.0, TAU, ring_col, window);
                    let p = |x: f32, y: f32| {
                        point(px(cx + (x - 12.0) * scale), px(cy + (y - 12.0) * scale))
                    };
                    for (a, b) in [((9.5, 9.5), (14.5, 14.5)), ((14.5, 9.5), (9.5, 14.5))] {
                        let mut pb = PathBuilder::stroke(px(sw));
                        pb.move_to(p(a.0, a.1));
                        pb.line_to(p(b.0, b.1));
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, color);
                        }
                    }
                }
                ToastKind::Info => {
                    stroke_arc(0.0, TAU, ring_col, window);
                    let p = |x: f32, y: f32| {
                        point(px(cx + (x - 12.0) * scale), px(cy + (y - 12.0) * scale))
                    };
                    let mut pb = PathBuilder::stroke(px(sw));
                    pb.move_to(p(12.0, 11.2));
                    pb.line_to(p(12.0, 15.8));
                    if let Ok(path) = pb.build() {
                        window.paint_path(path, color);
                    }
                    crate::paint::paint_circle(p(12.0, 8.2), px(sw * 0.6), color, window);
                }
                ToastKind::Default => {}
            }
        },
    )
    .size(px(18.))
    .into_any_element()
}

impl RenderOnce for Toaster {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let font_family = theme.font_family.clone();
        let id_str = self.id.to_string();
        let state =
            window.use_keyed_state(self.id.clone(), cx, |_, _| ToasterLocalState::default());

        let dismissed = state.read(cx).dismissed.clone();
        // Newest toast is index 0 (front), matching upstream `list.reverse()`.
        let active: Vec<ToastItem> = self
            .toasts
            .into_iter()
            .rev()
            .filter(|t| !dismissed.contains(&t.id))
            .take(self.visible_toasts)
            .collect();

        let has_loading = active.iter().any(|t| t.kind == ToastKind::Loading);
        let spin_angle = if let Some(at) = self.freeze {
            ((at.as_secs_f32() * 1000.0) % SPIN_PERIOD_MS / SPIN_PERIOD_MS) * TAU
        } else {
            if has_loading {
                window.request_animation_frame();
            }
            let ms = shared_epoch().elapsed().as_secs_f32() * 1000.0;
            (ms % SPIN_PERIOD_MS / SPIN_PERIOD_MS) * TAU
        };

        let expanded = self.expand || state.read(cx).hovered || self.pinned_hover;
        let show_close = self.close_button && (state.read(cx).hovered || self.pinned_hover);
        let top_edge = self.position.is_top();

        let render_card = |toast: &ToastItem, idx: usize, behind: bool| {
            let tid_close = toast.id.clone();
            let tid_action = toast.id.clone();
            let state_close = state.clone();
            let state_action = state.clone();
            let on_dismiss_close = self.on_dismiss.clone();
            let on_dismiss_action = self.on_dismiss.clone();

            let icon_el: Option<AnyElement> = if let Some(custom) = &toast.icon
                && toast.kind != ToastKind::Loading
            {
                Some(
                    svg()
                        .path(custom.0.clone())
                        .size(px(18.))
                        .text_color(look.muted)
                        .into_any_element(),
                )
            } else if toast.kind != ToastKind::Default {
                let col = match toast.kind {
                    ToastKind::Success => look.success,
                    ToastKind::Error => look.danger,
                    ToastKind::Info => look.ink,
                    ToastKind::Loading | ToastKind::Default => look.muted,
                };
                Some(paint_status_icon(toast.kind, col, spin_angle))
            } else {
                None
            };

            let hairline_frac = if self.hairline && toast.kind != ToastKind::Loading {
                toast.duration.map(|dur| {
                    if let Some(rem) = toast.timer_remaining {
                        rem
                    } else if let Some(at) = self.freeze {
                        let d = dur.as_secs_f32().max(0.001);
                        (1.0 - (at.as_secs_f32() / d)).clamp(0.0, 1.0)
                    } else {
                        0.82
                    }
                })
            } else {
                None
            };

            div()
                .relative()
                .w_full()
                .child(
                    div()
                        .relative()
                        .w_full()
                        .rounded(px(look.card_radius))
                        .bg(look.card)
                        .shadow(look.shadow.clone())
                        .overflow_hidden()
                        .child(
                            div()
                                .py(px(14.))
                                .pl(px(14.))
                                .pr(if toast.action.is_some() {
                                    px(10.)
                                } else {
                                    px(14.)
                                })
                                .flex()
                                .items_start()
                                .gap(px(10.))
                                .when(behind, |s| s.opacity(0.0))
                                .when_some(icon_el, |el, icon| {
                                    el.child(
                                        div()
                                            .size(px(20.))
                                            .flex_none()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(icon),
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
                                                .text_size(px(13.5))
                                                .line_height(px(20.))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(look.ink)
                                                .child(toast.title.clone()),
                                        )
                                        .when_some(toast.description.clone(), |el, desc| {
                                            el.child(
                                                div()
                                                    .mt(px(1.))
                                                    .text_size(px(13.))
                                                    .line_height(px(18.))
                                                    .text_color(look.muted)
                                                    .child(desc),
                                            )
                                        }),
                                )
                                .when_some(toast.action.clone(), |el, act| {
                                    let on_click = act.on_click.clone();
                                    let btn_hover = look.button_hover;
                                    el.child(
                                        div()
                                            .id((SharedString::from(format!("{id_str}-act")), idx))
                                            .flex_none()
                                            .self_center()
                                            .h(px(28.))
                                            .px(px(10.))
                                            .rounded(px(look.action_radius))
                                            .bg(look.button)
                                            .hover(move |s| s.bg(btn_hover))
                                            .cursor(CursorStyle::PointingHand)
                                            .flex()
                                            .items_center()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(look.ink)
                                            .on_click(move |_, window, cx| {
                                                if let Some(cb) = &on_click {
                                                    cb(window, cx);
                                                }
                                                state_action.update(cx, |st, cx| {
                                                    st.dismissed.push(tid_action.clone());
                                                    cx.notify();
                                                });
                                                if let Some(cb) = &on_dismiss_action {
                                                    cb(&tid_action, window, cx);
                                                }
                                            })
                                            .child(act.label),
                                    )
                                }),
                        )
                        .when(!behind, |el| {
                            el.when_some(hairline_frac, |el, frac| {
                                el.child(
                                    div()
                                        .absolute()
                                        .left(px(14.))
                                        .right(px(14.))
                                        .bottom_0()
                                        .h(px(1.))
                                        .child(div().h_full().w(relative(frac)).bg(look.hairline)),
                                )
                            })
                        }),
                )
                .when(show_close && !behind, |el| {
                    let ink = look.ink;
                    el.child(
                        div()
                            .id((SharedString::from(format!("{id_str}-close")), idx))
                            .absolute()
                            .top(px(-7.))
                            .left(px(-7.))
                            .size(px(20.))
                            .rounded(px(999.))
                            .bg(look.card)
                            .shadow(look.close_shadow.clone())
                            .text_color(look.muted)
                            .hover(move |s| s.text_color(ink))
                            .cursor(CursorStyle::PointingHand)
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(move |_, window, cx| {
                                state_close.update(cx, |st, cx| {
                                    st.dismissed.push(tid_close.clone());
                                    cx.notify();
                                });
                                if let Some(cb) = &on_dismiss_close {
                                    cb(&tid_close, window, cx);
                                }
                            })
                            .child(
                                svg()
                                    .path("icons/x.svg")
                                    .size(px(11.))
                                    .text_color(look.muted),
                            ),
                    )
                })
        };

        let offset = self.offset.unwrap_or(px(if self.inline {
            INLINE_OFFSET
        } else {
            DEFAULT_OFFSET
        }));
        let _ = offset;

        let region_label = match &self.hotkey {
            Some(hk) => SharedString::from(format!("{} ({hk})", self.label)),
            None => self.label.clone(),
        };

        let state_hover = state.clone();
        let stack: AnyElement = if expanded || active.len() <= 1 {
            let ordered: Vec<(usize, &ToastItem)> = if top_edge {
                active.iter().enumerate().collect()
            } else {
                active.iter().enumerate().rev().collect()
            };
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(self.gap)
                .children(ordered.into_iter().map(|(i, t)| render_card(t, i, false)))
                .into_any_element()
        } else {
            // Collapsed peeking stack: draw back-to-front so front toast sits on top.
            let n = active.len();
            let peek_extra = PEEK_OFFSET_PX * (n - 1) as f32;
            let mut layers: Vec<AnyElement> = Vec::with_capacity(n);
            for i in (1..n).rev() {
                let inset_x = f32::from(self.width) * (i as f32 * PEEK_SCALE_STEP) * 0.5;
                let shift = i as f32 * PEEK_OFFSET_PX;
                let layer = div()
                    .absolute()
                    .left(px(inset_x))
                    .right(px(inset_x))
                    .when(top_edge, |s| {
                        s.top(px(shift)).bottom(px(peek_extra - shift))
                    })
                    .when(!top_edge, |s| {
                        s.bottom(px(shift)).top(px(peek_extra - shift))
                    })
                    .rounded(px(look.card_radius))
                    .bg(look.card)
                    .shadow(look.shadow.clone())
                    .into_any_element();
                layers.push(layer);
            }
            layers.push(
                div()
                    .relative()
                    .w_full()
                    .when(top_edge, |s| s.mb(px(peek_extra)))
                    .when(!top_edge, |s| s.mt(px(peek_extra)))
                    .child(render_card(&active[0], 0, false))
                    .into_any_element(),
            );
            div()
                .relative()
                .w_full()
                .children(layers)
                .into_any_element()
        };

        let root = div()
            .id(self.id)
            .w(self.width)
            .font_family(font_family)
            .text_color(look.text)
            .on_hover(move |&hovered, _, cx| {
                state_hover.update(cx, |st, cx| {
                    st.hovered = hovered;
                    cx.notify();
                });
            })
            .child(stack);

        A11yLabel::with_role(root, Role::Region, Some(region_label))
    }
}
