//! riff-uiux `LogoCluster`: square illustration with the riff-uiux mark on a
//! raised center disc surrounded by seven orbiting company logo bubbles that
//! counter-rotate to stay upright and lift (`scale: 1.12`) on hover.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, img, prelude::FluentBuilder as _, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{drop_shadows, hex, paint_circle, parse_svg_path};
use crate::theme::RiffTheme;
pub use style::ClusterBrand;
use style::{
    BASE_SIZE, BUBBLE_ICON_RATIO, CENTER_DIAMETER, CENTER_MARK_RATIO, CENTER_MARK_VB,
    DEFAULT_LABEL, FIGMA_PATH, GITHUB_PATH, GOOGLE_CALENDAR_PATH, HOVER_SCALE, LINEAR_PATHS, Look,
    MAX_WIDTH, NOTION_PATH, RIFF_MARK_PATH, SLOTS, SPOTIFY_PATH, STRIPE_PATH, bubble_entrance,
    center_entrance, orbit_angle_rad, orbit_position,
};

/// Deterministic pin overrides for stories and visual tests.
#[derive(Clone, Debug, Default)]
pub struct LogoClusterPin {
    pub freeze: Option<Duration>,
    pub hovered: Option<usize>,
    pub reduced_motion: Option<bool>,
}

/// Square logo cluster card illustration with an orbiting ring of seven brand
/// bubbles around the riff-uiux mark.
#[derive(IntoElement)]
pub struct LogoCluster {
    id: ElementId,
    label: Option<SharedString>,
    width: Option<Pixels>,
    reduced_motion: bool,
    pin: Option<LogoClusterPin>,
}

impl LogoCluster {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            width: None,
            reduced_motion: false,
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

