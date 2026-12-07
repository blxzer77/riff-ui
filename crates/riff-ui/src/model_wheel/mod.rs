//! riff-uiux `ModelWheel`: AI model names on a turning 3D cylindrical drum
//! (`rotateX`, 560px perspective, 22%..78% edge fade, dynamic center pill,
//! auto-turning hold timer, and detent/flick drag spring physics).

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
#[cfg(test)]
use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, CursorStyle, ElementId, FocusHandle, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ObjectFit, ParentElement as _, Pixels, RenderImage, RenderOnce, Role, ScrollEvent,
    SharedString, StatefulInteractiveElement as _, Styled as _, StyledImage as _, Task,
    TestSupportExt as _, TextRun, Window, canvas, div, font, img, prelude::FluentBuilder as _, px,
};

use crate::theme::RiffTheme;
pub use style::WheelModelIcon;
use style::{
    DEFAULT_HOLD_MS, DEFAULT_WIDTH, FONT_SIZE, Look, PILL_HEIGHT, PILL_PAD_X, PILL_RADIUS, ROW,
    RowStrip, RowTransform, STAGE_CY, STAGE_H, rasterize_row_strip, render_wheel_stage,
};

pub const DEFAULT_LABEL: &str =
    "AI models on a turning wheel, one after another lands in the middle";

/// One model row in [`ModelWheel`].
#[derive(Clone, Debug, PartialEq)]
pub struct WheelModel {
    pub name: SharedString,
    pub icon: WheelModelIcon,
}

impl WheelModel {
    pub fn new(name: impl Into<SharedString>, icon: WheelModelIcon) -> Self {
        Self {
            name: name.into(),
            icon,
        }
    }
}

/// Built-in 8 AI models matching riff-uiux `defaultModels`.
pub fn default_models() -> Vec<WheelModel> {
    vec![
        WheelModel::new("Claude", WheelModelIcon::Claude),
        WheelModel::new("ChatGPT", WheelModelIcon::ChatGpt),
        WheelModel::new("Gemini", WheelModelIcon::Gemini),
        WheelModel::new("Perplexity", WheelModelIcon::Perplexity),
        WheelModel::new("DeepSeek", WheelModelIcon::DeepSeek),
        WheelModel::new("Mistral", WheelModelIcon::Mistral),
        WheelModel::new("Qwen", WheelModelIcon::Qwen),
        WheelModel::new("Llama", WheelModelIcon::Llama),
    ]
}

/// Deterministic overrides for stories and visual regression tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ModelWheelPin {
    pub freeze: Option<Duration>,
    pub offset: Option<f32>,
}

/* ---------- Pure model-list, detent & spring physics helpers ---------- */

/// Resolves the drum's row list: falls back to [`default_models`] if empty, and
/// repeats whole cycles until `len >= 7` so the 3D cylinder stays full.
pub(crate) fn resolve_models(models: &[WheelModel]) -> Vec<WheelModel> {
    let base: Vec<WheelModel> = if models.is_empty() {
        default_models()
    } else {
        models.to_vec()
    };
    let mut out = base.clone();
    while out.len() < 7 {
        out.extend(base.iter().cloned());
    }
    out
}

/// Index of the row currently closest to center (`|rel| < 0.5`).
#[inline]
pub(crate) fn active_index(offset: f32, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    (offset.round() as isize).rem_euclid(count as isize) as usize
}

