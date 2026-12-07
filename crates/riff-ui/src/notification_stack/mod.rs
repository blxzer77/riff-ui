//! riff-uiux `NotificationStack`: stacked announcement/notice cards where up to
//! two behind cards peek beneath the front card, each with optional badge,
//! top-right radial-faded line-art pattern (`orbit`, `grid`, `rays`), action
//! button, and dismiss button revealing the next card.

mod style;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::f32::consts::PI;
use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, canvas,
    div, point, prelude::FluentBuilder as _, px, quad, relative, size,
};

use crate::paint;
use crate::theme::RiffTheme;
use style::{
    ARROW_ICON_SIZE, BADGE_FONT_SIZE, BADGE_LINE_HEIGHT, BADGE_PAD_X, BADGE_PAD_Y, BODY_PAD_BOTTOM,
    BODY_PAD_TOP, BODY_PAD_X, BTN_FONT_SIZE, BTN_GAP, BTN_LINE_HEIGHT, BTN_MARGIN_TOP,
    BTN_MIN_HEIGHT, BTN_PAD_X, BTN_PAD_Y, CLOSE_ICON_SIZE, CLOSE_SIZE, Look, MAX_WIDTH, PATTERN_H,
    PATTERN_W, PEEK, TEXT_FONT_SIZE, TEXT_LINE_HEIGHT, TEXT_MARGIN_TOP, TITLE_FONT_SIZE,
    TITLE_LINE_HEIGHT, TOP_GAP, TOP_MARGIN_BOTTOM, TOP_MIN_HEIGHT,
};

pub type NoticeActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
pub type NoticeDismissHandler = Rc<dyn Fn(&Notice, &mut Window, &mut App) + 'static>;

/// Decorative top-right line art pattern on a notice card.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash)]
pub enum NoticePattern {
    #[default]
    Orbit,
    Grid,
    Rays,
}

/// Optional call-to-action button/link on a [`Notice`].
#[derive(Clone)]
pub struct NoticeAction {
    pub label: SharedString,
    pub href: Option<SharedString>,
    pub external: bool,
    pub on_click: Option<NoticeActionHandler>,
}

impl NoticeAction {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            href: None,
            external: false,
            on_click: None,
        }
    }

    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        let h = href.into();
        self.href = (!h.is_empty()).then_some(h);
        self
    }

    pub fn external(mut self, external: bool) -> Self {
        self.external = external;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

/// One notice item inside a [`NotificationStack`].
#[derive(Clone)]
pub struct Notice {
    pub id: SharedString,
    pub badge: Option<SharedString>,
    pub title: SharedString,
    pub text: SharedString,
    pub action: Option<NoticeAction>,
    pub pattern: NoticePattern,
}

impl Notice {
    pub fn new(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        text: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            badge: None,
            title: title.into(),
            text: text.into(),
            action: None,
            pattern: NoticePattern::Orbit,
        }
    }

    pub fn badge(mut self, badge: impl Into<SharedString>) -> Self {
        let b = badge.into();
        self.badge = (!b.is_empty()).then_some(b);
        self
    }

    pub fn action(mut self, action: NoticeAction) -> Self {
        self.action = Some(action);
        self
    }

    pub fn pattern(mut self, pattern: NoticePattern) -> Self {
        self.pattern = pattern;
        self
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NotificationStackPin {
    pub close_hover: bool,
    pub btn_hover: bool,
}

struct StackState {
    dismissed: HashSet<SharedString>,
    close_hovered: bool,
    btn_hovered: bool,
}

impl StackState {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            dismissed: HashSet::new(),
            close_hovered: false,
            btn_hovered: false,
        }
    }
}

/// Stacked notification cards matching riff-uiux's `NotificationStack`.
#[derive(IntoElement)]
pub struct NotificationStack {
    id: ElementId,
    notices: Vec<Notice>,
    width: Option<Pixels>,
    on_dismiss: Option<NoticeDismissHandler>,
    pin: NotificationStackPin,
}

