//! riff-uiux `ThinkingLoader`: compact AI working pill (or plain inline status)
//! with an eight-ray fading spinner, phase progression, shimmering text sweep,
//! and completion checkmark with elapsed duration formatting.

mod style;
#[cfg(test)]
mod tests;

use std::f32::consts::TAU;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ContentMask, Context, ElementId, Entity, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, PathBuilder, Pixels, Point,
    RenderOnce, Role, ShapedLine, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    TextRun, Window, canvas, div, font, point, px,
};

use crate::theme::RiffTheme;
use style::{Look, Metrics};
pub use style::{ThinkingLoaderSize, ThinkingLoaderVariant};

const DEFAULT_PHASES: &[&str] = &[
    "Thinking",
    "Searching the web",
    "Reading sources",
    "Writing response",
];
const RAY_PERIOD_MS: f32 = 800.;
const SWEEP_PERIOD_MS: f32 = 1800.;
const MIN_RAY_OPACITY: f32 = 0.18;

pub type DoneLabelFn = Rc<dyn Fn(u64) -> String + 'static>;

/// Label shown once [`ThinkingLoader`] finishes.
#[derive(Clone)]
pub enum DoneLabel {
    Static(SharedString),
    Format(DoneLabelFn),
}

impl Default for DoneLabel {
    fn default() -> Self {
        Self::Format(Rc::new(|s| format!("Thought for {}", format_took(s))))
    }
}

impl From<&str> for DoneLabel {
    fn from(s: &str) -> Self {
        Self::Static(s.to_owned().into())
    }
}

impl From<String> for DoneLabel {
    fn from(s: String) -> Self {
        Self::Static(s.into())
    }
}

impl From<SharedString> for DoneLabel {
    fn from(s: SharedString) -> Self {
        Self::Static(s)
    }
}

/// Formats elapsed seconds matching riff-uiux's `took(s)`:
/// `4s`, `1m 15s`, `2h 05m`, `3d 4h`.
pub fn format_took(seconds: u64) -> String {
    if seconds < 60 {
        return format!("{seconds}s");
    }
    let m = seconds / 60;
    if m < 60 {
        return format!("{m}m {}s", seconds % 60);
    }
    let h = m / 60;
    if h < 24 {
        format!("{h}h {:02}m", m % 60)
    } else {
        format!("{}d {}h", h / 24, h % 24)
    }
}

/// Visual state overrides for stories and tests.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThinkingLoaderPin {
    pub freeze: Option<Duration>,
    pub elapsed_secs: Option<u64>,
}

struct LoaderState {
    started: Instant,
    step: usize,
    finished_secs: Option<u64>,
    last_interval_ms: u64,
    last_phase_count: usize,
    last_loop: bool,
    last_controlled: bool,
    _timer: Option<Task<()>>,
}

