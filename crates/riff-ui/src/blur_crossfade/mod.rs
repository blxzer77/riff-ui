//! riff-uiux `BlurCrossfade`: crossfades between two states of content through
//! a subtle blur while smoothly morphing the container height (or both width
//! and height). When at rest, renders only the current layer cleanly with no
//! `overflow: hidden` so child shadows and focus rings are never clipped.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::fmt;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::{
    AnyElement, App, Bounds, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div,
    prelude::FluentBuilder as _, px, size,
};

use crate::paint::layer_alpha;
use crate::theme::RiffTheme;
pub use style::{BlurCrossfadeAs, BlurCrossfadeMorph, CrossfadeFrame};
use style::{DEFAULT_BLUR_PX, DEFAULT_DURATION, blur_samples, eval_frame};

/// Reusable builder for crossfaded content so both outgoing and incoming layers
/// (plus multi-sample blur taps) can be rendered during a transition.
pub type ContentBuilder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement + 'static>;

/// Deterministic state override for stories and tests.
#[derive(Clone, Default)]
pub struct BlurCrossfadePin {
    /// Pins transition progress in `0.0..=1.0` (`< 1.0` holds mid-swap busy state).
    pub progress: Option<f32>,
    /// Optional outgoing layer rendered alongside the current layer while pinned.
    pub outgoing: Option<ContentBuilder>,
    /// Optional previous box size `(width, height)` in pixels for morph interpolation.
    pub from_size: Option<(f32, f32)>,
}

impl fmt::Debug for BlurCrossfadePin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BlurCrossfadePin")
            .field("progress", &self.progress)
            .field("has_outgoing", &self.outgoing.is_some())
            .field("from_size", &self.from_size)
            .finish()
    }
}

enum ContentSlot {
    Builder(ContentBuilder),
    Element(AnyElement),
}

struct CrossfadeState {
    initialized: bool,
    current_key: SharedString,
    current_builder: Option<ContentBuilder>,
    outgoing_builder: Option<ContentBuilder>,
    swap_started: Option<Instant>,
    from_size: Size<Pixels>,
    last_size: Cell<Size<Pixels>>,
    to_size: Cell<Size<Pixels>>,
}

impl CrossfadeState {
    fn new() -> Self {
        Self {
            initialized: false,
            current_key: SharedString::default(),
            current_builder: None,
            outgoing_builder: None,
            swap_started: None,
            from_size: Size::default(),
            last_size: Cell::new(Size::default()),
            to_size: Cell::new(Size::default()),
        }
    }

    fn current_live_size(&self, duration: Duration, ease: &gpui_kit::base::Easing) -> Size<Pixels> {
        if let Some(started) = self.swap_started
            && !duration.is_zero()
        {
            let p = (started.elapsed().as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0);
            let t = ease.sample(p);
            let to = self.to_size.get();
            if self.from_size.width > px(0.)
                && to.width > px(0.)
                && self.from_size.height > px(0.)
                && to.height > px(0.)
            {
                return size(
                    px(self.from_size.width.as_f32()
                        + (to.width.as_f32() - self.from_size.width.as_f32()) * t),
                    px(self.from_size.height.as_f32()
                        + (to.height.as_f32() - self.from_size.height.as_f32()) * t),
                );
            }
        }
        self.last_size.get()
    }

    fn sync_key(
        &mut self,
        key: &SharedString,
        next_builder: Option<ContentBuilder>,
        duration: Duration,
        instant: bool,
        ease: &gpui_kit::base::Easing,
    ) {
        if !self.initialized {
            self.initialized = true;
            self.current_key = key.clone();
            self.current_builder = next_builder;
            return;
        }

        if self.current_key != *key {
            if instant || duration.is_zero() {
                self.current_key = key.clone();
                self.current_builder = next_builder;
                self.outgoing_builder = None;
                self.swap_started = None;
                self.from_size = Size::default();
            } else {
                // Rapid key changes keep only the latest leaving copy and current content.
                self.from_size = self.current_live_size(duration, ease);
                self.outgoing_builder = self.current_builder.take();
                self.current_key = key.clone();
                self.current_builder = next_builder;
                self.to_size.set(Size::default());
                self.swap_started = Some(Instant::now());
            }
        } else if next_builder.is_some() {
            self.current_builder = next_builder;
        }
    }
}

