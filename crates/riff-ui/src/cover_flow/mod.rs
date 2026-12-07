//! riff-uiux `CoverFlow`: 3D perspective album-style cover carousel rendered via
//! exact projective homography at 2× HiDPI with rounded corners, horizontal
//! image drift, ground contact shadows, turning dim and directional sheen,
//! mirror reflections, 9% horizontal edge fade, spring-settled drag/flick and
//! wheel scrubbing, circular previous/next controls, caption, position ticks,
//! and full keyboard navigation.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, BorderStyle, Bounds, BoxShadow, Corners, CursorStyle, Edges, ElementId,
    FocusHandle, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement as _, PathBuilder,
    Pixels, RenderImage, RenderOnce, Role, ScrollEvent, SharedString,
    StatefulInteractiveElement as _, Styled as _, StyledImage as _, TestSupportExt as _, Window,
    canvas, div, font, img, point, prelude::FluentBuilder as _, px, quad,
};
use image::RgbaImage;

use crate::paint::tabular_figures;
use crate::theme::RiffTheme;
pub use style::{CoverArt, CoverPreset};
use style::{
    DEFAULT_ANGLE, DEFAULT_ITEM_HEIGHT, DEFAULT_ITEM_WIDTH, DEFAULT_WIDTH, Look, NAV_BUTTON_SIZE,
    RenderStageParams, SPRING_DAMPING_RATIO, SPRING_K, StageMetrics, TICK_HIT_SIZE,
    TICK_PILL_ACTIVE_W, TICK_PILL_HEIGHT, TICK_PILL_IDLE_W, hit_test_card, render_stage_image,
};

pub type CoverIndexChangeHandler = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;
pub type CoverSelectHandler = Rc<dyn Fn(&CoverFlowItem, usize, &mut Window, &mut App) + 'static>;

/// One cover entry in [`CoverFlow`].
#[derive(Clone, Debug)]
pub struct CoverFlowItem {
    pub id: SharedString,
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub art: CoverArt,
}

impl CoverFlowItem {
    pub fn new(id: impl Into<SharedString>, title: impl Into<SharedString>, art: CoverArt) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            art,
        }
    }

    pub fn preset(
        id: impl Into<SharedString>,
        title: impl Into<SharedString>,
        preset: CoverPreset,
    ) -> Self {
        Self::new(id, title, CoverArt::Preset(preset))
    }

    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        let s = subtitle.into();
        self.subtitle = (!s.is_empty()).then_some(s);
        self
    }

    pub fn image(mut self, image: Arc<RgbaImage>) -> Self {
        self.art = CoverArt::Image(image);
        self
    }

    pub fn colors(mut self, from: Hsla, to: Hsla) -> Self {
        self.art = CoverArt::Gradient([from, to]);
        self
    }
}

/// Returns the 7 default album covers shared with `tools/reference/adapters/cover-flow.jsx`.
pub fn default_items() -> Vec<CoverFlowItem> {
    vec![
        CoverFlowItem::preset("low-tide", "Low Tide", CoverPreset::LowTide).subtitle("Maren Sol"),
        CoverFlowItem::preset("night-drive", "Night Drive", CoverPreset::NightDrive)
            .subtitle("Kento Takahashi"),
        CoverFlowItem::preset("paper-moon", "Paper Moon", CoverPreset::PaperMoon)
            .subtitle("Sora Lin"),
        CoverFlowItem::preset("alpenglow", "Alpenglow", CoverPreset::Alpenglow)
            .subtitle("Nadia Okafor"),
        CoverFlowItem::preset("cobalt", "Cobalt Study", CoverPreset::Cobalt)
            .subtitle("Henrik Lind"),
        CoverFlowItem::preset("amber-drift", "Amber Drift", CoverPreset::AmberDrift)
            .subtitle("Tomasz Nowak"),
        CoverFlowItem::preset("moss", "Quiet Moss", CoverPreset::Moss).subtitle("Clara Meyer"),
    ]
}

/// Deterministic pin state for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoverFlowPin {
    pub freeze: Option<Duration>,
    pub active_index: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct StageCacheKey {
    pos_milli: i32,
    container_w_tenths: u32,
    item_w_tenths: u32,
    item_h_tenths: u32,
    angle_tenths: i32,
    reflection: bool,
    dark: bool,
    sf_hundredths: u32,
    items_hash: u64,
    count: usize,
}