    pub fn reduced_motion(mut self, reduced: bool) -> Self {
        self.reduced_motion = reduced;
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: LogoClusterPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct IconCacheKey {
    brand: Option<ClusterBrand>,
    w: u32,
    h: u32,
    dark: bool,
}

struct ClusterState {
    started: Instant,
    hovered: Option<usize>,
    root_width: Cell<Pixels>,
    icons: HashMap<IconCacheKey, Arc<RenderImage>>,
}

fn icon_spec(brand: Option<ClusterBrand>) -> (&'static [&'static str], Fill, (f32, f32, f32, f32)) {
    const RIFF: [&str; 1] = [RIFF_MARK_PATH];
    const NOTION: [&str; 1] = [NOTION_PATH];
    const SPOTIFY: [&str; 1] = [SPOTIFY_PATH];
    const STRIPE: [&str; 1] = [STRIPE_PATH];
    const GCAL: [&str; 1] = [GOOGLE_CALENDAR_PATH];
    const GITHUB: [&str; 1] = [GITHUB_PATH];
    const FIGMA: [&str; 1] = [FIGMA_PATH];

    match brand {
        None => (&RIFF, Fill::NonZero, CENTER_MARK_VB),
        Some(ClusterBrand::Notion) => (&NOTION, Fill::EvenOdd, (0.0, 0.0, 70.808, 74.12)),
        Some(ClusterBrand::Spotify) => (&SPOTIFY, Fill::NonZero, (0.0, 0.0, 24.0, 24.0)),
        Some(ClusterBrand::Stripe) => (&STRIPE, Fill::NonZero, (0.0, 0.0, 24.0, 24.0)),
        Some(ClusterBrand::GoogleCalendar) => (&GCAL, Fill::NonZero, (0.0, 0.0, 24.0, 24.0)),
        Some(ClusterBrand::Linear) => (&LINEAR_PATHS, Fill::NonZero, (0.0, 0.0, 100.0, 100.0)),
        Some(ClusterBrand::GitHub) => (&GITHUB, Fill::NonZero, (0.0, 0.0, 24.0, 24.0)),
        Some(ClusterBrand::Figma) => (&FIGMA, Fill::NonZero, (0.0, 0.0, 24.0, 24.0)),
    }
}

pub(crate) fn rasterize_brand_alpha(brand: Option<ClusterBrand>, out_size: (u32, u32)) -> Vec<u8> {
    let (paths, fill, (vb_x, vb_y, vb_w, vb_h)) = icon_spec(brand);
    let (w, h) = out_size;
    let n = (w as usize) * (h as usize);
    let s = (w as f32 / vb_w).min(h as f32 / vb_h);
    let ox = (w as f32 - vb_w * s) * 0.5 - vb_x * s;
    let oy = (h as f32 - vb_h * s) * 0.5 - vb_y * s;
    let xform = Transform::scale(s, s).then(&Transform::translation(ox, oy));

    let mut acc = vec![0u8; n];
    let mut tmp = vec![0u8; n];
    for &d in paths {
        tmp.fill(0);
        let cmds = parse_svg_path(d);
        Mask::new(cmds.as_slice())
            .size(w, h)
            .origin(Origin::TopLeft)
            .transform(Some(xform))
            .style(Style::Fill(fill))
            .render_into(&mut tmp, None);
        for (a, &b) in acc.iter_mut().zip(tmp.iter()) {
            if b > 0 {
                if *a == 0 {
                    *a = b;
                } else {
                    let af = u32::from(*a);
                    let bf = u32::from(b);
                    *a = (af + bf - (af * bf) / 255).min(255) as u8;
                }
            }
        }
    }
    acc
}

fn rasterize_icon_image(
    brand: Option<ClusterBrand>,
    out_size: (u32, u32),
    color: Hsla,
) -> Option<Arc<RenderImage>> {
    let (w, h) = out_size;
    let alpha = rasterize_brand_alpha(brand, out_size);
    let rgb = color.to_rgb();
    let r = (rgb.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (rgb.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (rgb.b * 255.0).round().clamp(0.0, 255.0) as u8;

    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    for (i, &cov) in alpha.iter().enumerate() {
        if cov == 0 {
            continue;
        }
        let a = ((f32::from(cov) * rgb.a).round().clamp(0.0, 255.0)) as u8;
        let idx = i * 4;
        bgra[idx] = b;
        bgra[idx + 1] = g;
        bgra[idx + 2] = r;
        bgra[idx + 3] = a;
    }

    let img = RgbaImage::from_raw(w, h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

impl RenderOnce for LogoCluster {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let dark = theme.mode.is_dark();
        let look = Look::resolve(theme);
        let pin = self.pin.clone();
        let frozen = pin.as_ref().and_then(|p| p.freeze);
        let reduced = pin
            .as_ref()
            .and_then(|p| p.reduced_motion)
            .unwrap_or(self.reduced_motion);

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                ClusterState {
                    started: Instant::now(),
                    hovered: None,
                    root_width: Cell::new(px(0.)),
                    icons: HashMap::new(),
                }
            });

        let (root_w, hovered, started) = {
            let s = state.read(cx);
            (
                s.root_width.get().as_f32(),
                pin.as_ref().and_then(|p| p.hovered).or(s.hovered),
                s.started,
            )
        };

        let raw_w = if let Some(w) = self.width {
            w.as_f32()
        } else if root_w > 1.0 {
            root_w
        } else {
            BASE_SIZE
        };
        let disp_size = raw_w.clamp(1.0, MAX_WIDTH);
        let u = disp_size / BASE_SIZE;
        let center_xy = 160.0 * u;

        let phase_secs = match frozen {
            Some(d) => d.as_secs_f32(),
            None => started.elapsed().as_secs_f32(),
        };

        if frozen.is_none() && !reduced {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let angle = orbit_angle_rad(phase_secs, reduced, frozen.is_some());
        let dpi = window.scale_factor().clamp(1.0, 2.0);

        let aria_label = self
            .label
            .unwrap_or_else(|| SharedString::from(DEFAULT_LABEL));

        let st_w = state.clone();
        let st_notify = state.clone();
        let fixed_width = self.width;

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(aria_label)
            .test_support()
            .relative()
            .when_some(fixed_width, |d, w| d.w(w.min(px(MAX_WIDTH))))
            .when(fixed_width.is_none(), |d| d.w_full().max_w(px(MAX_WIDTH)))
            .h(px(disp_size))
            .when(fixed_width.is_none(), |d| {
                d.child(
                    canvas(
                        move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                            let w = bounds.size.width;
                            let s = st_w.read(cx);
                            if w > px(1.) && (s.root_width.get() - w).abs() > px(1.) {
                                s.root_width.set(w);
                                let st = st_notify.clone();
                                window.on_next_frame(move |_, cx| {
                                    st.update(cx, |_, cx| cx.notify());
                                });
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
            });

        // 1. Seven surrounding company bubbles (behind center disc)
        for (idx, slot) in SLOTS.iter().enumerate() {
            let is_hov = hovered == Some(idx);
            let (pos_f, ent_scale, ent_op) =
                bubble_entrance(phase_secs, idx, reduced, frozen.is_some());
            let (ox, oy) = orbit_position(slot.dx, slot.dy, angle);
            let cx_px = center_xy + ox * pos_f * u;
            let cy_px = center_xy + oy * pos_f * u;
            let hover_mult = if is_hov { HOVER_SCALE } else { 1.0 };
            let d_cur = slot.diameter * u * hover_mult * ent_scale;
            let icon_sz = d_cur * BUBBLE_ICON_RATIO;

            let rast_px = ((icon_sz * dpi).round() as u32).clamp(20, 192);
            let icon_color = slot.brand_color.map(hex).unwrap_or(look.ink);
            let key = IconCacheKey {
                brand: Some(slot.brand),
                w: rast_px,
                h: rast_px,
                dark,
            };
            let icon_im = state.update(cx, |s, _| {
                if let Some(im) = s.icons.get(&key) {
                    return Some(im.clone());
                }
                let built = rasterize_icon_image(Some(slot.brand), (rast_px, rast_px), icon_color);
                if let Some(ref im) = built {
                    s.icons.insert(key, im.clone());
                }
                built
            });

            let bg = look.bubble_bg;
            let shadows = if is_hov {
                look.hover_shadows.clone()
            } else {
                look.base_shadows.clone()
            };
            let st_hov = state.clone();

            let bubble = div()
                .id(ElementId::from((self.id.clone(), format!("bubble-{idx}"))))
                .aria_label(SharedString::from(slot.name))
                .test_support()
                .absolute()
                .left(px(cx_px - d_cur * 0.5))
                .top(px(cy_px - d_cur * 0.5))
                .w(px(d_cur))
                .h(px(d_cur))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .opacity(ent_op)
                .on_hover(move |h, _, cx| {
                    st_hov.update(cx, |s, cx| {
                        let next = if *h {
                            Some(idx)
                        } else if s.hovered == Some(idx) {
                            None
                        } else {
                            s.hovered
                        };
                        if s.hovered != next {
                            s.hovered = next;
                            cx.notify();
                        }
                    });
                })
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                            let r = bounds.size.width * 0.5;
                            drop_shadows(bounds, r, &shadows, window);
                            paint_circle(bounds.center(), r, bg, window);
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .when_some(icon_im, |d, im| {
                    d.child(
                        img(im)
                            .w(px(icon_sz))
                            .h(px(icon_sz))
                            .object_fit(ObjectFit::Contain),
                    )
                });

            root = root.child(bubble);
        }

        // 2. Center disc (z-index 1: always above the orbiting bubbles)
        {
            let (mid_scale, mid_op) = center_entrance(phase_secs, reduced, frozen.is_some());
            let mid_d = CENTER_DIAMETER * u * mid_scale;
            let mark_w = mid_d * CENTER_MARK_RATIO;
            let mark_h = mark_w * (CENTER_MARK_VB.3 / CENTER_MARK_VB.2);

            let rw = ((mark_w * dpi).round() as u32).clamp(32, 220);
            let rh = ((mark_h * dpi).round() as u32).clamp(24, 180);
            let key = IconCacheKey {
                brand: None,
                w: rw,
                h: rh,
                dark,
            };
            let center_im = state.update(cx, |s, _| {
                if let Some(im) = s.icons.get(&key) {
                    return Some(im.clone());
                }
                let built = rasterize_icon_image(None, (rw, rh), look.ink);
                if let Some(ref im) = built {
                    s.icons.insert(key, im.clone());
                }
                built
            });

            let bg = look.center_bg;
            let shadows = look.base_shadows.clone();

            let center = div()
                .absolute()
                .left(px(center_xy - mid_d * 0.5))
                .top(px(center_xy - mid_d * 0.5))
                .w(px(mid_d))
                .h(px(mid_d))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .opacity(mid_op)
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds: Bounds<Pixels>, _, window: &mut Window, _| {
                            let r = bounds.size.width * 0.5;
                            drop_shadows(bounds, r, &shadows, window);
                            paint_circle(bounds.center(), r, bg, window);
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .when_some(center_im, |d, im| {
                    d.child(
                        img(im)
                            .w(px(mark_w))
                            .h(px(mark_h))
                            .object_fit(ObjectFit::Contain),
                    )
                });

            root = root.child(center);
        }

        root
    }
}
