//! riff-uiux `LayerStack`: isometric stacked architecture layers paired with
//! an interactive vertical tablist menu, glowing accent active face with an
//! isometric stroke icon, ArrowUp/ArrowDown keyboard navigation, and optional
//! auto-advancing cycle that pauses on hover/focus and stops after interaction.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::{Transition, transition};
use gpui_kit::{
    App, BorderStyle, Bounds, Corners, CursorStyle, Edges, ElementId, FocusHandle, FontWeight,
    Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, ObjectFit, ParentElement as _,
    Pixels, RenderImage, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, StyledImage as _, Task, TestSupportExt as _, Window, accesskit, canvas, div, img,
    px, quad,
};
use image::{Frame, RgbaImage};
use smallvec::SmallVec;
use swash::zeno::{Cap, Fill, Join, Mask, Origin, Stroke, Style, Transform};

use crate::map_render::gaussian_blur_alpha;
use crate::theme::{RiffTheme, css_shadow};
pub use style::LayerStackIcon;
use style::{
    ABOVE, CX, DEFAULT_INTERVAL_MS, GAP, MENU_LEFT, MENU_PAD, MENU_RADIUS, MENU_W, PILL_RADIUS,
    RADIUS, ROW_H, SIZE, STACK_VIEW_W, STEP, StackLook, THICK, TOP, VIEW_H, VIEW_W,
};

pub type LayerChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

/// One layer item in [`LayerStack`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerStackItem {
    pub title: SharedString,
    pub hint: SharedString,
    pub icon: LayerStackIcon,
}

impl LayerStackItem {
    pub fn new(
        title: impl Into<SharedString>,
        hint: impl Into<SharedString>,
        icon: LayerStackIcon,
    ) -> Self {
        Self {
            title: title.into(),
            hint: hint.into(),
            icon,
        }
    }
}

/// Returns the 5 default layers matching `layer-stack.tsx`.
pub fn default_items() -> Vec<LayerStackItem> {
    vec![
        LayerStackItem::new("Triggered by events", "Webhooks", LayerStackIcon::Bolt),
        LayerStackItem::new("Grounded in your data", "Context", LayerStackIcon::Database),
        LayerStackItem::new("Connected to your apps", "APIs", LayerStackIcon::Plug),
        LayerStackItem::new("Works with any model", "Routing", LayerStackIcon::Spark),
        LayerStackItem::new("Traced at every step", "Logs", LayerStackIcon::Pulse),
    ]
}

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Debug, Default)]
pub struct LayerStackPin {
    pub freeze: Option<Duration>,
    pub active_index: Option<usize>,
}