/// Blur crossfade transition container matching riff-uiux `BlurCrossfade`.
///
/// Use [`BlurCrossfade::content`] when you want full dual-layer outgoing +
/// incoming blur crossfades on key changes; [`BlurCrossfade::text`] provides a
/// shorthand for text values, and [`BlurCrossfade::child`] accepts any single-use
/// element (morphing box size and animating the incoming layer).
#[derive(IntoElement)]
pub struct BlurCrossfade {
    id: ElementId,
    content_key: SharedString,
    content: Option<ContentSlot>,
    duration: Duration,
    blur: Pixels,
    morph: BlurCrossfadeMorph,
    as_el: BlurCrossfadeAs,
    accessibility_label: Option<SharedString>,
    reduce_motion: bool,
    pin: Option<BlurCrossfadePin>,
}

impl BlurCrossfade {
    pub fn new(id: impl Into<ElementId>, content_key: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            content_key: content_key.into(),
            content: None,
            duration: DEFAULT_DURATION,
            blur: px(DEFAULT_BLUR_PX),
            morph: BlurCrossfadeMorph::default(),
            as_el: BlurCrossfadeAs::default(),
            accessibility_label: None,
            reduce_motion: false,
            pin: None,
        }
    }

    /// Reusable builder for the current key's content. Cached automatically so
    /// the previous key renders as the outgoing blurred layer during swaps.
    pub fn content(
        mut self,
        builder: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        self.content = Some(ContentSlot::Builder(Rc::new(builder)));
        self
    }

    /// Convenience for plain text content that crossfades cleanly on key change.
    pub fn text(mut self, text: impl Into<SharedString>) -> Self {
        let text: SharedString = text.into();
        self.content = Some(ContentSlot::Builder(Rc::new(move |_, _| {
            div().child(text.clone()).into_any_element()
        })));
        self
    }

    /// Single-use child element for the current key.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.content = Some(ContentSlot::Element(child.into_any_element()));
        self
    }

    /// Crossfade duration (defaults to `420ms`). `Duration::ZERO` swaps instantly.
    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = duration;
        self
    }

    /// Crossfade duration in milliseconds (defaults to `420`). `0` swaps instantly.
    pub fn duration_ms(mut self, ms: u64) -> Self {
        self.duration = Duration::from_millis(ms);
        self
    }

    /// Maximum blur radius at the outer ends of the fade (defaults to `10px`).
    pub fn blur(mut self, blur: Pixels) -> Self {
        self.blur = blur.max(px(0.));
        self
    }

    /// Dimension morph mode (`Height` default, `Both` inline-block, or `None`).
    pub fn morph(mut self, morph: BlurCrossfadeMorph) -> Self {
        self.morph = morph;
        self
    }

    /// Semantic container kind (`Div` default, or `Span`).
    pub fn as_element(mut self, as_el: BlurCrossfadeAs) -> Self {
        self.as_el = as_el;
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    #[doc(hidden)]
    pub fn pin(mut self, pin: BlurCrossfadePin) -> Self {
        self.pin = Some(pin);
        self
    }
}

struct BlurredLayerSpec<'a> {
    root_id: &'a ElementId,
    prefix: &'a str,
    opacity: f32,
    blur_px: f32,
    scale: f32,
    inline_box: bool,
}