impl LoaderState {
    fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            started: Instant::now(),
            step: 0,
            finished_secs: None,
            last_interval_ms: 0,
            last_phase_count: 0,
            last_loop: false,
            last_controlled: false,
            _timer: None,
        }
    }

    fn sync(
        &mut self,
        done: bool,
        controlled: bool,
        phase_count: usize,
        interval_ms: u64,
        loop_phases: bool,
        cx: &mut Context<Self>,
    ) {
        if done && self.finished_secs.is_none() {
            let secs = self.started.elapsed().as_secs().max(1);
            self.finished_secs = Some(secs);
            self._timer = None;
        } else if !done && self.finished_secs.is_some() {
            self.finished_secs = None;
            self.started = Instant::now();
            self.step = 0;
        }

        let need_timer = !done && !controlled && phase_count >= 2;
        let params_changed = self.last_interval_ms != interval_ms
            || self.last_phase_count != phase_count
            || self.last_loop != loop_phases
            || self.last_controlled != controlled;

        if !need_timer {
            self._timer = None;
        } else if self._timer.is_none() || params_changed {
            self.last_interval_ms = interval_ms;
            self.last_phase_count = phase_count;
            self.last_loop = loop_phases;
            self.last_controlled = controlled;
            let dur = Duration::from_millis(interval_ms);
            self._timer = Some(cx.spawn(async move |weak, cx| {
                loop {
                    cx.background_executor().timer(dur).await;
                    let keep_going = weak
                        .update(cx, |this, cx| {
                            if this.step + 1 < phase_count {
                                this.step += 1;
                                cx.notify();
                                true
                            } else if loop_phases {
                                this.step = 0;
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if !keep_going {
                        break;
                    }
                }
            }));
        }
    }
}

/// Compact AI working pill / inline status matching riff-uiux's `ThinkingLoader`.
#[derive(IntoElement)]
pub struct ThinkingLoader {
    id: ElementId,
    phases: Vec<SharedString>,
    interval_ms: u64,
    phase: Option<usize>,
    loop_phases: bool,
    done: bool,
    done_label: DoneLabel,
    size: ThinkingLoaderSize,
    variant: ThinkingLoaderVariant,
    pin: ThinkingLoaderPin,
}

impl ThinkingLoader {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            phases: DEFAULT_PHASES.iter().map(|s| (*s).into()).collect(),
            interval_ms: 2200,
            phase: None,
            loop_phases: false,
            done: false,
            done_label: DoneLabel::default(),
            size: ThinkingLoaderSize::Md,
            variant: ThinkingLoaderVariant::Pill,
            pin: ThinkingLoaderPin::default(),
        }
    }

    pub fn phases(mut self, phases: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        let list: Vec<SharedString> = phases.into_iter().map(Into::into).collect();
        self.phases = if list.is_empty() {
            vec![DEFAULT_PHASES[0].into()]
        } else {
            list
        };
        self
    }

    pub fn interval_ms(mut self, ms: u64) -> Self {
        self.interval_ms = ms.max(200);
        self
    }

    pub fn phase(mut self, index: usize) -> Self {
        self.phase = Some(index);
        self
    }

    pub fn loop_phases(mut self, loop_phases: bool) -> Self {
        self.loop_phases = loop_phases;
        self
    }

    pub fn done(mut self, done: bool) -> Self {
        self.done = done;
        self
    }

    pub fn done_label(mut self, label: impl Into<DoneLabel>) -> Self {
        self.done_label = label.into();
        self
    }

    pub fn size(mut self, size: ThinkingLoaderSize) -> Self {
        self.size = size;
        self
    }

    pub fn sm(self) -> Self {
        self.size(ThinkingLoaderSize::Sm)
    }

    pub fn variant(mut self, variant: ThinkingLoaderVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn plain(self) -> Self {
        self.variant(ThinkingLoaderVariant::Plain)
    }

    pub fn pin(mut self, pin: ThinkingLoaderPin) -> Self {
        self.pin = pin;
        self
    }
}

pub(crate) fn ray_opacity(ray_index: usize, elapsed_ms: f32, reduce_motion: bool) -> f32 {
    if reduce_motion {
        return 0.6;
    }
    // CSS: animation-delay: (i - 8) * 100ms, 800ms linear infinite: 1 -> 0.18
    let delay = (ray_index as f32 - 8.) * 100.;
    let phase = (elapsed_ms - delay).rem_euclid(RAY_PERIOD_MS) / RAY_PERIOD_MS;
    1. - (1. - MIN_RAY_OPACITY) * phase
}

impl RenderOnce for ThinkingLoader {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let look = Look::from_theme(theme);
        let metrics = Metrics::of(self.size);
        let font_family = theme.font_family.clone();
        let reduce_motion = cx.reduce_motion();

        let state: Entity<LoaderState> =
            window.use_keyed_state(self.id.clone(), cx, |_, cx| LoaderState::new(cx));

        let controlled = self.phase.is_some();
        state.update(cx, |s, cx| {
            s.sync(
                self.done,
                controlled,
                self.phases.len(),
                self.interval_ms,
                self.loop_phases,
                cx,
            );
        });

        let (started, step, finished_secs) = {
            let s = state.read(cx);
            (s.started, s.step, s.finished_secs)
        };

        let elapsed_secs = self
            .pin
            .elapsed_secs
            .or(finished_secs)
            .unwrap_or_else(|| started.elapsed().as_secs().max(1));

        let phase_idx = self
            .phase
            .unwrap_or(step)
            .min(self.phases.len().saturating_sub(1));

        let label: SharedString = if self.done {
            match &self.done_label {
                DoneLabel::Static(s) => s.clone(),
                DoneLabel::Format(f) => f(elapsed_secs).into(),
            }
        } else {
            self.phases[phase_idx].clone()
        };

        let anim_ms = self
            .pin
            .freeze
            .map(|d| d.as_secs_f32() * 1000.)
            .unwrap_or_else(|| started.elapsed().as_secs_f32() * 1000.);

        if !self.done && self.pin.freeze.is_none() && !reduce_motion {
            window.request_animation_frame();
        }

        let icon_el = if self.done {
            check_el(metrics.icon_size, look.done)
        } else {
            spinner_rays_el(metrics.icon_size, look.ray, anim_ms, reduce_motion)
        };

        let label_color = if self.done { look.ink } else { look.text };
        let sweep_frac = if !self.done && !reduce_motion {
            Some(anim_ms.rem_euclid(SWEEP_PERIOD_MS) / SWEEP_PERIOD_MS)
        } else {
            None
        };

        let label_el = shimmer_text_el(
            label.clone(),
            font_family.clone(),
            metrics.font_size,
            metrics.line_height,
            FontWeight(450.),
            metrics.letter_spacing,
            label_color,
            look.shine,
            sweep_frac,
            window,
        );

        let mut root = div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(label)
            .flex()
            .flex_row()
            .items_center()
            .gap(metrics.gap)
            .h(metrics.height)
            .font_family(font_family)
            .child(icon_el)
            .child(label_el);

        if self.variant == ThinkingLoaderVariant::Pill {
            root = root
                .pl(metrics.pad_left)
                .pr(metrics.pad_right)
                .rounded(px(999.))
                .bg(look.bg)
                .shadow(look.shadow);
        }

        root
    }
}