/// Evaluates the SVG Y origin of layer `i` given `active` index and `count`.
pub(crate) fn layer_y(i: usize, active: usize, count: usize) -> f32 {
    let last = count.saturating_sub(1);
    let shift = if i < active {
        GAP + ABOVE
    } else if i == active && active < last {
        GAP
    } else {
        0.0
    };
    TOP + i as f32 * STEP - shift
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct StackCacheKey {
    active: usize,
    count: usize,
    icon: LayerStackIcon,
    dark: bool,
    w: u32,
    h: u32,
}

struct LayerStackState {
    active: usize,
    hovered: bool,
    focused_any: bool,
    stopped: bool,
    root_width: Cell<Pixels>,
    focus_handles: Vec<FocusHandle>,
    stack_cache: HashMap<StackCacheKey, Arc<RenderImage>>,
    _auto_task: Option<Task<()>>,
}

/// Isometric stacked layers paired with a vertical tablist selector.
#[derive(IntoElement)]
pub struct LayerStack {
    id: ElementId,
    items: Vec<LayerStackItem>,
    default_index: usize,
    interval_ms: u64,
    label: SharedString,
    width: Option<Pixels>,
    on_change: Option<LayerChangeHandler>,
    pin: Option<LayerStackPin>,
}

impl LayerStack {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: default_items(),
            default_index: 0,
            interval_ms: DEFAULT_INTERVAL_MS,
            label: "Interactive layer stack".into(),
            width: None,
            on_change: None,
            pin: None,
        }
    }

    pub fn items(mut self, items: impl IntoIterator<Item = LayerStackItem>) -> Self {
        self.items = items.into_iter().take(5).collect();
        self
    }

    pub fn default_index(mut self, index: usize) -> Self {
        self.default_index = index;
        self
    }

    pub fn interval_ms(mut self, ms: u64) -> Self {
        self.interval_ms = ms;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_change(mut self, f: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: LayerStackPin) -> Self {
        self.pin = Some(pin);
        self
    }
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

#[inline]
fn hsla_rgba(c: Hsla) -> ([f32; 3], f32) {
    let r = c.to_rgb();
    ([r.r, r.g, r.b], r.a)
}

/// Builds an isometric rounded-rectangle SVG path matching
/// `translate(cx, y_top) matrix(1, 0.5, -1, 0.5, 0, 0)` on `rect(0, 0, 104, 104, rx=9)`.
fn iso_rounded_rect_path(cx: f32, y_top: f32) -> String {
    let iso = |x: f32, y: f32| -> (f32, f32) { (cx + x - y, y_top + 0.5 * (x + y)) };
    let s = SIZE;
    let r = RADIUS;
    let k = 0.552_284_8 * r;

    let pts = [
        iso(r, 0.0),
        iso(s - r, 0.0),
        iso(s - r + k, 0.0),
        iso(s, r - k),
        iso(s, r),
        iso(s, s - r),
        iso(s, s - r + k),
        iso(s - r + k, s),
        iso(s - r, s),
        iso(r, s),
        iso(r - k, s),
        iso(0.0, s - r + k),
        iso(0.0, s - r),
        iso(0.0, r),
        iso(0.0, r - k),
        iso(r - k, 0.0),
        iso(r, 0.0),
    ];

    format!(
        "M{:.3} {:.3}L{:.3} {:.3}\
         C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}\
         L{:.3} {:.3}\
         C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}\
         L{:.3} {:.3}\
         C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}\
         L{:.3} {:.3}\
         C{:.3} {:.3} {:.3} {:.3} {:.3} {:.3}Z",
        pts[0].0,
        pts[0].1,
        pts[1].0,
        pts[1].1,
        pts[2].0,
        pts[2].1,
        pts[3].0,
        pts[3].1,
        pts[4].0,
        pts[4].1,
        pts[5].0,
        pts[5].1,
        pts[6].0,
        pts[6].1,
        pts[7].0,
        pts[7].1,
        pts[8].0,
        pts[8].1,
        pts[9].0,
        pts[9].1,
        pts[10].0,
        pts[10].1,
        pts[11].0,
        pts[11].1,
        pts[12].0,
        pts[12].1,
        pts[13].0,
        pts[13].1,
        pts[14].0,
        pts[14].1,
        pts[15].0,
        pts[15].1,
        pts[16].0,
        pts[16].1,
    )
}

fn rasterize_mask(path: &str, style: Style<'_>, scale: f32, w: u32, h: u32) -> Vec<u8> {
    let mut alpha = vec![0u8; (w as usize) * (h as usize)];
    Mask::new(path)
        .size(w, h)
        .origin(Origin::TopLeft)
        .transform(Some(Transform::scale(scale, scale)))
        .style(style)
        .render_into(&mut alpha, None);
    alpha
}

fn composite_alpha(pm: &mut [[f32; 4]], alpha: &[u8], color: Hsla) {
    let (rgb, ca) = hsla_rgba(color);
    for (dst, &a) in pm.iter_mut().zip(alpha.iter()) {
        if a > 0 {
            over_pm(dst, rgb, (f32::from(a) / 255.0) * ca);
        }
    }
}

fn rasterize_icon_24(icon: LayerStackIcon) -> (u32, Vec<u8>) {
    let sz: u32 = 192;
    let s = sz as f32 / 24.0;
    let n = (sz as usize) * (sz as usize);
    let mut acc = vec![0u8; n];
    let mut tmp = vec![0u8; n];
    let mut st = Stroke::new(1.5);
    st.cap(Cap::Round).join(Join::Round);

    for &d in icon.paths() {
        tmp.fill(0);
        Mask::new(d)
            .size(sz, sz)
            .origin(Origin::TopLeft)
            .transform(Some(Transform::scale(s, s)))
            .style(Style::Stroke(st))
            .render_into(&mut tmp, None);
        for (a, &b) in acc.iter_mut().zip(tmp.iter()) {
            if b > 0 {
                let af = u32::from(*a);
                let bf = u32::from(b);
                *a = (af + bf - (af * bf) / 255).min(255) as u8;
            }
        }
    }
    (sz, acc)
}

fn sample_bilinear(buf: &[u8], sz: usize, x: f32, y: f32) -> f32 {
    if x < 0.0 || y < 0.0 || x >= (sz - 1) as f32 || y >= (sz - 1) as f32 {
        return 0.0;
    }
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let a00 = f32::from(buf[y0 * sz + x0]);
    let a10 = f32::from(buf[y0 * sz + x0 + 1]);
    let a01 = f32::from(buf[(y0 + 1) * sz + x0]);
    let a11 = f32::from(buf[(y0 + 1) * sz + x0 + 1]);
    let top = a00 + (a10 - a00) * fx;
    let bot = a01 + (a11 - a01) * fx;
    (top + (bot - top) * fy) / 255.0
}

pub(crate) fn render_stack_image(
    active: usize,
    count: usize,
    active_icon: LayerStackIcon,
    look: &StackLook,
    w: u32,
    h: u32,
) -> Option<Arc<RenderImage>> {
    let wi = w as usize;
    let hi = h as usize;
    let n = wi * hi;
    let scale = w as f32 / STACK_VIEW_W;
    let mut pm = vec![[0.0f32; 4]; n];

    let mut stroke_inactive = Stroke::new(1.0);
    stroke_inactive.join(Join::Round);
    let mut stroke_active = Stroke::new(1.6);
    stroke_active.join(Join::Round);

    // Render bottom-to-top
    for i in (0..count).rev() {
        let y = layer_y(i, active, count);
        let is_active = i == active;
        let is_above = i < active;

        // 1. Blurred glow ellipse beneath the active layer
        if is_active {
            let gcx = CX;
            let gcy = y + SIZE * 0.5 + THICK + 18.0;
            let rx = 70.0f32;
            let ry = 24.0f32;
            let mut glow_raw = vec![0u8; n];
            let py0 = ((gcy - ry - 2.0) * scale).floor().max(0.0) as usize;
            let py1 = ((gcy + ry + 2.0) * scale).ceil().min(hi as f32) as usize;
            let px0 = ((gcx - rx - 2.0) * scale).floor().max(0.0) as usize;
            let px1 = ((gcx + rx + 2.0) * scale).ceil().min(wi as f32) as usize;
            for py in py0..py1 {
                let sy = (py as f32 + 0.5) / scale;
                let ny = (sy - gcy) / ry;
                let row = py * wi;
                for px_x in px0..px1 {
                    let sx = (px_x as f32 + 0.5) / scale;
                    let nx = (sx - gcx) / rx;
                    let r = nx.hypot(ny);
                    if r <= 1.05 {
                        let grad = (nx / rx).hypot(ny / ry) / r.max(1e-5);
                        let dist = if r <= 1e-4 {
                            -ry
                        } else {
                            (r - 1.0) / grad.max(1e-5)
                        };
                        let cov = (0.5 - dist * scale).clamp(0.0, 1.0);
                        glow_raw[row + px_x] = (cov * 255.0).round() as u8;
                    }
                }
            }
            let glow_blur = gaussian_blur_alpha(&glow_raw, w, h, 14.0 * scale);
            composite_alpha(&mut pm, &glow_blur, look.glow);
        }

        // 2. Thickness side rhombus
        let side_path = iso_rounded_rect_path(CX, y + THICK);
        let side_fill = rasterize_mask(side_path.as_str(), Style::Fill(Fill::NonZero), scale, w, h);
        let side_color = if is_active {
            look.side_active
        } else if is_above {
            look.side_above
        } else {
            look.side_below
        };
        composite_alpha(&mut pm, &side_fill, side_color);
        if !is_active {
            let side_stroke = rasterize_mask(
                side_path.as_str(),
                Style::Stroke(stroke_inactive),
                scale,
                w,
                h,
            );
            composite_alpha(&mut pm, &side_stroke, look.edge);
        }

        // 3. Top face rhombus
        let top_path = iso_rounded_rect_path(CX, y);
        let top_fill = rasterize_mask(top_path.as_str(), Style::Fill(Fill::NonZero), scale, w, h);
        let top_color = if is_active {
            look.top_active
        } else if is_above {
            look.top_above
        } else {
            look.top_below
        };
        composite_alpha(&mut pm, &top_fill, top_color);

        let top_stroke_style = if is_active {
            Style::Stroke(stroke_active)
        } else {
            Style::Stroke(stroke_inactive)
        };
        let top_stroke = rasterize_mask(top_path.as_str(), top_stroke_style, scale, w, h);
        let top_stroke_color = if is_active { look.accent } else { look.edge };
        composite_alpha(&mut pm, &top_stroke, top_stroke_color);

        // 4. Active icon transformed via matrix(1, 0.5, -1, 0.5, CX, y) * translate(34, 34) * scale(1.5)
        if is_active {
            let (icon_sz, icon_buf) = rasterize_icon_24(active_icon);
            let icon_szi = icon_sz as usize;
            let icon_scale = icon_sz as f32 / 24.0;
            let (acc_rgb, acc_a) = hsla_rgba(look.accent);

            let py0 = ((y + 20.0) * scale).floor().max(0.0) as usize;
            let py1 = ((y + SIZE - 16.0) * scale).ceil().min(hi as f32) as usize;
            let px0 = ((CX - 48.0) * scale).floor().max(0.0) as usize;
            let px1 = ((CX + 48.0) * scale).ceil().min(wi as f32) as usize;

            for py in py0..py1 {
                let row = py * wi;
                for px_x in px0..px1 {
                    let mut sum = 0.0f32;
                    for sy_sub in [0.25f32, 0.75] {
                        let vy = (py as f32 + sy_sub) / scale;
                        let dy = vy - y;
                        for sx_sub in [0.25f32, 0.75] {
                            let vx = (px_x as f32 + sx_sub) / scale;
                            let dx = vx - CX;
                            let fx = dy + 0.5 * dx;
                            let fy = dy - 0.5 * dx;
                            let ix = (fx - 34.0) / 1.5;
                            let iy = (fy - 34.0) / 1.5;
                            sum += sample_bilinear(
                                &icon_buf,
                                icon_szi,
                                ix * icon_scale,
                                iy * icon_scale,
                            );
                        }
                    }
                    let a = sum * 0.25;
                    if a > 1e-3 {
                        over_pm(&mut pm[row + px_x], acc_rgb, a * acc_a);
                    }
                }
            }
        }
    }

    // Convert premultiplied RGBA -> straight BGRA for GPUI RenderImage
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

    let img = RgbaImage::from_raw(w, h, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(img),
        1,
    ))))
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_ACTIVE: Cell<usize> = const { Cell::new(0) };
}