fn render_blurred_builder(
    spec: &BlurredLayerSpec<'_>,
    builder: &ContentBuilder,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let taps = blur_samples(spec.blur_px);
    if taps.len() == 1 {
        let mut wrap = div()
            .id(ElementId::from((
                spec.root_id.clone(),
                format!("{}-base", spec.prefix),
            )))
            .opacity(spec.opacity)
            .child(builder(window, cx));
        if spec.inline_box {
            wrap = wrap.flex_none();
        }
        return wrap.into_any_element();
    }

    // Subtle radial stretch reflecting the 0.98..1.02 scale curve alongside blur.
    let scale_gain = 1.0 + (spec.scale - 1.0) * 6.0;
    let center_alpha = layer_alpha(spec.opacity, taps[0].weight);

    let mut host = div().relative();
    if spec.inline_box {
        host = host.flex_none();
    }

    for (idx, tap) in taps.iter().enumerate().skip(1) {
        let tap_alpha = layer_alpha(spec.opacity, tap.weight);
        if tap_alpha <= 0.002 {
            continue;
        }
        let dx = tap.dx * scale_gain;
        let dy = tap.dy * scale_gain;
        host = host.child(
            div()
                .id(ElementId::from((
                    spec.root_id.clone(),
                    format!("{}-tap-{idx}", spec.prefix),
                )))
                .absolute()
                .left(px(dx))
                .top(px(dy))
                .when(!spec.inline_box, |d| d.w_full())
                .opacity(tap_alpha)
                .child(builder(window, cx)),
        );
    }

    // Primary in-flow copy sits last on top so layout width/height stays exact.
    host = host.child(
        div()
            .id(ElementId::from((
                spec.root_id.clone(),
                format!("{}-tap-0", spec.prefix),
            )))
            .relative()
            .when(spec.inline_box, |d| d.flex_none())
            .opacity(center_alpha)
            .child(builder(window, cx)),
    );

    host.into_any_element()
}

impl RenderOnce for BlurCrossfade {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let reduce = self.reduce_motion || cx.reduce_motion();
        let inline_box =
            self.morph == BlurCrossfadeMorph::Both || self.as_el == BlurCrossfadeAs::Span;

