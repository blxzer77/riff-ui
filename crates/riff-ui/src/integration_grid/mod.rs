//! riff-uiux `IntegrationGrid`: 3-row radial-fade integration tile grid around
//! a raised center product mark, supporting 5, 7, or 9 middle-row columns,
//! 22 built-in brand SVG logos, and hover lift on each outer tile.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::{Easing, Transition, transition};
use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Hsla, InteractiveElement as _, IntoElement, ObjectFit,
    ParentElement as _, Pixels, RenderImage, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, img, px,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Fill, Mask, Origin, Style, Transform};

use crate::paint::{Fill as PaintFill, Scale, hex, paint_box, parse_svg_path};
use crate::theme::{RiffTheme, css_shadow};
pub use style::IntegrationGridColumns;
use style::{
    CENTER_MARK_SIZE, CENTER_TILE_RADIUS, CENTER_TILE_SIZE, DEFAULT_LOGO_SPECS, GRID_H, GridLook,
    MID_Y, OUTER_LOGO_HOVER_SCALE, OUTER_LOGO_SIZE, OUTER_TILE_RADIUS, OUTER_TILE_SIZE, STEP,
};

/// Custom center product mark renderer: receives `(size, ink_color)`.
pub type IntegrationMarkRenderer = Arc<dyn Fn(Pixels, Hsla) -> AnyElement + 'static>;

/// One 24×24 SVG brand logo entry in [`IntegrationGrid`].
#[derive(Clone, Debug, PartialEq)]
pub struct IntegrationGridLogo {
    pub name: SharedString,
    pub path: SharedString,
    pub color: Option<Hsla>,
    pub dark_color: Option<Hsla>,
}