impl NotificationStack {
    pub fn new(id: impl Into<ElementId>, notices: impl IntoIterator<Item = Notice>) -> Self {
        Self {
            id: id.into(),
            notices: notices.into_iter().collect(),
            width: None,
            on_dismiss: None,
            pin: NotificationStackPin::default(),
        }
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_dismiss(
        mut self,
        handler: impl Fn(&Notice, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_dismiss = Some(Rc::new(handler));
        self
    }

    pub fn pin(mut self, pin: NotificationStackPin) -> Self {
        self.pin = pin;
        self
    }
}

/// Evaluates CSS `radial-gradient(120% 110% at 100% 0%, #000 20%, transparent 70%)`
/// in 220×160 viewBox coordinates.
fn pattern_mask_alpha(x: f32, y: f32) -> f32 {
    let rx = 220. * 1.2;
    let ry = 160. * 1.1;
    let dx = (x - 220.) / rx;
    let dy = y / ry;
    let d = (dx * dx + dy * dy).sqrt();
    if d <= 0.2 {
        1.
    } else if d >= 0.7 {
        0.
    } else {
        1. - (d - 0.2) / 0.5
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_faded_segment(
    bounds: Bounds<Pixels>,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    steps: usize,
    base_color: Hsla,
    window: &mut Window,
) {
    let sx = bounds.size.width / 220.;
    let sy = bounds.size.height / 160.;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let ax = x0 + (x1 - x0) * t0;
        let ay = y0 + (y1 - y0) * t0;
        let bx = x0 + (x1 - x0) * t1;
        let by = y0 + (y1 - y0) * t1;
        let alpha = pattern_mask_alpha((ax + bx) * 0.5, (ay + by) * 0.5);
        if alpha <= 0.01 {
            continue;
        }
        let col = Hsla {
            a: base_color.a * alpha,
            ..base_color
        };
        let mut b = PathBuilder::stroke(px(1.));
        b.move_to(point(bounds.left() + sx * ax, bounds.top() + sy * ay));
        b.line_to(point(bounds.left() + sx * bx, bounds.top() + sy * by));
        if let Ok(path) = b.build() {
            window.paint_path(path, col);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_faded_arc(
    bounds: Bounds<Pixels>,
    cx: f32,
    cy: f32,
    radius: f32,
    start_rad: f32,
    end_rad: f32,
    steps: usize,
    base_color: Hsla,
    window: &mut Window,
) {
    let sx = bounds.size.width / 220.;
    let sy = bounds.size.height / 160.;
    for i in 0..steps {
        let a0 = start_rad + (end_rad - start_rad) * (i as f32 / steps as f32);
        let a1 = start_rad + (end_rad - start_rad) * ((i + 1) as f32 / steps as f32);
        let x0 = cx + radius * a0.cos();
        let y0 = cy + radius * a0.sin();
        let x1 = cx + radius * a1.cos();
        let y1 = cy + radius * a1.sin();
        let mx = (x0 + x1) * 0.5;
        let my = (y0 + y1) * 0.5;
        if mx < 0. || mx > 220. || my < 0. || my > 160. {
            continue;
        }
        let alpha = pattern_mask_alpha(mx, my);
        if alpha <= 0.01 {
            continue;
        }
        let col = Hsla {
            a: base_color.a * alpha,
            ..base_color
        };
        let mut b = PathBuilder::stroke(px(1.));
        b.move_to(point(bounds.left() + sx * x0, bounds.top() + sy * y0));
        b.line_to(point(bounds.left() + sx * x1, bounds.top() + sy * y1));
        if let Ok(path) = b.build() {
            window.paint_path(path, col);
        }
    }
}

fn paint_pattern(bounds: Bounds<Pixels>, kind: NoticePattern, look: &Look, window: &mut Window) {
    let sx = bounds.size.width / 220.;
    let sy = bounds.size.height / 160.;
    let paint_dot = |x: f32, y: f32, window: &mut Window| {
        let alpha = pattern_mask_alpha(x, y);
        if alpha > 0.01 {
            let col = Hsla {
                a: look.dot.a * alpha,
                ..look.dot
            };
            paint::paint_circle(
                point(bounds.left() + sx * x, bounds.top() + sy * y),
                sx * 3.5,
                col,
                window,
            );
        }
    };

    match kind {
        NoticePattern::Orbit => {
            for r in [46.0_f32, 86.0, 128.0] {
                paint_faded_arc(bounds, 190., 10., r, 0., 2. * PI, 48, look.art, window);
            }
            paint_faded_segment(bounds, 60., 160., 220., 0., 16, look.art, window);
            paint_faded_segment(bounds, 0., 58., 220., 58., 16, look.art, window);
            paint_faded_segment(bounds, 150., 0., 150., 160., 12, look.art, window);
            paint_dot(150., 58., window);
        }
        NoticePattern::Grid => {
            // Subtle fill tile at (150, 50, 30, 30)
            let tile_alpha = pattern_mask_alpha(165., 65.);
            if tile_alpha > 0.01 {
                let col = Hsla {
                    a: look.fill.a * tile_alpha,
                    ..look.fill
                };
                window.paint_quad(quad(
                    Bounds::new(
                        point(bounds.left() + sx * 150., bounds.top() + sy * 50.),
                        size(sx * 30., sy * 30.),
                    ),
                    Corners::default(),
                    col,
                    gpui_kit::Edges::all(px(0.)),
                    Hsla::transparent_black(),
                    gpui_kit::BorderStyle::Solid,
                ));
            }
            for x in [30., 60., 90., 120., 150., 180., 210.] {
                paint_faded_segment(bounds, x, 0., x, 160., 12, look.art, window);
            }
            for y in [20., 50., 80., 110., 140.] {
                paint_faded_segment(bounds, 0., y, 220., y, 16, look.art, window);
            }
            paint_dot(180., 50., window);
        }
        NoticePattern::Rays => {
            for i in 0..8 {
                let ang = (i as f32 * PI) / 16.;
                let x1 = 210. - ang.cos() * 230.;
                let y1 = 6. + ang.sin() * 230.;
                paint_faded_segment(bounds, 210., 6., x1, y1, 16, look.art, window);
            }
            // Quarter arc from (120, 6) to (210, 96) centered at (210, 6) radius 90
            paint_faded_arc(bounds, 210., 6., 90., PI / 2., PI, 24, look.art, window);
            paint_dot(146., 70., window);
        }
    }
}

fn paint_close_icon(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 16.;
    let sy = bounds.size.height / 16.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut b1 = PathBuilder::stroke(sx * 1.4);
    b1.move_to(p(4., 4.));
    b1.line_to(p(12., 12.));
    if let Ok(path) = b1.build() {
        window.paint_path(path, color);
    }
    let mut b2 = PathBuilder::stroke(sx * 1.4);
    b2.move_to(p(12., 4.));
    b2.line_to(p(4., 12.));
    if let Ok(path) = b2.build() {
        window.paint_path(path, color);
    }
}

fn paint_external_arrow(bounds: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 16.;
    let sy = bounds.size.height / 16.;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut stem = PathBuilder::stroke(sx * 1.4);
    stem.move_to(p(5., 11.));
    stem.line_to(p(11., 5.));
    if let Ok(path) = stem.build() {
        window.paint_path(path, color);
    }
    let mut head = PathBuilder::stroke(sx * 1.4);
    head.move_to(p(6., 5.));
    head.line_to(p(11., 5.));
    head.line_to(p(11., 10.));
    if let Ok(path) = head.build() {
        window.paint_path(path, color);
    }
}

impl RenderOnce for NotificationStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::from_theme(&theme);
        let state_entity: Entity<StackState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| StackState::new(cx));

        let (dismissed, close_hovered, btn_hovered) = {
            let s = state_entity.read(cx);
            (s.dismissed.clone(), s.close_hovered, s.btn_hovered)
        };

        let visible: Vec<Notice> = self
            .notices
            .into_iter()
            .filter(|n| !dismissed.contains(&n.id))
            .collect();

        if visible.is_empty() {
            return div().id(self.id).into_any_element();
        }

        let behind = visible.len().saturating_sub(1).min(2);
        let front = visible[0].clone();
        let bottom_pad = PEEK * behind as f32;

        // Render behind cards first so front card paints above them cleanly.
        let mut behind_cards: Vec<AnyElement> = Vec::with_capacity(behind);
        for d in (1..=behind).rev() {
            let inset_pct = d as f32 * 0.025;
            let top_off = PEEK * d as f32;
            let bot_off = PEEK * (behind - d) as f32;
            behind_cards.push(
                div()
                    .absolute()
                    .top(top_off)
                    .bottom(bot_off)
                    .left(relative(inset_pct))
                    .right(relative(inset_pct))
                    .rounded(look.card_radius)
                    .bg(look.card)
                    .border_1()
                    .border_color(look.line)
                    .shadow(look.card_shadows.clone())
                    .into_any_element(),
            );
        }

        // Front card
        let close_is_hovered = close_hovered || self.pin.close_hover;
        let close_fg = if close_is_hovered {
            look.ink
        } else {
            look.muted
        };
        let close_bg = if close_is_hovered {
            look.close_hover
        } else {
            Hsla::transparent_black()
        };
        let st_ch = state_entity.clone();
        let st_cc = state_entity.clone();
        let front_for_dismiss = front.clone();
        let on_dismiss = self.on_dismiss.clone();

        let badge_el: AnyElement = if let Some(badge) = &front.badge {
            let upper = SharedString::from(badge.to_uppercase());
            div()
                .py(BADGE_PAD_Y)
                .px(BADGE_PAD_X)
                .rounded_full()
                .bg(look.badge_bg)
                .border_1()
                .border_color(look.line)
                .child(paint::tracked_text_el(
                    upper,
                    theme.font_family.clone(),
                    BADGE_FONT_SIZE,
                    BADGE_LINE_HEIGHT,
                    FontWeight::MEDIUM,
                    BADGE_FONT_SIZE * 0.06,
                    look.badge_fg,
                    window,
                ))
                .into_any_element()
        } else {
            div().into_any_element()
        };

        let close_btn = div()
            .id((self.id.clone(), "close"))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("Dismiss {}", front.title)))
            .flex_none()
            .size(CLOSE_SIZE)
            .mt(px(-2.))
            .mr(px(-6.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.close_radius)
            .bg(close_bg)
            .cursor_pointer()
            .on_hover(move |h, _, cx| {
                st_ch.update(cx, |s, cx| {
                    if s.close_hovered != *h {
                        s.close_hovered = *h;
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                st_cc.update(cx, |s, cx| {
                    s.dismissed.insert(front_for_dismiss.id.clone());
                    s.close_hovered = false;
                    cx.notify();
                });
                if let Some(cb) = &on_dismiss {
                    cb(&front_for_dismiss, window, cx);
                }
            })
            .child(
                div().size(CLOSE_ICON_SIZE).flex_none().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| paint_close_icon(bounds, close_fg, window),
                    )
                    .size_full(),
                ),
            );

        let title_el = if front.title.len() <= 38 && !front.title.contains('\n') {
            paint::tracked_text_el(
                front.title.clone(),
                theme.font_family.clone(),
                TITLE_FONT_SIZE,
                TITLE_LINE_HEIGHT,
                FontWeight::MEDIUM,
                paint::tracking(TITLE_FONT_SIZE),
                look.ink,
                window,
            )
        } else {
            div()
                .text_size(TITLE_FONT_SIZE)
                .line_height(TITLE_LINE_HEIGHT)
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.ink)
                .child(front.title.clone())
                .into_any_element()
        };

        let action_el = front.action.map(|act| {
            let btn_is_hovered = btn_hovered || self.pin.btn_hover;
            let btn_bg = if btn_is_hovered {
                look.btn_hover
            } else {
                look.btn_bg
            };
            let btn_r = look.btn_radius;
            let btn_shadows = look.btn_shadows.clone();
            let arrow_col = look.muted;
            let st_bh = state_entity.clone();
            let on_click = act.on_click.clone();
            let show_arrow = act.href.is_some() && act.external;

            div().mt(BTN_MARGIN_TOP).flex().child(
                div()
                    .id((self.id.clone(), "action"))
                    .role(Role::Button)
                    .relative()
                    .min_h(BTN_MIN_HEIGHT)
                    .py(BTN_PAD_Y)
                    .px(BTN_PAD_X)
                    .flex()
                    .items_center()
                    .gap(BTN_GAP)
                    .rounded(btn_r)
                    .cursor_pointer()
                    .on_hover(move |h, _, cx| {
                        st_bh.update(cx, |s, cx| {
                            if s.btn_hovered != *h {
                                s.btn_hovered = *h;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        if let Some(cb) = &on_click {
                            cb(window, cx);
                        }
                    })
                    .child(
                        div().absolute().inset_0().child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, (), window, _| {
                                    paint::drop_shadows(bounds, btn_r, &btn_shadows, window);
                                    window.paint_quad(quad(
                                        bounds,
                                        Corners::all(btn_r),
                                        btn_bg,
                                        gpui_kit::Edges::all(px(0.)),
                                        Hsla::transparent_black(),
                                        gpui_kit::BorderStyle::Solid,
                                    ));
                                },
                            )
                            .size_full(),
                        ),
                    )
                    .child(
                        div()
                            .relative()
                            .text_size(BTN_FONT_SIZE)
                            .line_height(BTN_LINE_HEIGHT)
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.ink)
                            .child(act.label),
                    )
                    .when(show_arrow, |d| {
                        d.child(
                            div().relative().size(ARROW_ICON_SIZE).flex_none().child(
                                canvas(
                                    |_, _, _| {},
                                    move |bounds, (), window, _| {
                                        paint_external_arrow(bounds, arrow_col, window);
                                    },
                                )
                                .size_full(),
                            ),
                        )
                    }),
            )
        });

        let pattern_kind = front.pattern;
        let pattern_look = look.clone();

        let front_card = div()
            .id((self.id.clone(), "front"))
            .relative()
            .w_full()
            .mb(bottom_pad)
            .overflow_hidden()
            .rounded(look.card_radius)
            .bg(look.card)
            .border_1()
            .border_color(look.line)
            .shadow(look.card_shadows)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .w(PATTERN_W)
                    .h(PATTERN_H)
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, (), window, _| {
                                paint_pattern(bounds, pattern_kind, &pattern_look, window);
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .relative()
                    .pt(BODY_PAD_TOP)
                    .px(BODY_PAD_X)
                    .pb(BODY_PAD_BOTTOM)
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .min_h(TOP_MIN_HEIGHT)
                            .mb(TOP_MARGIN_BOTTOM)
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(TOP_GAP)
                            .child(badge_el)
                            .child(close_btn),
                    )
                    .child(title_el)
                    .child(
                        div()
                            .mt(TEXT_MARGIN_TOP)
                            .max_w(px(300.))
                            .text_size(TEXT_FONT_SIZE)
                            .line_height(TEXT_LINE_HEIGHT)
                            .text_color(look.muted)
                            .child(front.text),
                    )
                    .when_some(action_el, |d, btn| d.child(btn)),
            );

        div()
            .id(self.id)
            .role(Role::Region)
            .aria_label("Notifications")
            .relative()
            .w_full()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.max_w(MAX_WIDTH))
            .font_family(theme.font_family)
            .text_color(look.ink)
            .children(behind_cards)
            .child(front_card)
            .into_any_element()
    }
}