fn hash_items(items: &[CoverFlowItem]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for item in items {
        h ^= item.art.cache_tag();
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

struct DragSession {
    start_x: f32,
    start_pos: f32,
    last_x: f32,
    last_t: Instant,
    velocity_pos_per_s: f32,
    moved_px: f32,
}

struct CoverFlowState {
    active: usize,
    pos: f32,
    vel: f32,
    target: usize,
    last_tick: Instant,
    animating: bool,
    drag: Option<DragSession>,
    wheel_accum: f32,
    viewport_bounds: Cell<Bounds<Pixels>>,
    root_width: Cell<Pixels>,
    viewport_focus: FocusHandle,
    prev_focus: FocusHandle,
    next_focus: FocusHandle,
    tick_focus: Vec<FocusHandle>,
    stage_cache: Option<(StageCacheKey, Arc<RenderImage>)>,
}

impl CoverFlowState {
    fn step_spring(&mut self) -> bool {
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.032);
        self.last_tick = now;

        let c = 2.0 * SPRING_K.sqrt() * SPRING_DAMPING_RATIO;
        let target_f = self.target as f32;
        let force = -SPRING_K * (self.pos - target_f) - c * self.vel;
        self.vel += force * dt;
        self.pos += self.vel * dt;

        if (self.pos - target_f).abs() < 0.0015 && self.vel.abs() < 0.005 {
            self.pos = target_f;
            self.vel = 0.0;
            self.animating = false;
            false
        } else {
            true
        }
    }
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_ACTIVE: Cell<usize> = const { Cell::new(0) };
}

/// 3D perspective cover carousel matching riff-uiux `CoverFlow`.
#[derive(IntoElement)]
pub struct CoverFlow {
    id: ElementId,
    items: Vec<CoverFlowItem>,
    index: Option<usize>,
    default_index: Option<usize>,
    on_index_change: Option<CoverIndexChangeHandler>,
    on_select: Option<CoverSelectHandler>,
    item_width: f32,
    item_height: f32,
    angle: f32,
    reflection: bool,
    caption: bool,
    controls: bool,
    ticks: bool,
    aria_label: SharedString,
    width: Option<Pixels>,
    pin: Option<CoverFlowPin>,
}

impl CoverFlow {
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = CoverFlowItem>) -> Self {
        Self {
            id: id.into(),
            items: items.into_iter().collect(),
            index: None,
            default_index: None,
            on_index_change: None,
            on_select: None,
            item_width: DEFAULT_ITEM_WIDTH,
            item_height: DEFAULT_ITEM_HEIGHT,
            angle: DEFAULT_ANGLE,
            reflection: true,
            caption: true,
            controls: true,
            ticks: true,
            aria_label: "Cover flow".into(),
            width: None,
            pin: None,
        }
    }

    pub fn index(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }

    pub fn default_index(mut self, index: usize) -> Self {
        self.default_index = Some(index);
        self
    }

    pub fn on_index_change(
        mut self,
        handler: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_index_change = Some(Rc::new(handler));
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&CoverFlowItem, usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn item_width(mut self, width: f32) -> Self {
        if width.is_finite() && width > 0.0 {
            self.item_width = width;
        }
        self
    }

    pub fn item_height(mut self, height: f32) -> Self {
        if height.is_finite() && height > 0.0 {
            self.item_height = height;
        }
        self
    }

    pub fn angle(mut self, deg: f32) -> Self {
        if deg.is_finite() {
            self.angle = deg.clamp(0.0, 80.0);
        }
        self
    }

    pub fn reflection(mut self, reflection: bool) -> Self {
        self.reflection = reflection;
        self
    }

    pub fn caption(mut self, caption: bool) -> Self {
        self.caption = caption;
        self
    }

    pub fn controls(mut self, controls: bool) -> Self {
        self.controls = controls;
        self
    }

    pub fn ticks(mut self, ticks: bool) -> Self {
        self.ticks = ticks;
        self
    }

    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = label.into();
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: CoverFlowPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

fn paint_chevron(bounds: Bounds<Pixels>, left: bool, color: Hsla, window: &mut Window) {
    let sx = bounds.size.width / 24.0;
    let sy = bounds.size.height / 24.0;
    let p = |x: f32, y: f32| point(bounds.left() + sx * x, bounds.top() + sy * y);
    let mut b = PathBuilder::stroke(sx * 1.75);
    if left {
        b.move_to(p(14.5, 6.5));
        b.line_to(p(9.0, 12.0));
        b.line_to(p(14.5, 17.5));
    } else {
        b.move_to(p(9.5, 6.5));
        b.line_to(p(15.0, 12.0));
        b.line_to(p(9.5, 17.5));
    }
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

fn focus_ring_overlay(visible: bool, radius: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window: &mut Window, _| {
            if visible {
                let ring = bounds.dilate(px(2.0));
                window.paint_quad(quad(
                    ring,
                    Corners::all(radius + px(2.0)),
                    Hsla::transparent_black(),
                    Edges::all(px(2.0)),
                    color,
                    BorderStyle::Solid,
                ));
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
    .into_any_element()
}

impl RenderOnce for CoverFlow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.items.is_empty() {
            return div()
                .id(self.id)
                .role(Role::Region)
                .aria_label(self.aria_label)
                .test_support()
                .into_any_element();
        }

        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze).is_some();
        let count = self.items.len();
        let init_idx = self
            .index
            .or(self.default_index)
            .unwrap_or((count - 1) / 2)
            .min(count - 1);
        let controlled = self.index.is_some();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                CoverFlowState {
                    active: init_idx,
                    pos: init_idx as f32,
                    vel: 0.0,
                    target: init_idx,
                    last_tick: Instant::now(),
                    animating: false,
                    drag: None,
                    wheel_accum: 0.0,
                    viewport_bounds: Cell::new(Bounds::default()),
                    root_width: Cell::new(px(0.)),
                    viewport_focus: cx.focus_handle(),
                    prev_focus: cx.focus_handle(),
                    next_focus: cx.focus_handle(),
                    tick_focus: Vec::new(),
                    stage_cache: None,
                }
            });

        let (
            active_state,
            pos_now,
            is_dragging,
            is_animating,
            measured_w,
            viewport_focus,
            prev_focus,
            next_focus,
            tick_focus,
        ) = state.update(cx, |s, cx| {
            while s.tick_focus.len() < count {
                s.tick_focus.push(cx.focus_handle());
            }
            s.tick_focus.truncate(count);
            if s.active >= count {
                s.active = count - 1;
            }
            if s.target >= count {
                s.target = count - 1;
            }

            let desired = self
                .pin
                .and_then(|p| p.active_index)
                .or(self.index)
                .map(|i| i.min(count - 1))
                .unwrap_or(s.active);

            if s.drag.is_none() && s.target != desired {
                s.target = desired;
                if frozen || reduce_motion {
                    s.pos = desired as f32;
                    s.vel = 0.0;
                    s.animating = false;
                } else {
                    s.animating = true;
                    s.last_tick = Instant::now();
                }
            }

            if frozen || reduce_motion {
                s.pos = desired as f32;
                s.vel = 0.0;
                s.animating = false;
            } else if s.animating && s.drag.is_none() {
                s.step_spring();
            }

            (
                desired,
                s.pos,
                s.drag.is_some(),
                s.animating,
                s.root_width.get().as_f32(),
                s.viewport_focus.clone(),
                s.prev_focus.clone(),
                s.next_focus.clone(),
                s.tick_focus.clone(),
            )
        });

        let active = active_state;
        #[cfg(test)]
        LAST_ACTIVE.set(active);

        if is_animating && !is_dragging && !frozen && !reduce_motion {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let container_w = self.width.map(|w| w.as_f32()).unwrap_or_else(|| {
            if measured_w > 1.0 {
                measured_w
            } else {
                DEFAULT_WIDTH
            }
        });
        let metrics = StageMetrics::compute(
            container_w,
            self.item_width,
            self.item_height,
            self.reflection,
        );

        let is_moving = is_dragging || is_animating;
        let rast_sf = if is_moving {
            1.0_f32
        } else {
            2.0_f32.min(1600.0 / metrics.container_w.max(1.0))
        };

        let cache_key = StageCacheKey {
            pos_milli: (pos_now * 1000.0).round() as i32,
            container_w_tenths: (metrics.container_w * 10.0).round() as u32,
            item_w_tenths: (self.item_width * 10.0).round() as u32,
            item_h_tenths: (self.item_height * 10.0).round() as u32,
            angle_tenths: (self.angle * 10.0).round() as i32,
            reflection: self.reflection,
            dark: look.dark,
            sf_hundredths: (rast_sf * 100.0).round() as u32,
            items_hash: hash_items(&self.items),
            count,
        };

        let stage_img = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.stage_cache
                && k == cache_key
            {
                return Some(im.clone());
            }
            let built = render_stage_image(&RenderStageParams {
                items: &self.items,
                pos: pos_now,
                metrics: &metrics,
                angle_deg: self.angle,
                reflection: self.reflection,
                look: &look,
                sf: rast_sf,
            })?;
            s.stage_cache = Some((cache_key, built.clone()));
            Some(built)
        });

        let items_rc = Rc::new(self.items);
        let on_change = self.on_index_change;
        let on_select = self.on_select;
        let angle = self.angle;
        let snap_immediately = frozen || reduce_motion;

        // Shared navigation helper closure factory
        let navigate_to = move |next_idx: usize,
                                st: &gpui_kit::Entity<CoverFlowState>,
                                cb: &Option<CoverIndexChangeHandler>,
                                window: &mut Window,
                                cx: &mut App| {
            let clamped = next_idx.min(count - 1);
            let changed = st.update(cx, |s, cx| {
                let prev = if controlled { active } else { s.active };
                if !controlled {
                    s.active = clamped;
                }
                s.target = clamped;
                if snap_immediately {
                    s.pos = clamped as f32;
                    s.vel = 0.0;
                    s.animating = false;
                } else {
                    s.animating = true;
                    s.last_tick = Instant::now();
                }
                cx.notify();
                prev != clamped
            });
            if changed && let Some(handler) = cb {
                handler(clamped, window, cx);
            }
        };

        // 3D Stage Viewport
        let st_down = state.clone();
        let st_move = state.clone();
        let st_up = state.clone();
        let st_wheel = state.clone();
        let st_vp_key = state.clone();
        let st_vp_bounds = state.clone();
        let fh_down = viewport_focus.clone();
        let cb_up = on_change.clone();
        let cb_sel_up = on_select.clone();
        let cb_wheel = on_change.clone();
        let cb_vp_key = on_change.clone();
        let cb_sel_key = on_select.clone();
        let items_up = items_rc.clone();
        let items_key = items_rc.clone();
        let vp_focused = viewport_focus.is_focused(window) && window.last_input_was_keyboard();

        let mut viewport = div()
            .id(ElementId::from((self.id.clone(), "viewport")))
            .role(Role::ListBox)
            .aria_label(self.aria_label.clone())
            .relative()
            .w_full()
            .h(px(metrics.viewport_h))
            .overflow_hidden()
            .cursor(if is_dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .track_focus(&viewport_focus.tab_index(0))
            .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                fh_down.focus(window, cx);
                let cur_x = ev.position.x.as_f32();
                st_down.update(cx, |s, cx| {
                    s.vel = 0.0;
                    s.animating = false;
                    s.drag = Some(DragSession {
                        start_x: cur_x,
                        start_pos: s.pos,
                        last_x: cur_x,
                        last_t: Instant::now(),
                        velocity_pos_per_s: 0.0,
                        moved_px: 0.0,
                    });
                    cx.notify();
                });
            })
            .on_mouse_move(move |ev: &MouseMoveEvent, _, cx| {
                st_move.update(cx, |s, cx| {
                    let Some(d) = s.drag.as_mut() else {
                        return;
                    };
                    let now = Instant::now();
                    let cur_x = ev.position.x.as_f32();
                    let dx = cur_x - d.last_x;
                    let dt = now
                        .saturating_duration_since(d.last_t)
                        .as_secs_f32()
                        .max(0.008);
                    d.moved_px += dx.abs();
                    d.last_x = cur_x;
                    d.last_t = now;

                    let px_per_item = (metrics.gap * 0.95).max(40.0);
                    let raw = d.start_pos - (cur_x - d.start_x) / px_per_item;
                    let max_idx = (count - 1) as f32;
                    s.pos = if raw < 0.0 {
                        raw * 0.28
                    } else if raw > max_idx {
                        max_idx + (raw - max_idx) * 0.28
                    } else {
                        raw
                    };
                    let inst_v = (-dx / dt) / px_per_item;
                    d.velocity_pos_per_s = d.velocity_pos_per_s * 0.55 + inst_v * 0.45;
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, move |ev: &MouseUpEvent, window, cx| {
                let release = st_up.update(cx, |s, cx| {
                    let d = s.drag.take()?;
                    let bounds = s.viewport_bounds.get();
                    cx.notify();
                    Some((d, s.pos, bounds))
                });
                let Some((drag, cur_pos, bounds)) = release else {
                    return;
                };
                if drag.moved_px < 6.0 {
                    let local_x = ev.position.x.as_f32() - bounds.origin.x.as_f32();
                    let local_y = ev.position.y.as_f32() - bounds.origin.y.as_f32();
                    if let Some(hit) =
                        hit_test_card(local_x, local_y, count, cur_pos, &metrics, angle)
                    {
                        if hit == active {
                            if let Some(sel) = &cb_sel_up
                                && let Some(item) = items_up.get(active)
                            {
                                sel(item, active, window, cx);
                            }
                        } else {
                            navigate_to(hit, &st_up, &cb_up, window, cx);
                        }
                    }
                } else {
                    let projected = cur_pos + drag.velocity_pos_per_s * 0.14;
                    let next = (projected.round() as isize).clamp(0, (count - 1) as isize) as usize;
                    st_up.update(cx, |s, _| {
                        s.vel = drag.velocity_pos_per_s.clamp(-14.0, 14.0);
                    });
                    navigate_to(next, &st_up, &cb_up, window, cx);
                }
            })
            .on_scroll(move |ev: &ScrollEvent, window, cx| {
                let delta = ev.delta.pixel_delta(px(20.0));
                let dx = delta.x.as_f32();
                let dy = delta.y.as_f32();
                if dx.abs() > dy.abs() || ev.modifiers.shift {
                    let raw = if dx.abs() >= dy.abs() { -dx } else { -dy };
                    let step_dir = st_wheel.update(cx, |s, _| {
                        s.wheel_accum += raw;
                        if s.wheel_accum.abs() >= 48.0 {
                            let dir = if s.wheel_accum > 0.0 { 1isize } else { -1isize };
                            s.wheel_accum = 0.0;
                            Some(dir)
                        } else {
                            None
                        }
                    });
                    if let Some(dir) = step_dir {
                        cx.stop_propagation();
                        let next = (active as isize + dir).clamp(0, (count - 1) as isize) as usize;
                        navigate_to(next, &st_wheel, &cb_wheel, window, cx);
                    }
                }
            })
            .on_key_down(
                move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                    "left" => {
                        cx.stop_propagation();
                        navigate_to(active.saturating_sub(1), &st_vp_key, &cb_vp_key, window, cx);
                    }
                    "right" => {
                        cx.stop_propagation();
                        navigate_to(
                            (active + 1).min(count - 1),
                            &st_vp_key,
                            &cb_vp_key,
                            window,
                            cx,
                        );
                    }
                    "home" => {
                        cx.stop_propagation();
                        navigate_to(0, &st_vp_key, &cb_vp_key, window, cx);
                    }
                    "end" => {
                        cx.stop_propagation();
                        navigate_to(count - 1, &st_vp_key, &cb_vp_key, window, cx);
                    }
                    "enter" | "space" => {
                        cx.stop_propagation();
                        if let Some(sel) = &cb_sel_key
                            && let Some(item) = items_key.get(active)
                        {
                            sel(item, active, window, cx);
                        }
                    }
                    _ => {}
                },
            )
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        st_vp_bounds.read(cx).viewport_bounds.set(bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(focus_ring_overlay(vp_focused, px(12.0), look.focus))
            .test_support();

        if let Some(im) = stage_img {
            viewport = viewport.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        // Footer (controls, caption, ticks)
        let show_ticks = self.ticks && count >= 2;
        let show_row = self.controls || self.caption;
        let show_footer = show_row || show_ticks;

        let mut footer_el: Option<AnyElement> = None;
        if show_footer {
            let nav_shadow = vec![BoxShadow {
                color: if look.dark {
                    Hsla {
                        h: 0.0,
                        s: 0.0,
                        l: 0.0,
                        a: 0.35,
                    }
                } else {
                    Hsla {
                        h: 0.0,
                        s: 0.0,
                        l: 0.0,
                        a: 0.06,
                    }
                },
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(2.0),
                spread_radius: px(0.0),
                inset: false,
            }];

            let mut footer = div()
                .w_full()
                .mt(if self.reflection {
                    px(-(metrics.h * 0.04))
                } else {
                    px(12.0)
                })
                .flex()
                .flex_col()
                .items_center()
                .gap(px(14.0));

            if show_row {
                let mut row = div()
                    .w_full()
                    .min_h(px(44.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(20.0));

                if self.controls {
                    let prev_disabled = active == 0;
                    let prev_focus_vis = !prev_disabled
                        && prev_focus.is_focused(window)
                        && window.last_input_was_keyboard();
                    let fh_prev_c = prev_focus.clone();
                    let st_prev = state.clone();
                    let cb_prev = on_change.clone();
                    let ink_col = look.ink;

                    let prev_btn = div()
                        .id(ElementId::from((self.id.clone(), "prev")))
                        .role(Role::Button)
                        .aria_label("Previous")
                        .relative()
                        .flex_none()
                        .w(px(NAV_BUTTON_SIZE))
                        .h(px(NAV_BUTTON_SIZE))
                        .rounded_full()
                        .bg(look.nav)
                        .border_1()
                        .border_color(look.nav_line)
                        .shadow(nav_shadow.clone())
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(prev_disabled, |d| {
                            d.opacity(0.35).cursor(CursorStyle::Arrow)
                        })
                        .when(!prev_disabled, |d| {
                            d.cursor(CursorStyle::PointingHand)
                                .track_focus(&prev_focus.tab_index(0))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    fh_prev_c.focus(window, cx);
                                    navigate_to(
                                        active.saturating_sub(1),
                                        &st_prev,
                                        &cb_prev,
                                        window,
                                        cx,
                                    );
                                })
                        })
                        .child(focus_ring_overlay(
                            prev_focus_vis,
                            px(NAV_BUTTON_SIZE * 0.5),
                            look.focus,
                        ))
                        .child(
                            div().w(px(16.0)).h(px(16.0)).child(
                                canvas(
                                    |_, _, _| {},
                                    move |b: Bounds<Pixels>, _, window, _| {
                                        paint_chevron(b, true, ink_col, window);
                                    },
                                )
                                .size_full(),
                            ),
                        )
                        .test_support();
                    row = row.child(prev_btn);
                }

                if self.caption {
                    let cur = &items_rc[active];
                    let cap = div()
                        .min_w(px(220.0))
                        .max_w_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(px(15.0 * 1.35))
                                .text_color(look.ink)
                                .text_center()
                                .whitespace_nowrap()
                                .child(cur.title.clone()),
                        )
                        .when_some(cur.subtitle.clone(), |d, sub| {
                            d.child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::NORMAL)
                                    .line_height(px(13.0 * 1.4))
                                    .text_color(look.muted)
                                    .text_center()
                                    .whitespace_nowrap()
                                    .child(sub),
                            )
                        });
                    row = row.child(cap);
                }

                if self.controls {
                    let next_disabled = active + 1 >= count;
                    let next_focus_vis = !next_disabled
                        && next_focus.is_focused(window)
                        && window.last_input_was_keyboard();
                    let fh_next_c = next_focus.clone();
                    let st_next = state.clone();
                    let cb_next = on_change.clone();
                    let ink_col = look.ink;

                    let next_btn = div()
                        .id(ElementId::from((self.id.clone(), "next")))
                        .role(Role::Button)
                        .aria_label("Next")
                        .relative()
                        .flex_none()
                        .w(px(NAV_BUTTON_SIZE))
                        .h(px(NAV_BUTTON_SIZE))
                        .rounded_full()
                        .bg(look.nav)
                        .border_1()
                        .border_color(look.nav_line)
                        .shadow(nav_shadow)
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(next_disabled, |d| {
                            d.opacity(0.35).cursor(CursorStyle::Arrow)
                        })
                        .when(!next_disabled, |d| {
                            d.cursor(CursorStyle::PointingHand)
                                .track_focus(&next_focus.tab_index(0))
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, window, cx| {
                                    fh_next_c.focus(window, cx);
                                    navigate_to(
                                        (active + 1).min(count - 1),
                                        &st_next,
                                        &cb_next,
                                        window,
                                        cx,
                                    );
                                })
                        })
                        .child(focus_ring_overlay(
                            next_focus_vis,
                            px(NAV_BUTTON_SIZE * 0.5),
                            look.focus,
                        ))
                        .child(
                            div().w(px(16.0)).h(px(16.0)).child(
                                canvas(
                                    |_, _, _| {},
                                    move |b: Bounds<Pixels>, _, window, _| {
                                        paint_chevron(b, false, ink_col, window);
                                    },
                                )
                                .size_full(),
                            ),
                        )
                        .test_support();
                    row = row.child(next_btn);
                }

                footer = footer.child(row);
            }

            if show_ticks {
                if count <= 15 {
                    let mut ticks_row = div().flex().items_center().justify_center().gap(px(2.0));
                    for idx in 0..count {
                        let is_active = idx == active;
                        let fh = tick_focus[idx].clone();
                        let fh_c = fh.clone();
                        let tick_focus_vis =
                            fh.is_focused(window) && window.last_input_was_keyboard();
                        let st_t = state.clone();
                        let cb_t = on_change.clone();
                        let label = SharedString::from(format!("Go to {}", items_rc[idx].title));

                        let tick_btn = div()
                            .id(ElementId::from((self.id.clone(), format!("tick-{idx}"))))
                            .role(Role::Button)
                            .aria_label(label)
                            .relative()
                            .w(px(TICK_HIT_SIZE))
                            .h(px(TICK_HIT_SIZE))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor(CursorStyle::PointingHand)
                            .track_focus(&fh.tab_index(0))
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(move |_, window, cx| {
                                fh_c.focus(window, cx);
                                navigate_to(idx, &st_t, &cb_t, window, cx);
                            })
                            .child(focus_ring_overlay(
                                tick_focus_vis,
                                px(TICK_HIT_SIZE * 0.5),
                                look.focus,
                            ))
                            .child(
                                div()
                                    .w(px(if is_active {
                                        TICK_PILL_ACTIVE_W
                                    } else {
                                        TICK_PILL_IDLE_W
                                    }))
                                    .h(px(TICK_PILL_HEIGHT))
                                    .rounded_full()
                                    .bg(if is_active { look.ink } else { look.tick }),
                            )
                            .test_support();
                        ticks_row = ticks_row.child(tick_btn);
                    }
                    footer = footer.child(ticks_row);
                } else {
                    let mut tnum_font = font(theme.font_family.clone());
                    tnum_font.features = tabular_figures();
                    footer = footer.child(
                        div()
                            .font(tnum_font)
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .text_color(look.muted)
                            .child(format!("{} / {}", active + 1, count)),
                    );
                }
            }

            footer_el = Some(footer.into_any_element());
        }

        let st_root_up = state.clone();
        let st_root_key = state.clone();
        let st_measure = state.clone();
        let st_notify = state;
        let cb_root_key = on_change;
        let explicit_w = self.width;

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.aria_label)
            .relative()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .font_family(theme.font_family)
            .flex()
            .flex_col()
            .items_center()
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                st_root_up.update(cx, |s, cx| {
                    if s.drag.is_some() {
                        s.drag = None;
                        s.animating = !snap_immediately;
                        s.last_tick = Instant::now();
                        cx.notify();
                    }
                });
            })
            .on_key_down(
                move |ev: &KeyDownEvent, window, cx| match ev.keystroke.key.as_str() {
                    "left" => {
                        cx.stop_propagation();
                        navigate_to(
                            active.saturating_sub(1),
                            &st_root_key,
                            &cb_root_key,
                            window,
                            cx,
                        );
                    }
                    "right" => {
                        cx.stop_propagation();
                        navigate_to(
                            (active + 1).min(count - 1),
                            &st_root_key,
                            &cb_root_key,
                            window,
                            cx,
                        );
                    }
                    "home" => {
                        cx.stop_propagation();
                        navigate_to(0, &st_root_key, &cb_root_key, window, cx);
                    }
                    "end" => {
                        cx.stop_propagation();
                        navigate_to(count - 1, &st_root_key, &cb_root_key, window, cx);
                    }
                    _ => {}
                },
            )
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        if explicit_w.is_none() && bounds.size.width > px(1.0) {
                            let s = st_measure.read(cx);
                            if (s.root_width.get() - bounds.size.width).abs() > px(1.0) {
                                s.root_width.set(bounds.size.width);
                                let st = st_notify.clone();
                                cx.defer(move |cx| {
                                    st.update(cx, |_, cx| cx.notify());
                                });
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(viewport)
            .when_some(footer_el, |d, f| d.child(f))
            .test_support();

        if self.width.is_none() {
            root = root.min_w_0();
        }
        root.into_any_element()
    }
}
