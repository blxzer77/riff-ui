//! riff-uiux `TeamInvite`: 3:2 card illustration of two connected teammates
//! and a third avatar dragged by a cursor into an empty dashed slot, joining
//! the team with an animated solid connector and popping online status dot.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, FontWeight, ImageSource, InteractiveElement as _,
    IntoElement, ObjectFit, ParentElement as _, Pixels, RenderImage, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _,
    TestSupportExt as _, Window, canvas, div, img, prelude::FluentBuilder as _, px,
};

use crate::paint::paint_circle;
use crate::theme::RiffTheme;
use style::{
    CURSOR_H_U, CURSOR_OFFSET_X_U, CURSOR_OFFSET_Y_U, CURSOR_SHADOW_PAD_U, CURSOR_W_U, Look,
    NODE_A_CENTER, NODE_B_CENTER, NODE_PAD, NODE_SIZE, VIEW_H, VIEW_W, cursor_image,
    render_lines_image, sample_timeline,
};

/// One teammate entry in [`TeamInvite`].
#[derive(Clone)]
pub struct TeamInviteAvatar {
    pub src: Option<ImageSource>,
    pub name: Option<SharedString>,
}

impl Default for TeamInviteAvatar {
    fn default() -> Self {
        Self::new()
    }
}

impl TeamInviteAvatar {
    pub fn new() -> Self {
        Self {
            src: None,
            name: None,
        }
    }

    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    pub fn image(self, image: impl Into<ImageSource>) -> Self {
        self.src(image)
    }

    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        let s: SharedString = name.into();
        self.name = (!s.trim().is_empty()).then_some(s);
        self
    }

    fn initial(&self) -> String {
        self.name
            .as_deref()
            .and_then(|n| n.trim().chars().next())
            .map(|c| c.to_uppercase().to_string())
            .unwrap_or_else(|| "?".to_owned())
    }
}

/// Deterministic pin overrides for stories and tests.
#[derive(Clone, Debug, Default)]
pub struct TeamInvitePin {
    /// Freeze the 4.4s loop at this elapsed timestamp.
    pub freeze: Option<Duration>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LinesKey {
    dark: bool,
    w: u32,
    h: u32,
    phase_bucket: u32,
}

struct TeamInviteState {
    started: Instant,
    root_width: Cell<Pixels>,
    last_lines: Option<(LinesKey, Arc<RenderImage>)>,
}

/// Animated team-invite illustration showing two connected teammates and a
/// third member dragged into an empty slot to join the team.
#[derive(IntoElement)]
pub struct TeamInvite {
    id: ElementId,
    avatars: [TeamInviteAvatar; 3],
    label: Option<SharedString>,
    width: Option<Pixels>,
    pin: Option<TeamInvitePin>,
}

impl TeamInvite {
    pub fn new(id: impl Into<ElementId>, avatars: [TeamInviteAvatar; 3]) -> Self {
        Self {
            id: id.into(),
            avatars,
            label: None,
            width: None,
            pin: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: TeamInvitePin) -> Self {
        self.pin = Some(pin);
        self
    }

    fn resolved_label(&self) -> SharedString {
        if let Some(label) = &self.label {
            return label.clone();
        }
        let a = self.avatars[0].name.as_deref().unwrap_or("Teammate 1");
        let b = self.avatars[1].name.as_deref().unwrap_or("Teammate 2");
        let c = self.avatars[2].name.as_deref().unwrap_or("Teammate 3");
        format!("{a} and {b} are connected; {c} is dragged into the empty slot and joins the team")
            .into()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_avatar_node(
    avatar: &TeamInviteAvatar,
    cx_u: f32,
    cy_u: f32,
    u: f32,
    scale: f32,
    lift: f32,
    dot_scale: f32,
    look: &Look,
) -> AnyElement {
    let su = u * scale;
    let node_px = NODE_SIZE * su;
    let pad_px = NODE_PAD * su;
    let left_px = cx_u * u - node_px * 0.5;
    let top_px = cy_u * u - node_px * 0.5;
    let shadows = look.node_shadows(su, lift);

    let inner: AnyElement = if let Some(src) = &avatar.src {
        img(src.clone())
            .size_full()
            .rounded_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element()
    } else {
        div()
            .size_full()
            .rounded_full()
            .bg(look.fallback_bg)
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(24.0 * su))
            .font_weight(FontWeight::MEDIUM)
            .text_color(look.fallback_ink)
            .child(avatar.initial())
            .into_any_element()
    };

    let dot = (dot_scale > 0.01).then(|| {
        // Dot is 24u × 24u at right: 1u, bottom: 3u inside 84u node -> center (71u, 69u).
        // Outer halo extends 2u beyond the 12u radius -> total radius 14u * dot_scale.
        let halo_r = 14.0 * dot_scale * su;
        let ring_r = 12.0 * dot_scale * su;
        let core_r = 5.0 * dot_scale * su;
        let center_x = 71.0 * su;
        let center_y = 69.0 * su;
        let dot_halo = look.dot_halo;
        let dot_border = look.dot_border;
        let dot_fill = look.dot_fill;

        div()
            .absolute()
            .left(px(center_x - halo_r))
            .top(px(center_y - halo_r))
            .size(px(halo_r * 2.0))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                        let c = bounds.center();
                        paint_circle(c, px(halo_r), dot_halo, window);
                        paint_circle(c, px(ring_r), dot_border, window);
                        paint_circle(c, px(core_r), dot_fill, window);
                    },
                )
                .size_full(),
            )
    });