        let state: Entity<CrossfadeState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                CrossfadeState::new()
            });

        let (incoming_builder, incoming_single) = match self.content {
            Some(ContentSlot::Builder(b)) => (Some(b), None),
            Some(ContentSlot::Element(el)) => (None, Some(el)),
            None => (None, None),
        };

        let pin = self.pin.clone();
        let blur_px = self.blur.as_f32();
        let duration = self.duration;

        let (frame, outgoing_builder, from_size, to_size, needs_raf) = state.update(cx, |s, _| {
            s.sync_key(
                &self.content_key,
                incoming_builder.clone(),
                duration,
                reduce,
                &theme.ease,
            );

            if let Some(p) = pin.as_ref().and_then(|p| p.progress) {
                let f = eval_frame(p, blur_px, &theme.ease);
                let from = pin
                    .as_ref()
                    .and_then(|p| p.from_size)
                    .map(|(w, h)| size(px(w), px(h)))
                    .unwrap_or(s.from_size);
                let out = pin
                    .as_ref()
                    .and_then(|p| p.outgoing.clone())
                    .or_else(|| s.outgoing_builder.clone());
                return (f, out, from, s.to_size.get(), false);
            }

            if let Some(started) = s.swap_started {
                if reduce || duration.is_zero() {
                    s.swap_started = None;
                    s.outgoing_builder = None;
                    return (
                        CrossfadeFrame::resting(),
                        None,
                        Size::default(),
                        Size::default(),
                        false,
                    );
                }
                let p = started.elapsed().as_secs_f32() / duration.as_secs_f32();
                if p >= 1.0 {
                    s.swap_started = None;
                    s.outgoing_builder = None;
                    let measured = s.to_size.get();
                    if measured.width > px(0.) || measured.height > px(0.) {
                        s.last_size.set(measured);
                    }
                    return (
                        CrossfadeFrame::resting(),
                        None,
                        Size::default(),
                        Size::default(),
                        false,
                    );
                }
                let f = eval_frame(p, blur_px, &theme.ease);
                (
                    f,
                    s.outgoing_builder.clone(),
                    s.from_size,
                    s.to_size.get(),
                    true,
                )
            } else {
                (
                    CrossfadeFrame::resting(),
                    None,
                    Size::default(),
                    Size::default(),
                    false,
                )
            }
        });

        if needs_raf {
            let st_raf = state.clone();
            window.on_next_frame(move |_, cx| {
                st_raf.update(cx, |_, cx| cx.notify());
            });
        }

        let mut root = div()
            .id(self.id.clone())
            .when(matches!(self.as_el, BlurCrossfadeAs::Span), |d| {
                d.role(Role::Label)
            })
            .when_some(self.accessibility_label, |d, lbl| d.aria_label(lbl))
            .test_support()
            .relative()
            .when(inline_box, |d| d.flex_none())
            .when(!inline_box, |d| d.min_w_0());

        // Resting state: NO overflow_hidden so shadows & focus rings stay intact.
        if !frame.busy {
            let st_measure = state.clone();
            let inner = match (incoming_builder, incoming_single) {
                (Some(b), _) => Some(b(window, cx)),
                (None, Some(el)) => Some(el),
                (None, None) => None,
            };
            return root
                .when_some(inner, |d, el| d.child(el))
                .child(
                    canvas(
                        move |bounds: Bounds<Pixels>, _, cx| {
                            let s = st_measure.read(cx);
                            if bounds.size != s.last_size.get() {
                                s.last_size.set(bounds.size);
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                )
                .into_any_element();
        }

        // Active transition: lock morphed box dimensions and clip overflow.
        root = root.overflow_hidden();
        match self.morph {
            BlurCrossfadeMorph::Height => {
                if from_size.height > px(0.) && to_size.height > px(0.) {
                    let h = from_size.height.as_f32()
                        + (to_size.height.as_f32() - from_size.height.as_f32()) * frame.morph_t;
                    root = root.h(px(h.max(0.)));
                } else if from_size.height > px(0.) {
                    root = root.h(from_size.height);
                }
            }
            BlurCrossfadeMorph::Both => {
                if from_size.width > px(0.) && to_size.width > px(0.) {
                    let w = from_size.width.as_f32()
                        + (to_size.width.as_f32() - from_size.width.as_f32()) * frame.morph_t;
                    root = root.w(px(w.max(0.)));
                } else if from_size.width > px(0.) {
                    root = root.w(from_size.width);
                }
                if from_size.height > px(0.) && to_size.height > px(0.) {
                    let h = from_size.height.as_f32()
                        + (to_size.height.as_f32() - from_size.height.as_f32()) * frame.morph_t;
                    root = root.h(px(h.max(0.)));
                } else if from_size.height > px(0.) {
                    root = root.h(from_size.height);
                }
            }
            BlurCrossfadeMorph::None => {}
        }

        // Incoming layer (measured at its natural size inside the morphing container).
        let st_to = state.clone();
        let incoming_content = if let Some(builder) = &incoming_builder {
            Some(render_blurred_builder(
                &BlurredLayerSpec {
                    root_id: &self.id,
                    prefix: "in",
                    opacity: frame.in_opacity,
                    blur_px: frame.in_blur,
                    scale: frame.in_scale,
                    inline_box,
                },
                builder,
                window,
                cx,
            ))
        } else {
            incoming_single.map(|el| div().opacity(frame.in_opacity).child(el).into_any_element())
        };

        let incoming_wrap = div()
            .relative()
            .when(inline_box, |d| d.flex_none())
            .when_some(incoming_content, |d, el| d.child(el))
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let s = st_to.read(cx);
                        if bounds.size != s.to_size.get() {
                            s.to_size.set(bounds.size);
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            );
        root = root.child(incoming_wrap);

        // Outgoing layer (aria-hidden / non-interactive overlay, fades over 0.8 * duration).
        if let Some(out_builder) = &outgoing_builder
            && frame.out_opacity > 0.002
        {
            let out_el = render_blurred_builder(
                &BlurredLayerSpec {
                    root_id: &self.id,
                    prefix: "out",
                    opacity: frame.out_opacity,
                    blur_px: frame.out_blur,
                    scale: frame.out_scale,
                    inline_box,
                },
                out_builder,
                window,
                cx,
            );
            root = root.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .when(!inline_box, |d| d.w_full())
                    .child(out_el),
            );
        }

        root.into_any_element()
    }
}