impl RenderOnce for LayerStack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.items.is_empty() {
            return div().id(self.id).test_support();
        }

        let theme = RiffTheme::global(cx).clone();
        let look = StackLook::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.as_ref().and_then(|p| p.freeze).is_some();
        let count = self.items.len();
        let init_idx = self.default_index.min(count - 1);
        let interval_ms = self.interval_ms;

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                let auto_task = if interval_ms > 0 && !frozen && !reduce_motion && count > 1 {
                    Some(cx.spawn(async move |weak, cx| {
                        loop {
                            cx.background_executor()
                                .timer(Duration::from_millis(interval_ms))
                                .await;
                            let cont = weak
                                .update(cx, |this: &mut LayerStackState, cx| {
                                    if this.stopped {
                                        return false;
                                    }
                                    if !this.hovered && !this.focused_any {
                                        this.active = (this.active + 1) % count;
                                        cx.notify();
                                    }
                                    true
                                })
                                .unwrap_or(false);
                            if !cont {
                                break;
                            }
                        }
                    }))
                } else {
                    None
                };
                LayerStackState {
                    active: init_idx,
                    hovered: false,
                    focused_any: false,
                    stopped: false,
                    root_width: Cell::new(px(0.)),
                    focus_handles: Vec::new(),
                    stack_cache: HashMap::new(),
                    _auto_task: auto_task,
                }
            });

        let (active_state, focus_handles, measured_w) = state.update(cx, |s, cx| {
            while s.focus_handles.len() < count {
                s.focus_handles.push(cx.focus_handle());
            }
            s.focus_handles.truncate(count);
            if s.active >= count {
                s.active = count - 1;
            }
            let focused_any = s.focus_handles.iter().any(|fh| fh.is_focused(window));
            s.focused_any = focused_any;
            (
                s.active,
                s.focus_handles.clone(),
                s.root_width.get().as_f32(),
            )
        });

        let active = self
            .pin
            .as_ref()
            .and_then(|p| p.active_index)
            .map(|i| i.min(count - 1))
            .unwrap_or(active_state);

        #[cfg(test)]
        LAST_ACTIVE.set(active);

        let disp_w = self
            .width
            .map(|w| w.as_f32())
            .unwrap_or_else(|| if measured_w > 1.0 { measured_w } else { VIEW_W });
        let u = disp_w / VIEW_W;
        let disp_h = VIEW_H * u;

        let sf = window.scale_factor().clamp(1.0, 2.0);
        let stack_w_px = STACK_VIEW_W * u;
        let rast_w = ((stack_w_px * sf).round() as u32).clamp(160, 800);
        let rast_h = ((rast_w as f32 * (VIEW_H / STACK_VIEW_W)).round() as u32).max(200);

        let active_icon = self.items[active].icon;
        let cache_key = StackCacheKey {
            active,
            count,
            icon: active_icon,
            dark: look.dark,
            w: rast_w,
            h: rast_h,
        };
        let stack_img = state.update(cx, |s, _| {
            if let Some(im) = s.stack_cache.get(&cache_key) {
                return Some(im.clone());
            }
            if s.stack_cache.len() > 24 {
                s.stack_cache.clear();
            }
            let built = render_stack_image(active, count, active_icon, &look, rast_w, rast_h)?;
            s.stack_cache.insert(cache_key, built.clone());
            Some(built)
        });

        // Active pill position inside the vertical menu
        let target_pill_top = active as f32 * ROW_H * u;
        let pill_top = if frozen || reduce_motion {
            target_pill_top
        } else {
            transition(
                (self.id.clone(), "ls-pill-top"),
                target_pill_top,
                Transition::new(Duration::from_millis(260)).easing(theme.ease.clone()),
                window,
                cx,
            )
        };

        let pill = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(pill_top))
            .h(px(ROW_H * u))
            .rounded(px(PILL_RADIUS * u))
            .bg(look.pill_bg)
            .border_1()
            .border_color(look.pill_ring)
            .shadow(vec![css_shadow(1.0 * u, 2.0 * u, 0.0, look.pill_shadow)]);

        let on_change = self.on_change;
        let mut tab_rows = Vec::with_capacity(count);
        for (idx, item) in self.items.into_iter().enumerate() {
            let selected = idx == active;
            let fh = focus_handles[idx].clone();
            let fh_click = fh.clone();
            let handles_key = focus_handles.clone();
            let st_click = state.clone();
            let st_key = state.clone();
            let cb_click = on_change.clone();
            let cb_key = on_change.clone();
            let is_focus_ring = fh.is_focused(window) && window.last_input_was_keyboard();
            let focus_color = look.focus;
            let ring_r = px(PILL_RADIUS * u);

            let focus_overlay = canvas(
                |_, _, _| {},
                move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
                    if is_focus_ring {
                        let ring = bounds.dilate(px(-1.));
                        window.paint_quad(quad(
                            ring,
                            Corners::all((ring_r - px(1.)).max(px(0.))),
                            Hsla::transparent_black(),
                            Edges::all(px(2.)),
                            focus_color,
                            BorderStyle::Solid,
                        ));
                    }
                },
            )
            .absolute()
            .inset_0()
            .size_full();

            let row = div()
                .id(ElementId::from((self.id.clone(), format!("tab-{idx}"))))
                .role(Role::Tab)
                .aria_label(item.title.clone())
                .aria_toggled(if selected {
                    accesskit::Toggled::True
                } else {
                    accesskit::Toggled::False
                })
                .relative()
                .w_full()
                .h(px(ROW_H * u))
                .px(px(14.0 * u))
                .rounded(px(PILL_RADIUS * u))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0 * u))
                .cursor(CursorStyle::PointingHand)
                .track_focus(&fh.tab_index(0).tab_stop(selected))
                .on_click(move |_, window, cx| {
                    fh_click.focus(window, cx);
                    let changed = st_click.update(cx, |s, cx| {
                        s.stopped = true;
                        s._auto_task = None;
                        let changed = s.active != idx;
                        s.active = idx;
                        cx.notify();
                        changed
                    });
                    if changed && let Some(cb) = &cb_click {
                        cb(idx, window, cx);
                    }
                })
                .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                    let next = match ev.keystroke.key.as_str() {
                        "down" => Some((idx + 1) % count),
                        "up" => Some((idx + count - 1) % count),
                        "home" => Some(0),
                        "end" => Some(count - 1),
                        _ => None,
                    };
                    if let Some(next_idx) = next {
                        cx.stop_propagation();
                        handles_key[next_idx].focus(window, cx);
                        let changed = st_key.update(cx, |s, cx| {
                            s.stopped = true;
                            s._auto_task = None;
                            let changed = s.active != next_idx;
                            s.active = next_idx;
                            cx.notify();
                            changed
                        });
                        if changed && let Some(cb) = &cb_key {
                            cb(next_idx, window, cx);
                        }
                    }
                })
                .child(focus_overlay)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(14.0 * u))
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(18.0 * u))
                        .text_color(if selected { look.accent } else { look.title })
                        .child(item.title),
                )
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .text_size(px(12.0 * u))
                        .font_weight(FontWeight::NORMAL)
                        .line_height(px(16.0 * u))
                        .text_color(look.hint)
                        .child(item.hint),
                )
                .test_support();
            tab_rows.push(row);
        }

        let menu_h = (MENU_PAD * 2.0 + count as f32 * ROW_H) * u;
        let menu_top = (disp_h - menu_h) * 0.5;
        let tablist = div()
            .id(ElementId::from((self.id.clone(), "tablist")))
            .role(Role::TabList)
            .aria_label("Stack layers")
            .absolute()
            .left(px(MENU_LEFT * u))
            .top(px(menu_top))
            .w(px(MENU_W * u))
            .p(px(MENU_PAD * u))
            .rounded(px(MENU_RADIUS * u))
            .bg(look.menu_bg)
            .font_family(theme.font_family)
            .child(
                div()
                    .relative()
                    .w_full()
                    .flex()
                    .flex_col()
                    .child(pill)
                    .children(tab_rows),
            )
            .test_support();

        let st_hover = state.clone();
        let st_measure = state.clone();
        let st_notify = state.clone();
        let explicit_w = self.width;

        let mut root = div()
            .id(self.id.clone())
            .role(Role::Region)
            .aria_label(self.label)
            .relative()
            .h(px(disp_h))
            .on_hover(move |over, _, cx| {
                st_hover.update(cx, |s, _| {
                    s.hovered = *over;
                });
            });

        root = if let Some(w) = explicit_w {
            root.w(w)
        } else {
            root.w_full()
        };

        root = root.child(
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
        );

        if let Some(im) = stack_img {
            root = root.child(
                img(im)
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(stack_w_px))
                    .h(px(disp_h))
                    .object_fit(ObjectFit::Contain),
            );
        }

        root.child(tablist).test_support()
    }
}