    div()
        .absolute()
        .left(px(left_px))
        .top(px(top_px))
        .size(px(node_px))
        .p(px(pad_px))
        .rounded_full()
        .bg(look.node_bg)
        .shadow(shadows)
        .child(
            div()
                .size_full()
                .rounded_full()
                .overflow_hidden()
                .bg(look.fallback_bg)
                .child(inner),
        )
        .when_some(dot, |d, el| d.child(el))
        .into_any_element()
}

impl RenderOnce for TeamInvite {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let dark = look.dark;
        let reduce_motion = cx.reduce_motion();
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let aria_label = self.resolved_label();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                TeamInviteState {
                    started: Instant::now(),
                    root_width: Cell::new(px(0.)),
                    last_lines: None,
                }
            });

        let (root_w, started) = {
            let s = state.read(cx);
            (s.root_width.get().as_f32(), s.started)
        };

        let disp_w = if let Some(w) = self.width {
            w.as_f32().max(1.0)
        } else if root_w > 1.0 {
            root_w
        } else {
            VIEW_W
        };
        let disp_h = disp_w * (VIEW_H / VIEW_W);
        let u = disp_w / VIEW_W;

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

        let frame = sample_timeline(elapsed_ms, reduce_motion);

        let scale = window.scale_factor().clamp(1.0, 2.0);
        let rast_w = ((disp_w * scale).round() as u32).clamp(300, 1200);
        let rast_h = ((rast_w as f32 * (VIEW_H / VIEW_W)).round() as u32).max(200);
        let phase_bucket = if reduce_motion {
            u32::MAX
        } else if frozen.is_some() {
            (elapsed_ms.rem_euclid(style::CYCLE_MS)).round() as u32
        } else {
            ((elapsed_ms.rem_euclid(style::CYCLE_MS) / 33.0).floor() as u32) * 33
        };

        let lines_key = LinesKey {
            dark,
            w: rast_w,
            h: rast_h,
            phase_bucket,
        };
        let (lines_img, stale_img) = state.update(cx, |s, _| {
            if let Some((k, ref img)) = s.last_lines
                && k == lines_key
            {
                return (img.clone(), None);
            }
            let built = render_lines_image(rast_w, rast_h, &look, &frame);
            let old = s
                .last_lines
                .replace((lines_key, built.clone()))
                .map(|(_, im)| im);
            (built, old)
        });
        if let Some(old) = stale_img {
            let _ = window.drop_image(old);
        }

        let node_a = render_avatar_node(
            &self.avatars[0],
            NODE_A_CENTER.0,
            NODE_A_CENTER.1,
            u,
            1.0,
            0.0,
            1.0,
            &look,
        );
        let node_b = render_avatar_node(
            &self.avatars[1],
            NODE_B_CENTER.0,
            NODE_B_CENTER.1,
            u,
            1.0,
            0.0,
            1.0,
            &look,
        );
        let node_c_scale = 1.0 + 0.07 * frame.node_c_lift;
        let node_c = render_avatar_node(
            &self.avatars[2],
            frame.node_c_x,
            frame.node_c_y,
            u,
            node_c_scale,
            frame.node_c_lift,
            frame.node_c_dot_scale,
            &look,
        );

        let cursor_el = (frame.cursor_opacity > 0.01).then(|| {
            let cur_left = (frame.node_c_x + CURSOR_OFFSET_X_U - CURSOR_SHADOW_PAD_U) * u;
            let cur_top = (frame.node_c_y + CURSOR_OFFSET_Y_U - CURSOR_SHADOW_PAD_U) * u;
            let cur_w = (CURSOR_W_U + 2.0 * CURSOR_SHADOW_PAD_U) * u;
            let cur_h = (CURSOR_H_U + 2.0 * CURSOR_SHADOW_PAD_U) * u;
            div()
                .absolute()
                .left(px(cur_left))
                .top(px(cur_top))
                .w(px(cur_w))
                .h(px(cur_h))
                .opacity(frame.cursor_opacity)
                .child(
                    img(cursor_image())
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
        });

        let st_w = state.clone();
        div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(aria_label)
            .test_support()
            .relative()
            .font_family(theme.font_family)
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .h(px(disp_h))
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
            .child(
                img(lines_img)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .child(node_a)
            .child(node_b)
            .child(node_c)
            .when_some(cursor_el, |d, el| d.child(el))
    }
}
