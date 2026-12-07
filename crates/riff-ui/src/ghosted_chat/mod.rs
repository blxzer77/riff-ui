//! riff-uiux `GhostedChat`: 3:2 card illustration of three unanswered chat
//! bubbles marked as "Read", a glowing `"Hello?"` bubble with a red shine
//! sweep, and a hover reveal that hides the status/read labels, lifts the
//! bubbles, and pops in a blue `"👎"` reply bubble.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ContentMask, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, ShapedLine, SharedString,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, TextAlign, TextRun, Window,
    canvas, div, font, img, point, prelude::FluentBuilder as _, px, size,
};

use crate::theme::RiffTheme;
use style::{
    BUBBLE_1, BUBBLE_2, BUBBLE_3, CONTENT_SCALE, DEFAULT_LABEL, Look, READ_TEXT, REPLY_EMOJI,
    SCALED_H, SCALED_LEFT, SCALED_TOP, SCALED_W, SHINE_PERIOD_MS, STATUS_TEXT, VIEW_H, VIEW_W,
    alert_glow_image, arrival_opacities,
};

pub type HoverHandler = Rc<dyn Fn(bool, &mut Window, &mut App) + 'static>;

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct GhostedChatPin {
    /// Force the hover state (hides status/read, shifts bubbles up, shows `"👎"` reply).
    pub hovered: Option<bool>,
    /// Freeze arrival and `"Hello?"` red-shine sweep at this elapsed timestamp.
    pub freeze: Option<Duration>,
}

struct GhostedChatState {
    hovered: bool,
    started: Instant,
    root_width: Cell<Pixels>,
}

/// Three unanswered chat messages marked as "Read"; hovering lifts the bubbles
/// and reveals a blue `"👎"` reply.
#[derive(IntoElement)]
pub struct GhostedChat {
    id: ElementId,
    label: SharedString,
    width: Option<Pixels>,
    on_hover_change: Option<HoverHandler>,
    pin: Option<GhostedChatPin>,
}