impl IntegrationGridLogo {
    pub fn new(name: impl Into<SharedString>, path: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            color: None,
            dark_color: None,
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn dark_color(mut self, color: Hsla) -> Self {
        self.dark_color = Some(color);
        self
    }

    pub(crate) fn resolved_color(&self, dark: bool, ink: Hsla) -> Hsla {
        if dark {
            self.dark_color.or(self.color).unwrap_or(ink)
        } else {
            self.color.unwrap_or(ink)
        }
    }
}

/// Returns the 22 built-in tool logos matching `integration-grid.tsx`.
pub fn default_logos() -> Vec<IntegrationGridLogo> {
    DEFAULT_LOGO_SPECS
        .iter()
        .map(|spec| {
            let mut logo = IntegrationGridLogo::new(spec.name, spec.path);
            if let Some(c) = spec.color {
                logo = logo.color(hex(c));
            }
            if let Some(dc) = spec.dark_color {
                logo = logo.dark_color(hex(dc));
            }
            logo
        })
        .collect()
}

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct IntegrationGridPin {
    pub hovered_tile: Option<usize>,
    pub freeze: Option<Duration>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct TileLayout {
    pub x: f32,
    pub y: f32,
    pub dist: f32,
    pub is_center: bool,
    pub logo_slot: Option<usize>,
}

pub(crate) fn compute_tiles(columns: IntegrationGridColumns) -> Vec<TileLayout> {
    let cols = columns.count();
    let grid_w = columns.grid_width();
    let mid_x = grid_w * 0.5;
    let row_counts = [cols - 2, cols, cols - 2];
    let mut out = Vec::with_capacity(columns.outer_slots() + 1);
    let mut slot = 0usize;

    for (row, &count) in row_counts.iter().enumerate() {
        let y = MID_Y + (row as f32 - 1.0) * STEP;
        for i in 0..count {
            let x = mid_x + (i as f32 - (count as f32 - 1.0) * 0.5) * STEP;
            let dist = ((x - mid_x) / STEP).hypot((y - MID_Y) / STEP);
            let is_center = row == 1 && i == count / 2;
            let logo_slot = if is_center {
                None
            } else {
                let s = slot;
                slot += 1;
                Some(s)
            };
            out.push(TileLayout {
                x,
                y,
                dist,
                is_center,
                logo_slot,
            });
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct LogoCacheKey {
    path_hash: u64,
    color_rgba: u32,
    size_px: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct MarkCacheKey {
    dark: bool,
    size_px: u32,
}

struct GridState {
    hovered_tile: Option<usize>,
    root_width: Cell<Pixels>,
    logo_cache: HashMap<LogoCacheKey, Arc<RenderImage>>,
    mark_cache: HashMap<MarkCacheKey, Arc<RenderImage>>,
}

/// 3-row radial-fade integration tile grid around a central product mark.
#[derive(IntoElement)]
pub struct IntegrationGrid {
    id: ElementId,
    logos: Vec<IntegrationGridLogo>,
    mark: Option<IntegrationMarkRenderer>,
    columns: IntegrationGridColumns,
    label: Option<SharedString>,
    width: Option<Pixels>,
    pin: Option<IntegrationGridPin>,
}

impl IntegrationGrid {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            logos: default_logos(),
            mark: None,
            columns: IntegrationGridColumns::default(),
            label: None,
            width: None,
            pin: None,
        }
    }

    pub fn logos(mut self, logos: impl IntoIterator<Item = IntegrationGridLogo>) -> Self {
        self.logos = logos.into_iter().collect();
        self
    }

    pub fn mark(mut self, renderer: impl Fn(Pixels, Hsla) -> AnyElement + 'static) -> Self {
        self.mark = Some(Arc::new(renderer));
        self
    }

    pub fn columns(mut self, columns: IntegrationGridColumns) -> Self {
        self.columns = columns;
        self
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
    pub fn pin(mut self, pin: IntegrationGridPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn color_key(c: Hsla) -> u32 {
    let r = c.to_rgb();
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (b(r.r) << 24) | (b(r.g) << 16) | (b(r.b) << 8) | b(r.a)
}

fn hash_str(s: &str) -> u64 {
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

pub(crate) fn rasterize_logo(path: &str, color: Hsla, size_px: u32) -> Option<Arc<RenderImage>> {
    let sz = size_px.max(8);
    let n = (sz as usize) * (sz as usize);
    let s = sz as f32 / 24.0;
    let mut alpha = vec![0u8; n];
    let cmds = parse_svg_path(path);
    Mask::new(cmds.as_slice())
        .size(sz, sz)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(s, s)))
        .style(Style::Fill(Fill::NonZero))
        .render_into(&mut alpha, None);

    let rgba = color.to_rgb();
    let cr = (rgba.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let cg = (rgba.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let cb = (rgba.b.clamp(0.0, 1.0) * 255.0).round() as u8;

    let mut bgra = vec![0u8; n * 4];
    for (i, &a) in alpha.iter().enumerate() {
        if a == 0 {
            continue;
        }
        let out_a = ((f32::from(a) * rgba.a).round().clamp(0.0, 255.0)) as u8;
        if out_a == 0 {
            continue;
        }
        let idx = i * 4;
        bgra[idx] = cb;
        bgra[idx + 1] = cg;
        bgra[idx + 2] = cr;
        bgra[idx + 3] = out_a;
    }

    let img = RgbaImage::from_raw(sz, sz, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

fn rotated_petal_path(deg: f32) -> String {
    let rad = deg.to_radians();
    let (s, c) = rad.sin_cos();
    let rot = |x: f32, y: f32| -> (f32, f32) {
        let dx = x - 24.0;
        let dy = y - 24.0;
        (24.0 + dx * c - dy * s, 24.0 + dx * s + dy * c)
    };
    let (p0x, p0y) = rot(24.0, 24.0);
    let (c1x, c1y) = rot(17.6, 19.6);
    let (c2x, c2y) = rot(16.4, 9.4);
    let (p1x, p1y) = rot(24.0, 3.5);
    let (c3x, c3y) = rot(31.6, 9.4);
    let (c4x, c4y) = rot(30.4, 19.6);
    format!(
        "M{p0x:.3} {p0y:.3}C{c1x:.3} {c1y:.3} {c2x:.3} {c2y:.3} {p1x:.3} {p1y:.3}\
         C{c3x:.3} {c3y:.3} {c4x:.3} {c4y:.3} {p0x:.3} {p0y:.3}Z"
    )
}

#[inline]
fn over_pm(dst: &mut [f32; 4], src_rgb: [f32; 3], src_a: f32) {
    if src_a <= 0.0 {
        return;
    }
    let inv = 1.0 - src_a;
    dst[0] = src_rgb[0] * src_a + dst[0] * inv;
    dst[1] = src_rgb[1] * src_a + dst[1] * inv;
    dst[2] = src_rgb[2] * src_a + dst[2] * inv;
    dst[3] = src_a + dst[3] * inv;
}

fn rasterize_petals_union(angles: &[f32], size_px: u32) -> Vec<u8> {
    let sz = size_px as usize;
    let n = sz * sz;
    let s = size_px as f32 / 48.0;
    let mut acc = vec![0u8; n];
    let mut tmp = vec![0u8; n];
    for &deg in angles {
        let d = rotated_petal_path(deg);
        tmp.fill(0);
        Mask::new(d.as_str())
            .size(size_px, size_px)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(s, s)))
            .style(Style::Fill(Fill::NonZero))
            .render_into(&mut tmp, None);
        for (a, &b) in acc.iter_mut().zip(tmp.iter()) {
            if b > 0 {
                let af = u32::from(*a);
                let bf = u32::from(b);
                *a = (af + bf - (af * bf) / 255).min(255) as u8;
            }
        }
    }
    acc
}

pub(crate) fn rasterize_product_mark(
    ink: Hsla,
    center_bg: Hsla,
    size_px: u32,
) -> Option<Arc<RenderImage>> {
    let sz = size_px.max(16);
    let n = (sz as usize) * (sz as usize);
    let s = sz as f32 / 48.0;
    let mut pm = vec![[0.0f32; 4]; n];

    let ink_c = ink.to_rgb();
    let ink_rgb = [ink_c.r, ink_c.g, ink_c.b];
    let bg_c = center_bg.to_rgb();
    let bg_rgb = [bg_c.r, bg_c.g, bg_c.b];

    // 4 soft diagonal petals at 45, 135, 225, 315 deg (opacity 0.32)
    let back_a = rasterize_petals_union(&[45.0, 135.0, 225.0, 315.0], sz);
    for (dst, &a) in pm.iter_mut().zip(back_a.iter()) {
        if a > 0 {
            over_pm(dst, ink_rgb, (f32::from(a) / 255.0) * 0.32 * ink_c.a);
        }
    }

    // 4 primary cardinal petals at 0, 90, 180, 270 deg (opacity 1.0)
    let front_a = rasterize_petals_union(&[0.0, 90.0, 180.0, 270.0], sz);
    for (dst, &a) in pm.iter_mut().zip(front_a.iter()) {
        if a > 0 {
            over_pm(dst, ink_rgb, (f32::from(a) / 255.0) * ink_c.a);
        }
    }

    // Center core dot (24, 24, r=3.4) in center tile background color
    let szi = sz as usize;
    for y in 0..szi {
        let vy = (y as f32 + 0.5) / s;
        let row = y * szi;
        for x in 0..szi {
            let vx = (x as f32 + 0.5) / s;
            let dist = (vx - 24.0).hypot(vy - 24.0) - 3.4;
            let cov = (0.5 - dist * s).clamp(0.0, 1.0);
            if cov > 0.0 {
                over_pm(&mut pm[row + x], bg_rgb, cov * bg_c.a);
            }
        }
    }

    let mut bgra = vec![0u8; n * 4];
    for (i, &[r, g, b, a]) in pm.iter().enumerate() {
        if a <= 1e-4 {
            continue;
        }
        let inv = 1.0 / a;
        let idx = i * 4;
        bgra[idx] = ((b * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 1] = ((g * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 2] = ((r * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
        bgra[idx + 3] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
    }

    let img = RgbaImage::from_raw(sz, sz, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_HOVERED: Cell<Option<usize>> = const { Cell::new(None) };
}

impl RenderOnce for IntegrationGrid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = GridLook::resolve(theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.as_ref().and_then(|p| p.freeze).is_some();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                GridState {
                    hovered_tile: None,
                    root_width: Cell::new(px(0.)),
                    logo_cache: HashMap::new(),
                    mark_cache: HashMap::new(),
                }
            });

        let (hovered_tile, measured_w) = {
            let s = state.read(cx);
            let hov = self
                .pin
                .as_ref()
                .and_then(|p| p.hovered_tile)
                .or(s.hovered_tile);
            (hov, s.root_width.get().as_f32())
        };

        #[cfg(test)]
        LAST_HOVERED.set(hovered_tile);

        let grid_w = self.columns.grid_width();
        let disp_w = self.width.map(|w| w.as_f32()).unwrap_or_else(|| {
            if measured_w > 1.0 {
                measured_w
            } else {
                grid_w * 0.5
            }
        });
        let u = disp_w / grid_w;
        let disp_h = GRID_H * u;
        let sf = window.scale_factor().clamp(1.0, 2.0);

        let tiles = compute_tiles(self.columns);
        let outer_slots = self.columns.outer_slots();

        let aria_label = self.label.unwrap_or_else(|| {
            let names: Vec<&str> = self
                .logos
                .iter()
                .take(outer_slots)
                .map(|l| l.name.as_ref())
                .collect();
            SharedString::from(format!("Integrates with {}", names.join(", ")))
        });

        let logo_rast_px =
            ((OUTER_LOGO_SIZE * OUTER_LOGO_HOVER_SCALE * u * sf).ceil() as u32).clamp(24, 256);
        let mark_rast_px = ((CENTER_MARK_SIZE * u * sf).ceil() as u32).clamp(32, 256);

        let mut outer_elements: Vec<AnyElement> = Vec::with_capacity(outer_slots);
        let mut center_tile: Option<TileLayout> = None;

        for tile in tiles {
            if tile.is_center {
                center_tile = Some(tile);
                continue;
            }
            let Some(slot) = tile.logo_slot else {
                continue;
            };
            let logo = if self.logos.is_empty() {
                None
            } else {
                Some(&self.logos[slot % self.logos.len()])
            };
            let is_hov = hovered_tile == Some(slot);
            let hover_t = if frozen || reduce_motion {
                if is_hov { 1.0 } else { 0.0 }
            } else {
                transition(
                    (self.id.clone(), format!("ig-hov-{slot}")),
                    if is_hov { 1.0 } else { 0.0 },
                    Transition::new(Duration::from_millis(160)).easing(Easing::Ease),
                    window,
                    cx,
                )
            };

            let fill = look.outer_fill(tile.dist, hover_t);
            let border = look.outer_border(tile.dist);
            let shadow = css_shadow(12.0 * u, 14.0 * u, -10.0 * u, look.outer_shadow(tile.dist));
            let radius = px(OUTER_TILE_RADIUS * u);
            let border_w = px(1.0 * u);
            let tile_s = OUTER_TILE_SIZE * u;
            let left = (tile.x - OUTER_TILE_SIZE * 0.5) * u;
            let top = (tile.y - OUTER_TILE_SIZE * 0.5) * u;
            let logo_px = OUTER_LOGO_SIZE * u * (1.0 + (OUTER_LOGO_HOVER_SCALE - 1.0) * hover_t);

            let logo_img = logo.and_then(|l| {
                let col = l.resolved_color(look.dark, look.ink);
                let key = LogoCacheKey {
                    path_hash: hash_str(l.path.as_ref()),
                    color_rgba: color_key(col),
                    size_px: logo_rast_px,
                };
                state.update(cx, |s, _| {
                    if let Some(im) = s.logo_cache.get(&key) {
                        return Some(im.clone());
                    }
                    if s.logo_cache.len() > 128 {
                        s.logo_cache.clear();
                    }
                    let built = rasterize_logo(l.path.as_ref(), col, logo_rast_px)?;
                    s.logo_cache.insert(key, built.clone());
                    Some(built)
                })
            });

            let bg_canvas = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    paint_box(
                        bounds,
                        radius,
                        border_w,
                        PaintFill::Solid(fill),
                        border,
                        std::slice::from_ref(&shadow),
                        Scale {
                            center: bounds.center(),
                            factor: 1.0,
                        },
                        fill.a < 0.999,
                        window,
                    );
                },
            )
            .absolute()
            .inset_0()
            .size_full();

            let st_hov = state.clone();
            let tile_label = logo
                .map(|l| l.name.clone())
                .unwrap_or_else(|| SharedString::from(format!("Integration {slot}")));

            let mut tile_div = div()
                .id(ElementId::from((self.id.clone(), format!("tile-{slot}"))))
                .aria_label(tile_label)
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(tile_s))
                .h(px(tile_s))
                .flex()
                .items_center()
                .justify_center()
                .on_hover(move |over, _, cx| {
                    st_hov.update(cx, |s, cx| {
                        if *over {
                            if s.hovered_tile != Some(slot) {
                                s.hovered_tile = Some(slot);
                                cx.notify();
                            }
                        } else if s.hovered_tile == Some(slot) {
                            s.hovered_tile = None;
                            cx.notify();
                        }
                    });
                })
                .child(bg_canvas);

            if let Some(im) = logo_img {
                tile_div = tile_div.child(
                    img(im)
                        .w(px(logo_px))
                        .h(px(logo_px))
                        .object_fit(ObjectFit::Contain),
                );
            }

            outer_elements.push(tile_div.test_support().into_any_element());
        }

        let center_el = center_tile.map(|tile| {
            let radius = px(CENTER_TILE_RADIUS * u);
            let border_w = px(1.0 * u);
            let shadow = css_shadow(16.0 * u, 18.0 * u, -12.0 * u, look.center_shadow);
            let tile_s = CENTER_TILE_SIZE * u;
            let left = (tile.x - CENTER_TILE_SIZE * 0.5) * u;
            let top = (tile.y - CENTER_TILE_SIZE * 0.5) * u;
            let mark_px = px(CENTER_MARK_SIZE * u);

            let bg_canvas = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    paint_box(
                        bounds,
                        radius,
                        border_w,
                        PaintFill::Solid(look.center_bg),
                        look.center_border,
                        std::slice::from_ref(&shadow),
                        Scale {
                            center: bounds.center(),
                            factor: 1.0,
                        },
                        false,
                        window,
                    );
                },
            )
            .absolute()
            .inset_0()
            .size_full();

            let mark_el: Option<AnyElement> = if let Some(custom) = &self.mark {
                Some(custom(mark_px, look.ink))
            } else {
                let mk = MarkCacheKey {
                    dark: look.dark,
                    size_px: mark_rast_px,
                };
                let mark_im = state.update(cx, |s, _| {
                    if let Some(im) = s.mark_cache.get(&mk) {
                        return Some(im.clone());
                    }
                    if s.mark_cache.len() > 16 {
                        s.mark_cache.clear();
                    }
                    let built = rasterize_product_mark(look.ink, look.center_bg, mark_rast_px)?;
                    s.mark_cache.insert(mk, built.clone());
                    Some(built)
                });
                mark_im.map(|im| {
                    img(im)
                        .w(mark_px)
                        .h(mark_px)
                        .object_fit(ObjectFit::Contain)
                        .into_any_element()
                })
            };

            let mut cdiv = div()
                .id(ElementId::from((self.id.clone(), "center")))
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(tile_s))
                .h(px(tile_s))
                .flex()
                .items_center()
                .justify_center()
                .child(bg_canvas);
            if let Some(m) = mark_el {
                cdiv = cdiv.child(m);
            }
            cdiv.into_any_element()
        });

        let st_measure = state.clone();
        let st_notify = state.clone();
        let explicit_w = self.width;

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(aria_label)
            .relative()
            .h(px(disp_h));

        root = if let Some(w) = explicit_w {
            root.w(w)
        } else {
            root.w_full()
        };

        root = root
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, window, cx| {
                        let w = bounds.size.width;
                        let s = st_measure.read(cx);
                        if explicit_w.is_none() && (s.root_width.get() - w).abs() > px(1.) {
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
            .children(outer_elements);

        if let Some(center) = center_el {
            root = root.child(center);
        }

        root.test_support()
    }
}