/// Magnetic row detent curve applied during pointer drag: `raw - sin(2π·raw) * 0.07`.
#[inline]
pub(crate) fn apply_detent(raw: f32) -> f32 {
    raw - (TAU * raw).sin() * 0.07
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SpringParams {
    pub k: f32,
    pub ratio: f32,
}

pub(crate) const AUTO_SPRING: SpringParams = SpringParams {
    k: 70.0,
    ratio: 0.66,
};

pub(crate) const SNAP_SPRING: SpringParams = SpringParams {
    k: 140.0,
    ratio: 0.68,
};

/// Advances a damped harmonic spring one step. Returns `true` while still moving.
pub(crate) fn step_spring(
    offset: &mut f32,
    vel: &mut f32,
    target: f32,
    spring: SpringParams,
    dt: f32,
) -> bool {
    let c = 2.0 * spring.k.sqrt() * spring.ratio;
    let force = -spring.k * (*offset - target) - c * *vel;
    *vel += force * dt;
    *offset += *vel * dt;
    if (*offset - target).abs() < 0.001 && vel.abs() < 0.004 {
        *offset = target;
        *vel = 0.0;
        false
    } else {
        true
    }
}

/* ---------- Cache keys & keyed component state ---------- */

#[derive(Clone, PartialEq, Eq, Hash)]
struct RowStripKey {
    name: SharedString,
    icon_tag: u64,
    dark: bool,
    active: bool,
    sf_hundredths: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct StageCacheKey {
    offset_milli: i32,
    width_tenths: u32,
    dark: bool,
    sf_hundredths: u32,
    models_hash: u64,
    count: usize,
}

fn hash_models(models: &[WheelModel]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    for m in models {
        for &b in m.name.as_bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h ^= m.icon.cache_tag();
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

struct DragSession {
    start_y: f32,
    drag_offset: f32,
    last_y: f32,
    last_t: Instant,
    vel: f32,
}

struct WheelState {
    offset: f32,
    vel: f32,
    target: f32,
    spring: SpringParams,
    animating: bool,
    last_tick: Instant,
    hovered: bool,
    drag: Option<DragSession>,
    wheel_accum: f32,
    pill_w: Option<f32>,
    root_width: Cell<Pixels>,
    focus_handle: FocusHandle,
    armed_hold_ms: u64,
    hold_task: Option<Task<()>>,
    strip_cache: HashMap<RowStripKey, Arc<RowStrip>>,
    stage_cache: Option<(StageCacheKey, Arc<RenderImage>)>,
}

#[cfg(test)]
thread_local! {
    pub(super) static LAST_ACTIVE_MODEL: RefCell<String> = const { RefCell::new(String::new()) };
    pub(super) static LAST_PILL_WIDTH: Cell<f32> = const { Cell::new(0.0) };
    pub(super) static LAST_OFFSET: Cell<f32> = const { Cell::new(0.0) };
    pub(super) static LAST_ROW_COUNT: Cell<usize> = const { Cell::new(0) };
}

/// 3D cylindrical AI model wheel matching riff-uiux `ModelWheel`.
#[derive(IntoElement)]
pub struct ModelWheel {
    id: ElementId,
    models: Vec<WheelModel>,
    hold: u64,
    label: SharedString,
    width: Option<Pixels>,
    pin: Option<ModelWheelPin>,
}

impl ModelWheel {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            models: Vec::new(),
            hold: DEFAULT_HOLD_MS,
            label: DEFAULT_LABEL.into(),
            width: None,
            pin: None,
        }
    }

    pub fn models(mut self, models: impl IntoIterator<Item = WheelModel>) -> Self {
        self.models = models.into_iter().collect();
        self
    }

    pub fn hold(mut self, hold_ms: u64) -> Self {
        self.hold = hold_ms;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: ModelWheelPin) -> Self {
        self.pin = Some(pin);
        self
    }
}

impl RenderOnce for ModelWheel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = Look::resolve(&theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.pin.and_then(|p| p.freeze).is_some();
        let pinned_offset = self.pin.and_then(|p| p.offset);
        let hold_ms = self.hold;

        let rows = resolve_models(&self.models);
        let count = rows.len();

        let state =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, cx| {
                WheelState {
                    offset: 0.0,
                    vel: 0.0,
                    target: 0.0,
                    spring: AUTO_SPRING,
                    animating: false,
                    last_tick: Instant::now(),
                    hovered: false,
                    drag: None,
                    wheel_accum: 0.0,
                    pill_w: None,
                    root_width: Cell::new(px(0.)),
                    focus_handle: cx.focus_handle().tab_stop(true),
                    armed_hold_ms: 0,
                    hold_task: None,
                    strip_cache: HashMap::new(),
                    stage_cache: None,
                }
            });

        // Advance active spring & manage auto-turn hold timer
        let (state_offset, is_dragging, measured_w, focus_handle, dt_secs, spring_active) = state
            .update(cx, |s, cx| {
                let now = Instant::now();
                let dt = now
                    .saturating_duration_since(s.last_tick)
                    .as_secs_f32()
                    .clamp(0.001, 0.032);
                s.last_tick = now;

                if frozen || reduce_motion || pinned_offset.is_some() {
                    s.hold_task = None;
                    if s.animating {
                        s.offset = s.target;
                        s.vel = 0.0;
                        s.animating = false;
                    }
                } else if s.drag.is_some() || s.hovered {
                    s.hold_task = None;
                } else if s.animating {
                    s.hold_task = None;
                    s.animating = step_spring(&mut s.offset, &mut s.vel, s.target, s.spring, dt);
                }

                // Arm one-shot hold timer when resting in live mode
                if !frozen
                    && !reduce_motion
                    && pinned_offset.is_none()
                    && !s.hovered
                    && s.drag.is_none()
                    && !s.animating
                    && hold_ms > 0
                {
                    if s.hold_task.is_none() || s.armed_hold_ms != hold_ms {
                        s.armed_hold_ms = hold_ms;
                        s.hold_task = Some(cx.spawn(async move |weak, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(hold_ms))
                                .await;
                            let _ = weak.update(cx, |this, cx| {
                                this.hold_task = None;
                                if !this.hovered && this.drag.is_none() && !this.animating {
                                    this.target = this.offset.round() - 1.0;
                                    this.spring = AUTO_SPRING;
                                    this.animating = true;
                                    this.last_tick = Instant::now();
                                    cx.notify();
                                }
                            });
                        }));
                    }
                } else {
                    s.hold_task = None;
                }

                (
                    s.offset,
                    s.drag.is_some(),
                    s.root_width.get().as_f32(),
                    s.focus_handle.clone(),
                    dt,
                    s.animating,
                )
            });

        let offset_now = pinned_offset.unwrap_or(state_offset);
        let active_idx = active_index(offset_now, count);

        let container_w = self
            .width
            .map(|w| w.as_f32())
            .unwrap_or_else(|| {
                if measured_w > 1.0 {
                    measured_w
                } else {
                    DEFAULT_WIDTH
                }
            })
            .max(1.0);

        let rast_sf = window.scale_factor().clamp(2.0, 3.0);
        let sf_hundredths = (rast_sf * 100.0).round() as u32;

        // Build/fetch 2× HiDPI row strips for all visible rows (and the active row)
        let mut row_transforms: Vec<(usize, RowTransform)> = Vec::with_capacity(9);
        for i in 0..count {
            let xf = RowTransform::compute(i, offset_now, count);
            if xf.opacity > 1e-4 || i == active_idx {
                row_transforms.push((i, xf));
            }
        }

        let mut text_font = font(theme.font_family.clone());
        text_font.weight = FontWeight::MEDIUM;

        let mut visible_strips: Vec<(RowTransform, Arc<RowStrip>)> =
            Vec::with_capacity(row_transforms.len());
        let mut active_label_w = 0.0f32;

        for (i, xf) in row_transforms {
            let model = &rows[i];
            let key = RowStripKey {
                name: model.name.clone(),
                icon_tag: model.icon.cache_tag(),
                dark: look.dark,
                active: xf.is_active,
                sf_hundredths,
            };
            let cached = state.read(cx).strip_cache.get(&key).cloned();
            let strip = if let Some(hit) = cached {
                hit
            } else {
                let run = TextRun {
                    len: model.name.len(),
                    font: text_font.clone(),
                    color: Hsla::black(),
                    ..Default::default()
                };
                let shaped = window.text_system().shape_line(
                    model.name.clone(),
                    px(FONT_SIZE),
                    &[run],
                    None,
                );
                let built = rasterize_row_strip(&model.icon, &shaped, &look, xf.is_active, rast_sf);
                state.update(cx, |s, _| {
                    if s.strip_cache.len() > 64 {
                        s.strip_cache.clear();
                    }
                    s.strip_cache.insert(key, built.clone());
                });
                built
            };

            if i == active_idx {
                active_label_w = strip.label_w;
            }
            if xf.opacity > 1e-4 {
                visible_strips.push((xf, strip));
            }
        }

        let target_pill_w = (active_label_w + PILL_PAD_X).clamp(48.0, container_w);
        let (pill_w, pill_animating) = state.update(cx, |s, _| {
            let next = if frozen || reduce_motion || pinned_offset.is_some() {
                target_pill_w
            } else if let Some(cur) = s.pill_w {
                let alpha = 1.0 - (-dt_secs * 14.0).exp();
                let eased = cur + (target_pill_w - cur) * alpha;
                if (eased - target_pill_w).abs() < 0.25 {
                    target_pill_w
                } else {
                    eased
                }
            } else {
                target_pill_w
            };
            s.pill_w = Some(next);
            (next, (next - target_pill_w).abs() > 0.25)
        });

        if !frozen && !reduce_motion && (spring_active || pill_animating) {
            window.request_animation_frame();
        }

        #[cfg(test)]
        {
            if let Some(m) = rows.get(active_idx) {
                LAST_ACTIVE_MODEL.with(|slot| *slot.borrow_mut() = m.name.to_string());
            }
            LAST_PILL_WIDTH.set(pill_w);
            LAST_OFFSET.set(offset_now);
            LAST_ROW_COUNT.set(count);
        }

        // Composite 2× HiDPI 3D cylinder stage image (cached per offset/width/theme)
        let stage_key = StageCacheKey {
            offset_milli: (offset_now * 1000.0).round() as i32,
            width_tenths: (container_w * 10.0).round() as u32,
            dark: look.dark,
            sf_hundredths,
            models_hash: hash_models(&rows),
            count,
        };

        let stage_img = state.update(cx, |s, _| {
            if let Some((k, ref im)) = s.stage_cache
                && k == stage_key
            {
                return Some(im.clone());
            }
            let built = render_wheel_stage(&visible_strips, container_w, rast_sf)?;
            s.stage_cache = Some((stage_key, built.clone()));
            Some(built)
        });

        let snap_immediately = frozen || reduce_motion;

        // Interaction closures
        let st_hov = state.clone();
        let st_down = state.clone();
        let st_move = state.clone();
        let st_up = state.clone();
        let st_wheel = state.clone();
        let st_key = state.clone();
        let st_measure = state.clone();
        let st_notify = state.clone();
        let fh_down = focus_handle.clone();
        let explicit_w = self.width;

        let pill_el = div()
            .absolute()
            .left(px((container_w - pill_w) * 0.5))
            .top(px(STAGE_CY - PILL_HEIGHT * 0.5))
            .w(px(pill_w))
            .h(px(PILL_HEIGHT))
            .rounded(px(PILL_RADIUS))
            .bg(look.fill);

        let mut root = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(self.label)
            .track_focus(&focus_handle)
            .test_support()
            .relative()
            .when_some(self.width, |d, w| d.w(w))
            .when(self.width.is_none(), |d| d.w_full())
            .h(px(STAGE_H))
            .overflow_hidden()
            .cursor(if is_dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .on_hover(move |over, _, cx| {
                st_hov.update(cx, |s, cx| {
                    if s.hovered != *over {
                        s.hovered = *over;
                        if *over {
                            s.hold_task = None;
                        }
                        cx.notify();
                    }
                });
            })
            .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                fh_down.focus(window, cx);
                let cur_y = ev.position.y.as_f32();
                st_down.update(cx, |s, cx| {
                    s.hold_task = None;
                    s.animating = false;
                    s.vel = 0.0;
                    s.drag = Some(DragSession {
                        start_y: cur_y,
                        drag_offset: s.offset,
                        last_y: cur_y,
                        last_t: Instant::now(),
                        vel: 0.0,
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
                    let cur_y = ev.position.y.as_f32();
                    let raw = d.drag_offset + (d.start_y - cur_y) / ROW;
                    let next = apply_detent(raw);
                    let dt = now
                        .saturating_duration_since(d.last_t)
                        .as_secs_f32()
                        .max(0.008);
                    let instant = ((d.last_y - cur_y) / ROW / dt).clamp(-20.0, 20.0);
                    d.vel = d.vel * 0.6 + instant * 0.4;
                    d.last_y = cur_y;
                    d.last_t = now;
                    s.offset = next;
                    cx.notify();
                });
            })
            .on_mouse_up(MouseButton::Left, move |_: &MouseUpEvent, _, cx| {
                st_up.update(cx, |s, cx| {
                    let Some(d) = s.drag.take() else {
                        return;
                    };
                    let idle = Instant::now()
                        .saturating_duration_since(d.last_t)
                        .as_secs_f32();
                    let release_vel = if idle > 0.08 { 0.0 } else { d.vel };
                    let target = (s.offset + release_vel * 0.22).round();
                    s.target = target;
                    if snap_immediately {
                        s.offset = target;
                        s.vel = 0.0;
                        s.animating = false;
                    } else {
                        s.vel = release_vel.clamp(-20.0, 20.0);
                        s.spring = SNAP_SPRING;
                        s.animating = true;
                        s.last_tick = Instant::now();
                    }
                    cx.notify();
                });
            })
            .on_scroll(move |ev: &ScrollEvent, _, cx| {
                let dy = ev.delta.pixel_delta(px(20.0)).y.as_f32();
                if dy.abs() < 0.5 {
                    return;
                }
                let step = st_wheel.update(cx, |s, _| {
                    s.wheel_accum -= dy;
                    if s.wheel_accum.abs() >= ROW {
                        let dir = if s.wheel_accum > 0.0 { 1.0 } else { -1.0 };
                        s.wheel_accum = 0.0;
                        Some(dir)
                    } else {
                        None
                    }
                });
                if let Some(dir) = step {
                    cx.stop_propagation();
                    st_wheel.update(cx, |s, cx| {
                        s.hold_task = None;
                        let target = s.offset.round() + dir;
                        s.target = target;
                        if snap_immediately {
                            s.offset = target;
                            s.vel = 0.0;
                            s.animating = false;
                        } else {
                            s.spring = SNAP_SPRING;
                            s.animating = true;
                            s.last_tick = Instant::now();
                        }
                        cx.notify();
                    });
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, _, cx| {
                let dir = match ev.keystroke.key.as_str() {
                    "up" => -1.0,
                    "down" => 1.0,
                    _ => return,
                };
                cx.stop_propagation();
                st_key.update(cx, |s, cx| {
                    s.hold_task = None;
                    let target = s.offset.round() + dir;
                    s.target = target;
                    if snap_immediately {
                        s.offset = target;
                        s.vel = 0.0;
                        s.animating = false;
                    } else {
                        s.spring = SNAP_SPRING;
                        s.animating = true;
                        s.last_tick = Instant::now();
                    }
                    cx.notify();
                });
            });

        if explicit_w.is_none() {
            root = root.child(
                canvas(
                    move |bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App| {
                        let w = bounds.size.width;
                        let s = st_measure.read(cx);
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
            );
        }

        root = root.child(pill_el);

        if let Some(im) = stage_img {
            root = root.child(
                img(im)
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Fill),
            );
        }

        root
    }
}