impl GhostedChat {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: DEFAULT_LABEL.into(),
            width: None,
            on_hover_change: None,
            pin: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_hover_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hover_change = Some(Rc::new(handler));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: GhostedChatPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for GhostedChat {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = look.dark;
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                GhostedChatState {
                    hovered: false,
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                }
            });

        let (state_hovered, root_w, started) = {
            let s = state.read(cx);
            (s.hovered, s.root_width.get().as_f32(), s.started)
        };

        let hovered = pin
            .as_ref()
            .and_then(|p| p.hovered)
            .unwrap_or(state_hovered);

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if root_w > 1.0 {
            root_w
        } else {
            VIEW_W
        };
        let disp_h = disp_w * (VIEW_H / VIEW_W);
        let u = disp_w / VIEW_W;
        let k = u * CONTENT_SCALE;

        let elapsed_ms = if reduce_motion {
            0.0
        } else if let Some(at) = frozen {
            at.as_secs_f32() * 1000.0
        } else {
            started.elapsed().as_secs_f32() * 1000.0
        };

        if frozen.is_none() && !reduce_motion {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        // Frozen Compare cells & reduced-motion show all elements at settled visibility.
        let settled = reduce_motion || frozen.is_some();
        let arr = arrival_opacities(elapsed_ms, settled);

        let shine_phase = if reduce_motion || frozen == Some(Duration::ZERO) {
            None
        } else {
            Some((elapsed_ms / SHINE_PERIOD_MS).rem_euclid(1.0))
        };

        let bubble_shadows = look.bubble_shadows(k);
        let bubble_fs = px(12.5 * k);
        let bubble_lh = px(12.5 * 1.3 * k);

        let make_bubble = |text: &'static str, max_w_px: Option<f32>, opacity: f32| {
            div()
                .flex_none()
                .when_some(max_w_px, |d, mw| d.max_w(px(mw)))
                .py(px(7.0 * k))
                .px(px(12.0 * k))
                .rounded_tl(px(14.0 * k))
                .rounded_tr(px(14.0 * k))
                .rounded_br(px(4.0 * k))
                .rounded_bl(px(14.0 * k))
                .bg(look.bubble_bg)
                .border_1()
                .border_color(look.bubble_border)
                .shadow(bubble_shadows.clone())
                .text_size(bubble_fs)
                .line_height(bubble_lh)
                .font_weight(FontWeight::MEDIUM)
                .text_color(look.bubble_text)
                .opacity(opacity)
                .child(text)
        };

        let family = theme.font_family.clone();
        let alert_shine = look.alert_shine;
        let alert_label = div()
            .relative()
            .text_size(bubble_fs)
            .line_height(bubble_lh)
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.alert_text)
            .whitespace_nowrap()
            .child(BUBBLE_3)
            .when_some(shine_phase, |d, phase| {
                let family_c = family.clone();
                d.child(
                    div().absolute().inset_0().child(
                        canvas(
                            move |_, window, _| {
                                let mut f = font(family_c.clone());
                                f.weight = FontWeight::MEDIUM;
                                let make = |alpha: f32| {
                                    let mut c = alert_shine;
                                    c.a *= alpha;
                                    window.text_system().shape_line(
                                        SharedString::from(BUBBLE_3),
                                        bubble_fs,
                                        &[TextRun {
                                            len: BUBBLE_3.len(),
                                            font: f.clone(),
                                            color: c,
                                            ..Default::default()
                                        }],
                                        None,
                                    )
                                };
                                (make(0.35), make(0.72), make(1.0))
                            },
                            move |bounds: Bounds<Pixels>,
                                  (soft, mid, core): (ShapedLine, ShapedLine, ShapedLine),
                                  window: &mut Window,
                                  cx| {
                                let w = bounds.size.width.as_f32().max(1.0);
                                let center = -0.5 * w + 2.0 * w * phase;
                                let mut draw_band = |line: &ShapedLine, half: f32| {
                                    let clip = Bounds::new(
                                        point(bounds.origin.x + px(center - half), bounds.origin.y),
                                        size(px(half * 2.0), bounds.size.height),
                                    );
                                    window.with_content_mask(
                                        Some(ContentMask { bounds: clip }),
                                        |window| {
                                            let _ = line.paint(
                                                bounds.origin,
                                                bubble_lh,
                                                TextAlign::Left,
                                                None,
                                                window,
                                                cx,
                                            );
                                        },
                                    );
                                };
                                draw_band(&soft, 0.30 * w);
                                draw_band(&mid, 0.18 * w);
                                draw_band(&core, 0.08 * w);
                            },
                        )
                        .size_full(),
                    ),
                )
            });

        // Bubble 3 ("Hello?") + blurred pastel glow underneath (bottom -6px, w 100%, h 22px, blur 12px)
        let bubble_3 = div()
            .relative()
            .flex_none()
            .mb(px(6.0 * k))
            .opacity(arr[3])
            .child(
                div()
                    .absolute()
                    .left(px(-36.0 * k))
                    .right(px(-36.0 * k))
                    .bottom(px((-6.0 - 36.0) * k))
                    .h(px((22.0 + 72.0) * k))
                    .child(img(alert_glow_image(dark)).size_full()),
            )
            .child(
                div()
                    .relative()
                    .py(px(6.0 * k))
                    .px(px(11.0 * k))
                    .rounded_tl(px(14.0 * k))
                    .rounded_tr(px(14.0 * k))
                    .rounded_br(px(4.0 * k))
                    .rounded_bl(px(14.0 * k))
                    .bg(look.bubble_bg)
                    .border_1()
                    .border_color(look.bubble_border)
                    .shadow(bubble_shadows.clone())
                    .child(alert_label),
            );

        let status_opacity = if hovered { 0.0 } else { arr[0] };
        let read_opacity = if hovered { 0.0 } else { arr[4] };
        let bubbles_shift_y = if hovered { -12.0 * k } else { 0.0 };

        let status_el = div()
            .flex_none()
            .text_size(px(11.0 * k))
            .line_height(px(11.0 * 1.4 * k))
            .text_color(look.status)
            .opacity(status_opacity)
            .child(STATUS_TEXT);

        let read_el = div()
            .flex_none()
            .mt(px(2.0 * k))
            .text_size(px(10.5 * k))
            .line_height(px(10.5 * 1.4 * k))
            .text_color(look.read)
            .opacity(read_opacity)
            .child(READ_TEXT);

        // Bubble 2 max-width: min(68% of (316 - 14), 26ch) ≈ 202.8px unscaled
        let b2_max_w = 202.8 * k;

        let bubbles_col = div()
            .relative()
            .top(px(bubbles_shift_y))
            .w_full()
            .pr(px(14.0 * k))
            .flex()
            .flex_col()
            .items_end()
            .gap(px(5.0 * k))
            .child(make_bubble(BUBBLE_1, None, arr[1]))
            .child(make_bubble(BUBBLE_2, Some(b2_max_w), arr[2]))
            .child(bubble_3)
            .child(read_el);

        let reply_el = hovered.then(|| {
            div()
                .id(ElementId::from((self.id.clone(), "reply")))
                .aria_label("Thumbs down reply")
                .test_support()
                .absolute()
                .left(px(64.0 * k))
                .bottom(px(68.0 * k))
                .py(px(6.0 * k))
                .px(px(12.0 * k))
                .rounded_tl(px(14.0 * k))
                .rounded_tr(px(14.0 * k))
                .rounded_br(px(14.0 * k))
                .rounded_bl(px(4.0 * k))
                .bg(look.reply_bg)
                .border_1()
                .border_color(look.reply_bg)
                .shadow(look.reply_shadows(k))
                .text_size(px(15.0 * k))
                .line_height(px(15.0 * 1.1 * k))
                .text_color(look.reply_text)
                .child(REPLY_EMOJI)
        });

        let content = div()
            .absolute()
            .left(px(SCALED_LEFT * u))
            .top(px(SCALED_TOP * u))
            .w(px(SCALED_W * u))
            .h(px(SCALED_H * u))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.0 * k))
            .child(status_el)
            .child(bubbles_col)
            .when_some(reply_el, |d, el| d.child(el));

        let st_w = state.clone();
        let st_hov = state.clone();
        let on_hov = self.on_hover_change.clone();

        div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(self.label.clone())
            .test_support()
            .relative()
            .font_family(theme.font_family)
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .h(px(disp_h))
            .on_hover(move |h, window, cx| {
                let mut changed = None;
                st_hov.update(cx, |s, cx| {
                    if s.hovered != *h {
                        s.hovered = *h;
                        changed = Some(*h);
                        cx.notify();
                    }
                });
                if let Some(next) = changed
                    && let Some(cb) = &on_hov
                {
                    cb(next, window, cx);
                }
            })
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let w = bounds.size.width;
                        let s = st_w.read(cx);
                        if (s.root_width.get() - w).abs() > px(1.) {
                            s.root_width.set(w);
                            let st_resize = st_w.clone();
                            window.on_next_frame(move |_, cx| {
                                st_resize.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(content)
    }
}