fn spinner_rays_el(size: Pixels, color: Hsla, anim_ms: f32, reduce_motion: bool) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let cx = f32::from(bounds.left()) + 8. * s;
            let cy = f32::from(bounds.top()) + 8. * s;
            let r_outer = (8. - 1.75) * s;
            let r_inner = (8. - 4.75) * s;
            for i in 0..8 {
                let angle = (i as f32 / 8.) * TAU;
                // Rotate (0, -r) clockwise by angle: (sin(a)*r, -cos(a)*r)
                let (sa, ca) = angle.sin_cos();
                let p0 = point(px(cx + sa * r_outer), px(cy - ca * r_outer));
                let p1 = point(px(cx + sa * r_inner), px(cy - ca * r_inner));
                let alpha = ray_opacity(i, anim_ms, reduce_motion);
                let mut pb = PathBuilder::stroke(px(1.6 * s));
                pb.move_to(p0);
                pb.line_to(p1);
                if let Ok(path) = pb.build() {
                    window.paint_path(path, color.opacity(alpha));
                }
            }
        },
    )
    .flex_none()
    .size(size)
    .into_any_element()
}

fn check_el(size: Pixels, color: Hsla) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, (), window, _| {
            let s = f32::from(bounds.size.width) / 16.;
            let p =
                |x: f32, y: f32| -> Point<Pixels> { bounds.origin + point(px(x * s), px(y * s)) };
            let mut pb = PathBuilder::stroke(px(1.8 * s));
            pb.move_to(p(3.5, 8.4));
            pb.line_to(p(6.6, 11.3));
            pb.line_to(p(12.5, 4.9));
            if let Ok(path) = pb.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(size)
    .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn shimmer_text_el(
    text: SharedString,
    font_family: SharedString,
    font_size: Pixels,
    line_height: Pixels,
    weight: FontWeight,
    letter_spacing: Pixels,
    color: Hsla,
    shine: Hsla,
    sweep_frac: Option<f32>,
    window: &mut Window,
) -> AnyElement {
    let mut f = font(font_family);
    f.weight = weight;
    let run = TextRun {
        len: text.len(),
        font: f,
        color,
        ..Default::default()
    };
    let line: Arc<ShapedLine> = Arc::new(window.text_system().shape_line(
        text,
        font_size,
        &[run],
        None,
    ));
    let glyph_count: usize = line.runs.iter().map(|r| r.glyphs.len()).sum();
    // Matches `const full = c.scrollWidth + 1` in thinking-loader.tsx
    let total_w = (line.width + letter_spacing * glyph_count as f32).max(px(0.)) + px(1.);

    div()
        .flex_none()
        .w(total_w)
        .h(line_height)
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let ascent = line.ascent.round();
                    let descent = line.descent.round();
                    let box_h = ascent + descent;
                    let baseline = bounds.top() + (bounds.size.height - box_h) * 0.5 + ascent;
                    let sf = window.scale_factor();
                    let snapped = px((f32::from(baseline) * sf + 0.5).floor() / sf);
                    let origin = point(bounds.left(), snapped);

                    let paint_glyphs = |col: Hsla, window: &mut Window| {
                        let mut idx = 0usize;
                        for run in &line.runs {
                            for glyph in &run.glyphs {
                                let pos = origin
                                    + glyph.position
                                    + point(letter_spacing * idx as f32, px(0.));
                                if !glyph.is_emoji {
                                    let _ = window.paint_glyph(
                                        pos,
                                        run.font_id,
                                        glyph.id,
                                        font_size,
                                        col,
                                    );
                                }
                                idx += 1;
                            }
                        }
                    };

                    paint_glyphs(color, window);

                    if let Some(u) = sweep_frac {
                        // CSS 300% wide gradient sweeping 100% -> 0%: center moves -0.5W -> +1.5W
                        let w = bounds.size.width;
                        let center = bounds.left() + w * (-0.5 + 2.0 * u);
                        let half_w = w * 0.36;
                        const LAYERS: usize = 12;
                        for layer in 0..LAYERS {
                            let reached = |k: usize| shine.a * k as f32 / LAYERS as f32;
                            let alpha =
                                1. - (1. - reached(layer + 1)) / (1. - reached(layer)).max(1e-6);
                            let col = Hsla { a: alpha, ..shine };
                            let hw = half_w * (1. - layer as f32 / LAYERS as f32);
                            let left = (center - hw).max(bounds.left());
                            let right = (center + hw).min(bounds.right());
                            if right <= left {
                                continue;
                            }
                            let band = Bounds::from_corners(
                                point(left, bounds.top()),
                                point(right, bounds.bottom()),
                            );
                            window.with_content_mask(Some(ContentMask { bounds: band }), |win| {
                                paint_glyphs(col, win);
                            });
                        }
                    }
                },
            )
            .size_full(),
        )
        .into_any_element()
}
