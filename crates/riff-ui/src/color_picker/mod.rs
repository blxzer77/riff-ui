//! riff-uiux `ColorPicker` & `ColorPickerPanel`: checkerboard swatch button opening an HSVA
//! color card (saturation/brightness area, hue slider, optional alpha slider, hex/`rgb()` input,
//! and circular preset swatches), plus standalone panel mode.

mod style;
#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::base::LayoutDirection;
use gpui_kit::base::input::{Input, InputAccessibility, InputEditorStyle, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, AvailableSpace, Bounds, Context, Corners, CursorStyle,
    DispatchPhase, Element, ElementId, Entity, FocusHandle, Focusable as _, FontWeight,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, InteractiveElement as _,
    IntoElement, KeyDownEvent, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Pixels, RenderOnce, Rgba, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Subscription, Window, canvas, div, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder as _, px, quad, size,
};

use crate::overlay::{self, OverlayAlign, OverlaySide, PlaceOptions};
use crate::paint::{self, Fill, Scale, tabular_figures};
use crate::theme::{RiffTheme, css_shadow};
pub use style::ColorPickerSize;
use style::{
    AREA_HEIGHT, ColorPickerLook, ColorTriggerMetrics, DRIFT, ENTER_DURATION, PANEL_WIDTH,
    PRESET_SIZE, SLIDER_HEIGHT, VIEWPORT_MARGIN,
};

const FALLBACK_COLOR: &str = "#0190fe";

/// RGBA byte triplet + `[0, 1]` alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: f32,
}

/// HSVA color representation used internally by the picker (`h`: `0..=360`, `s,v,a`: `0..=1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HsvaColor {
    pub h: f32,
    pub s: f32,
    pub v: f32,
    pub a: f32,
}

impl From<RgbaColor> for Hsla {
    fn from(c: RgbaColor) -> Self {
        Rgba {
            r: f32::from(c.r) / 255.,
            g: f32::from(c.g) / 255.,
            b: f32::from(c.b) / 255.,
            a: c.a.clamp(0., 1.),
        }
        .into()
    }
}

/// Named or unnamed swatch preset in [`ColorPicker`] / [`ColorPickerPanel`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorPreset {
    pub value: SharedString,
    pub label: SharedString,
}

impl ColorPreset {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }

    pub fn hex(value: impl Into<SharedString>) -> Self {
        let s: SharedString = value.into();
        let label = SharedString::from(s.to_uppercase());
        Self { value: s, label }
    }
}

/// Parses `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(...)`, or `rgba(...)`.
pub fn parse_css_color(input: &str) -> Option<RgbaColor> {
    let s = input.trim().to_ascii_lowercase();
    if s.is_empty() {
        return None;
    }
    let hex_body = s.strip_prefix('#').unwrap_or(s.as_str());
    if matches!(hex_body.len(), 3 | 4 | 6 | 8) && hex_body.bytes().all(|b| b.is_ascii_hexdigit()) {
        let expanded: String = if hex_body.len() <= 4 {
            hex_body.chars().flat_map(|c| [c, c]).collect()
        } else {
            hex_body.to_owned()
        };
        let byte = |i: usize| u8::from_str_radix(&expanded[i..i + 2], 16).ok();
        let r = byte(0)?;
        let g = byte(2)?;
        let b = byte(4)?;
        let a = if expanded.len() == 8 {
            f32::from(byte(6)?) / 255.
        } else {
            1.
        };
        return Some(RgbaColor { r, g, b, a });
    }

    let inner = s
        .strip_prefix("rgba(")
        .or_else(|| s.strip_prefix("rgb("))?
        .strip_suffix(')')?;
    let parts: Vec<&str> = inner
        .split([',', '/', ' '])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let chan = |p: &str| -> Option<u8> {
        if let Some(pct) = p.strip_suffix('%') {
            let v: f32 = pct.parse().ok()?;
            Some((v * 2.55).round().clamp(0., 255.) as u8)
        } else {
            let v: f32 = p.parse().ok()?;
            Some(v.round().clamp(0., 255.) as u8)
        }
    };
    let a = if let Some(ap) = parts.get(3) {
        if let Some(pct) = ap.strip_suffix('%') {
            (pct.parse::<f32>().ok()? / 100.).clamp(0., 1.)
        } else {
            ap.parse::<f32>().ok()?.clamp(0., 1.)
        }
    } else {
        1.
    };
    Some(RgbaColor {
        r: chan(parts[0])?,
        g: chan(parts[1])?,
        b: chan(parts[2])?,
        a,
    })
}

/// Formats as lowercase `#rrggbb` or `#rrggbbaa`.
pub fn format_hex(c: RgbaColor, with_alpha: bool) -> String {
    if with_alpha && c.a < 0.999 {
        let ab = (c.a.clamp(0., 1.) * 255.).round() as u8;
        format!("#{:02x}{:02x}{:02x}{ab:02x}", c.r, c.g, c.b)
    } else {
        format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
    }
}

/// Converts [`HsvaColor`] to [`RgbaColor`].
pub fn hsva_to_rgba(c: HsvaColor) -> RgbaColor {
    let ch = |n: f32| -> u8 {
        let k = (n + c.h / 60.) % 6.;
        let f = c.v - c.v * c.s * k.min(4. - k).clamp(0., 1.);
        (f * 255.).round().clamp(0., 255.) as u8
    };
    RgbaColor {
        r: ch(5.),
        g: ch(3.),
        b: ch(1.),
        a: c.a.clamp(0., 1.),
    }
}

/// Converts [`RgbaColor`] to [`HsvaColor`], preserving `keep_h` for neutrals.
pub fn rgba_to_hsva(c: RgbaColor, keep_h: f32, alpha: bool, keep_s: f32) -> HsvaColor {
    let r = f32::from(c.r) / 255.;
    let g = f32::from(c.g) / 255.;
    let b = f32::from(c.b) / 255.;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let mut h = keep_h;
    if d > 0. {
        h = if (max - r).abs() < 1e-6 {
            ((g - b) / d) % 6.
        } else if (max - g).abs() < 1e-6 {
            (b - r) / d + 2.
        } else {
            (r - g) / d + 4.
        };
        h = (h * 60. + 360.) % 360.;
    }
    HsvaColor {
        h,
        s: if max == 0. { keep_s } else { d / max },
        v: max,
        a: if alpha { c.a } else { 1. },
    }
}

/// Pinned visual state for riff-story captures.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ColorPickerPinState {
    pub hovered: bool,
    pub focused: bool,
    pub open: bool,
}

type ColorChangeCb = Rc<dyn Fn(&str, &mut Window, &mut App)>;
type OpenChangeCb = Rc<dyn Fn(bool, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DragTarget {
    Area,
    Hue,
    Alpha,
}

struct PanelController {
    hex_input: Entity<InputState>,
    _sub: Subscription,
    area_focus: FocusHandle,
    hue_focus: FocusHandle,
    alpha_focus: FocusHandle,
    initialized: bool,
    controlled: bool,
    alpha: bool,
    hsva: HsvaColor,
    last_seen_external: SharedString,
    invalid_hex: bool,
    dragging: Option<DragTarget>,
    area_bounds: Rc<Cell<Bounds<Pixels>>>,
    hue_bounds: Rc<Cell<Bounds<Pixels>>>,
    alpha_bounds: Rc<Cell<Bounds<Pixels>>>,
    on_change: Option<ColorChangeCb>,
}

impl PanelController {
    fn set_hsva(&mut self, next: HsvaColor, window: &mut Window, cx: &mut Context<Self>) {
        self.hsva = next;
        let out = format_hex(hsva_to_rgba(next), self.alpha);
        self.invalid_hex = false;
        let upper_body = out.trim_start_matches('#').to_ascii_uppercase();
        self.hex_input.update(cx, |inp, cx| {
            inp.set_value(upper_body, window, cx);
        });
        if let Some(cb) = &self.on_change {
            cb(&out, window, cx);
        }
        cx.notify();
    }
}

/// Standalone color card (`ColorPickerPanel` in riff-uiux) usable inside settings/forms.
#[derive(IntoElement)]
pub struct ColorPickerPanel {
    id: ElementId,
    value: Option<SharedString>,
    default_value: SharedString,
    alpha: bool,
    presets: Vec<ColorPreset>,
    width: Option<Pixels>,
    accessibility_label: Option<SharedString>,
    on_value_change: Option<ColorChangeCb>,
}

impl ColorPickerPanel {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_value: SharedString::from(FALLBACK_COLOR),
            alpha: false,
            presets: Vec::new(),
            width: None,
            accessibility_label: None,
            on_value_change: None,
        }
    }

    pub fn value(mut self, hex: impl Into<SharedString>) -> Self {
        self.value = Some(hex.into());
        self
    }

    pub fn default_value(mut self, hex: impl Into<SharedString>) -> Self {
        self.default_value = hex.into();
        self
    }

    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
        self
    }

    pub fn presets(mut self, presets: impl IntoIterator<Item = ColorPreset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    pub fn w(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    pub fn on_value_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for ColorPickerPanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = ColorPickerLook::from_theme(&theme);
        let init_str = self
            .value
            .clone()
            .unwrap_or_else(|| self.default_value.clone());
        let alpha = self.alpha;

        let ctrl = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            let hex_input = cx.new(|cx| InputState::new(window, cx));
            let self_weak = cx.weak_entity();
            let sub = window.subscribe(&hex_input, cx, move |inp, ev: &InputEvent, window, cx| {
                let text = inp.read(cx).value().to_string();
                match ev {
                    InputEvent::Change => {
                        let trimmed = text.trim();
                        if (trimmed.len() == 6 || trimmed.len() == 8 || trimmed.starts_with("rgb"))
                            && let Some(parsed) = parse_css_color(trimmed)
                        {
                            _ = self_weak.update(cx, |this: &mut PanelController, cx| {
                                let hsv =
                                    rgba_to_hsva(parsed, this.hsva.h, this.alpha, this.hsva.s);
                                this.hsva = hsv;
                                this.invalid_hex = false;
                                let out = format_hex(hsva_to_rgba(hsv), this.alpha);
                                if let Some(cb) = &this.on_change {
                                    cb(&out, window, cx);
                                }
                                cx.notify();
                            });
                        }
                    }
                    InputEvent::PressEnter { .. } => {
                        _ = self_weak.update(cx, |this, cx| {
                            if let Some(parsed) = parse_css_color(&text) {
                                let hsv =
                                    rgba_to_hsva(parsed, this.hsva.h, this.alpha, this.hsva.s);
                                this.set_hsva(hsv, window, cx);
                            } else {
                                this.invalid_hex = true;
                                cx.notify();
                            }
                        });
                    }
                    InputEvent::Blur => {
                        _ = self_weak.update(cx, |this, cx| {
                            let cur = format_hex(hsva_to_rgba(this.hsva), this.alpha);
                            this.invalid_hex = false;
                            let upper = cur.trim_start_matches('#').to_ascii_uppercase();
                            this.hex_input
                                .update(cx, |i, cx| i.set_value(upper, window, cx));
                            cx.notify();
                        });
                    }
                    _ => {}
                }
            });
            let init_rgba = parse_css_color(&init_str)
                .unwrap_or_else(|| parse_css_color(FALLBACK_COLOR).unwrap());
            PanelController {
                hex_input,
                _sub: sub,
                area_focus: cx.focus_handle().tab_stop(true),
                hue_focus: cx.focus_handle().tab_stop(true),
                alpha_focus: cx.focus_handle().tab_stop(true),
                initialized: false,
                controlled: false,
                alpha,
                hsva: rgba_to_hsva(init_rgba, 210., alpha, 0.),
                last_seen_external: init_str.clone(),
                invalid_hex: false,
                dragging: None,
                area_bounds: Rc::new(Cell::new(Bounds::default())),
                hue_bounds: Rc::new(Cell::new(Bounds::default())),
                alpha_bounds: Rc::new(Cell::new(Bounds::default())),
                on_change: None,
            }
        });

        let controlled_val = self.value.clone();
        let on_cb = self.on_value_change.clone();
        let (
            hex_input,
            area_focus,
            hue_focus,
            alpha_focus,
            hsva,
            invalid_hex,
            dragging,
            area_bounds_cell,
            hue_bounds_cell,
            alpha_bounds_cell,
        ) = ctrl.update(cx, |this, cx| {
            this.controlled = controlled_val.is_some();
            this.alpha = alpha;
            this.on_change = on_cb;
            if !this.initialized {
                let r = parse_css_color(&init_str)
                    .unwrap_or_else(|| parse_css_color(FALLBACK_COLOR).unwrap());
                this.hsva = rgba_to_hsva(r, 210., alpha, 0.);
                this.last_seen_external = init_str.clone();
                let hex_str = format_hex(hsva_to_rgba(this.hsva), alpha);
                let upper = hex_str.trim_start_matches('#').to_ascii_uppercase();
                this.hex_input
                    .update(cx, |inp, cx| inp.set_value(upper, window, cx));
                this.initialized = true;
            } else if let Some(ext) = &controlled_val
                && ext != &this.last_seen_external
            {
                this.last_seen_external = ext.clone();
                if let Some(p) = parse_css_color(ext) {
                    this.hsva = rgba_to_hsva(p, this.hsva.h, alpha, this.hsva.s);
                    let hex_str = format_hex(hsva_to_rgba(this.hsva), alpha);
                    let upper = hex_str.trim_start_matches('#').to_ascii_uppercase();
                    this.hex_input
                        .update(cx, |inp, cx| inp.set_value(upper, window, cx));
                }
            }
            (
                this.hex_input.clone(),
                this.area_focus.clone(),
                this.hue_focus.clone(),
                this.alpha_focus.clone(),
                this.hsva,
                this.invalid_hex,
                this.dragging,
                this.area_bounds.clone(),
                this.hue_bounds.clone(),
                this.alpha_bounds.clone(),
            )
        });

        let rgb = hsva_to_rgba(hsva);
        let hex = format_hex(rgb, self.alpha);
        let rgba_hsla: Hsla = rgb.into();
        let solid_hsla: Hsla = RgbaColor { a: 1., ..rgb }.into();
        let hue_hsla: Hsla = hsva_to_rgba(HsvaColor {
            h: hsva.h,
            s: 1.,
            v: 1.,
            a: 1.,
        })
        .into();

        let editor_style = InputEditorStyle {
            foreground: look.strong,
            muted_foreground: look.muted,
            caret: look.strong,
            selection: look.focus.opacity(0.28),
            ..Default::default()
        };
        let hex_a11y = InputAccessibility::new(Some(Role::TextInput))
            .with_label(Some("Hex color".into()))
            .with_value_exposed(true);
        hex_input.update(cx, |inp, _| {
            inp.set_editor_style(editor_style);
            inp.set_accessibility(hex_a11y);
        });

        if dragging.is_some() {
            let ctrl_mv = ctrl.clone();
            let area_b = area_bounds_cell.clone();
            let hue_b = hue_bounds_cell.clone();
            let alpha_b = alpha_bounds_cell.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                ctrl_mv.update(cx, |this, cx| {
                    let Some(target) = this.dragging else { return };
                    let rect = match target {
                        DragTarget::Area => area_b.get(),
                        DragTarget::Hue => hue_b.get(),
                        DragTarget::Alpha => alpha_b.get(),
                    };
                    if rect.size.width <= px(0.) || rect.size.height <= px(0.) {
                        return;
                    }
                    let rx = ((ev.position.x.as_f32() - rect.left().as_f32())
                        / rect.size.width.as_f32())
                    .clamp(0., 1.);
                    let ry = ((ev.position.y.as_f32() - rect.top().as_f32())
                        / rect.size.height.as_f32())
                    .clamp(0., 1.);
                    let mut next = this.hsva;
                    match target {
                        DragTarget::Area => {
                            next.s = rx;
                            next.v = 1. - ry;
                        }
                        DragTarget::Hue => {
                            next.h = rx * 360.;
                        }
                        DragTarget::Alpha => {
                            next.a = (rx * 100.).round() / 100.;
                        }
                    }
                    this.set_hsva(next, window, cx);
                });
            });
            let ctrl_up = ctrl.clone();
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && ev.button == MouseButton::Left {
                    ctrl_up.update(cx, |this, _| {
                        this.dragging = None;
                    });
                }
            });
        }

        let area_r = theme.radius + px(1.);
        let area_hairline = look.hairline;
        let area_focus_col = look.focus;
        let area_focused = area_focus.is_focused(window) && window.last_input_was_keyboard();
        let ab_pre = area_bounds_cell.clone();
        let ab_click = area_bounds_cell.clone();
        let ctrl_ad = ctrl.clone();
        let ctrl_ak = ctrl.clone();

        let area_box = div()
            .id((self.id.clone(), "area"))
            .role(Role::Slider)
            .aria_label("Saturation and brightness")
            .relative()
            .w_full()
            .h(AREA_HEIGHT)
            .rounded(area_r)
            .overflow_hidden()
            .cursor(CursorStyle::Crosshair)
            .track_focus(&area_focus)
            .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                area_focus.focus(window, cx);
                let rect = ab_click.get();
                if rect.size.width > px(0.) && rect.size.height > px(0.) {
                    let rx = ((ev.position.x.as_f32() - rect.left().as_f32())
                        / rect.size.width.as_f32())
                    .clamp(0., 1.);
                    let ry = ((ev.position.y.as_f32() - rect.top().as_f32())
                        / rect.size.height.as_f32())
                    .clamp(0., 1.);
                    ctrl_ad.update(cx, |this, cx| {
                        this.dragging = Some(DragTarget::Area);
                        this.set_hsva(
                            HsvaColor {
                                s: rx,
                                v: 1. - ry,
                                ..this.hsva
                            },
                            window,
                            cx,
                        );
                    });
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let step = if ev.keystroke.modifiers.shift {
                    0.1
                } else {
                    0.01
                };
                let (ds, dv) = match ev.keystroke.key.as_str() {
                    "left" => (-step, 0.),
                    "right" => (step, 0.),
                    "up" => (0., step),
                    "down" => (0., -step),
                    "pageup" => (0., 0.1),
                    "pagedown" => (0., -0.1),
                    "home" => (-1., 0.),
                    "end" => (1., 0.),
                    _ => return,
                };
                cx.stop_propagation();
                ctrl_ak.update(cx, |this, cx| {
                    let next = HsvaColor {
                        s: (this.hsva.s + ds).clamp(0., 1.),
                        v: (this.hsva.v + dv).clamp(0., 1.),
                        ..this.hsva
                    };
                    this.set_hsva(next, window, cx);
                });
            })
            .child(
                canvas(
                    move |bounds, _, _| {
                        ab_pre.set(bounds);
                    },
                    move |bounds, _, window, _| {
                        let corners = Corners::all(area_r);
                        // White -> hue horizontally, then transparent -> black vertically.
                        window.paint_quad(quad(
                            bounds,
                            corners,
                            linear_gradient(
                                90.,
                                linear_color_stop(paint::hex(0xffffff), 0.),
                                linear_color_stop(hue_hsla, 1.),
                            ),
                            gpui_kit::Edges::all(px(0.)),
                            Hsla::transparent_black(),
                            gpui_kit::BorderStyle::Solid,
                        ));
                        window.paint_quad(quad(
                            bounds,
                            corners,
                            linear_gradient(
                                180.,
                                linear_color_stop(paint::rgba(0, 0, 0, 0.), 0.),
                                linear_color_stop(paint::hex(0x000000), 1.),
                            ),
                            gpui_kit::Edges::all(px(1.)),
                            area_hairline,
                            gpui_kit::BorderStyle::Solid,
                        ));
                        // 12x12 thumb.
                        let tx = bounds.left() + bounds.size.width * hsva.s;
                        let ty = bounds.top() + bounds.size.height * (1. - hsva.v);
                        let tb =
                            Bounds::new(point(tx - px(6.), ty - px(6.)), size(px(12.), px(12.)));
                        paint::paint_box(
                            tb,
                            px(6.),
                            px(2.),
                            Fill::Solid(solid_hsla),
                            paint::hex(0xffffff),
                            &[css_shadow(0., 1., 4., paint::rgba(0, 0, 0, 0.24))],
                            Scale {
                                center: tb.center(),
                                factor: 1.,
                            },
                            false,
                            window,
                        );
                        if area_focused {
                            paint::paint_focus_ring(
                                bounds,
                                area_r,
                                area_focus_col,
                                Scale {
                                    center: bounds.center(),
                                    factor: 1.,
                                },
                                window,
                            );
                        }
                    },
                )
                .size_full(),
            );

        let hb_pre = hue_bounds_cell.clone();
        let hb_click = hue_bounds_cell.clone();
        let ctrl_hd = ctrl.clone();
        let ctrl_hk = ctrl.clone();
        let hue_focused = hue_focus.is_focused(window) && window.last_input_was_keyboard();
        let pure_hue_hsla = hue_hsla;
        let slider_hairline = look.hairline;
        let slider_focus_col = look.focus;

        let hue_slider = div()
            .id((self.id.clone(), "hue"))
            .role(Role::Slider)
            .aria_label("Hue")
            .relative()
            .w_full()
            .h(SLIDER_HEIGHT)
            .cursor(CursorStyle::PointingHand)
            .track_focus(&hue_focus)
            .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                hue_focus.focus(window, cx);
                let rect = hb_click.get();
                if rect.size.width > px(0.) {
                    let rx = ((ev.position.x.as_f32() - rect.left().as_f32())
                        / rect.size.width.as_f32())
                    .clamp(0., 1.);
                    ctrl_hd.update(cx, |this, cx| {
                        this.dragging = Some(DragTarget::Hue);
                        this.set_hsva(
                            HsvaColor {
                                h: rx * 360.,
                                ..this.hsva
                            },
                            window,
                            cx,
                        );
                    });
                }
            })
            .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                let step = if ev.keystroke.modifiers.shift {
                    10.
                } else {
                    1.
                };
                let dh = match ev.keystroke.key.as_str() {
                    "left" | "down" => -step,
                    "right" | "up" => step,
                    "pagedown" => -10.,
                    "pageup" => 10.,
                    "home" => -360.,
                    "end" => 360.,
                    _ => return,
                };
                cx.stop_propagation();
                ctrl_hk.update(cx, |this, cx| {
                    this.set_hsva(
                        HsvaColor {
                            h: (this.hsva.h + dh).clamp(0., 360.),
                            ..this.hsva
                        },
                        window,
                        cx,
                    );
                });
            })
            .child(
                canvas(
                    move |bounds, _, _| {
                        hb_pre.set(bounds);
                    },
                    move |bounds, _, window, _| {
                        paint_hue_rail(bounds, slider_hairline, window);
                        let p = (hsva.h / 360.).clamp(0., 1.);
                        let kx = bounds.left() + px(6.) + (bounds.size.width - px(12.)) * p;
                        let kb = Bounds::new(
                            point(kx - px(8.), bounds.center().y - px(8.)),
                            size(px(16.), px(16.)),
                        );
                        paint::paint_box(
                            kb,
                            px(8.),
                            px(2.),
                            Fill::Solid(pure_hue_hsla),
                            paint::hex(0xffffff),
                            &[css_shadow(0., 1., 4., paint::rgba(0, 0, 0, 0.24))],
                            Scale {
                                center: kb.center(),
                                factor: 1.,
                            },
                            false,
                            window,
                        );
                        if hue_focused {
                            paint::paint_focus_ring(
                                bounds,
                                px(999.),
                                slider_focus_col,
                                Scale {
                                    center: bounds.center(),
                                    factor: 1.,
                                },
                                window,
                            );
                        }
                    },
                )
                .size_full(),
            );

        let alpha_slider = if self.alpha {
            let alp_pre = alpha_bounds_cell.clone();
            let alp_click = alpha_bounds_cell.clone();
            let ctrl_alp_d = ctrl.clone();
            let ctrl_alp_k = ctrl.clone();
            let alp_focused = alpha_focus.is_focused(window) && window.last_input_was_keyboard();
            let c_dark = look.checker_dark;
            let c_light = look.checker_light;

            Some(
                div()
                    .id((self.id.clone(), "alpha"))
                    .role(Role::Slider)
                    .aria_label("Opacity")
                    .relative()
                    .w_full()
                    .h(SLIDER_HEIGHT)
                    .cursor(CursorStyle::PointingHand)
                    .track_focus(&alpha_focus)
                    .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        alpha_focus.focus(window, cx);
                        let rect = alp_click.get();
                        if rect.size.width > px(0.) {
                            let rx = ((ev.position.x.as_f32() - rect.left().as_f32())
                                / rect.size.width.as_f32())
                            .clamp(0., 1.);
                            ctrl_alp_d.update(cx, |this, cx| {
                                this.dragging = Some(DragTarget::Alpha);
                                this.set_hsva(
                                    HsvaColor {
                                        a: (rx * 100.).round() / 100.,
                                        ..this.hsva
                                    },
                                    window,
                                    cx,
                                );
                            });
                        }
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        let step = if ev.keystroke.modifiers.shift {
                            0.1
                        } else {
                            0.01
                        };
                        let da = match ev.keystroke.key.as_str() {
                            "left" | "down" => -step,
                            "right" | "up" => step,
                            "pagedown" => -0.1,
                            "pageup" => 0.1,
                            "home" => -1.,
                            "end" => 1.,
                            _ => return,
                        };
                        cx.stop_propagation();
                        ctrl_alp_k.update(cx, |this, cx| {
                            this.set_hsva(
                                HsvaColor {
                                    a: ((this.hsva.a + da).clamp(0., 1.) * 100.).round() / 100.,
                                    ..this.hsva
                                },
                                window,
                                cx,
                            );
                        });
                    })
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                alp_pre.set(bounds);
                            },
                            move |bounds, _, window, _| {
                                paint_checkerboard(bounds, px(4.), c_dark, c_light, window);
                                window.paint_quad(quad(
                                    bounds,
                                    Corners::all(px(6.)),
                                    linear_gradient(
                                        90.,
                                        linear_color_stop(solid_hsla.opacity(0.), 0.),
                                        linear_color_stop(solid_hsla, 1.),
                                    ),
                                    gpui_kit::Edges::all(px(1.)),
                                    slider_hairline,
                                    gpui_kit::BorderStyle::Solid,
                                ));
                                let p = hsva.a.clamp(0., 1.);
                                let kx = bounds.left() + px(6.) + (bounds.size.width - px(12.)) * p;
                                let kb = Bounds::new(
                                    point(kx - px(8.), bounds.center().y - px(8.)),
                                    size(px(16.), px(16.)),
                                );
                                paint::paint_box(
                                    kb,
                                    px(8.),
                                    px(2.),
                                    Fill::Solid(rgba_hsla),
                                    paint::hex(0xffffff),
                                    &[css_shadow(0., 1., 4., paint::rgba(0, 0, 0, 0.24))],
                                    Scale {
                                        center: kb.center(),
                                        factor: 1.,
                                    },
                                    false,
                                    window,
                                );
                                if alp_focused {
                                    paint::paint_focus_ring(
                                        bounds,
                                        px(999.),
                                        slider_focus_col,
                                        Scale {
                                            center: bounds.center(),
                                            factor: 1.,
                                        },
                                        window,
                                    );
                                }
                            },
                        )
                        .size_full(),
                    ),
            )
        } else {
            None
        };

        let preview_r = theme.radius;
        let pv_dark = look.checker_dark;
        let pv_light = look.checker_light;
        let pv_hairline = look.hairline;
        let hex_box_edge = if invalid_hex {
            look.danger_edge
        } else if hex_input.focus_handle(cx).is_focused(window) {
            look.line_focus
        } else {
            look.line
        };
        let hex_focus = hex_input.focus_handle(cx);
        let pct_val = (hsva.a * 100.).round() as i32;

        let fields_row = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .min_w_0()
            .child(
                div()
                    .size(px(32.))
                    .flex_none()
                    .rounded(preview_r)
                    .overflow_hidden()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                paint_checkerboard(bounds, px(4.), pv_dark, pv_light, window);
                                paint::paint_box(
                                    bounds,
                                    preview_r,
                                    px(0.5),
                                    Fill::Solid(rgba_hsla),
                                    pv_hairline,
                                    &[],
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    false,
                                    window,
                                );
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(32.))
                    .px(px(10.))
                    .rounded(theme.radius)
                    .bg(look.surface)
                    .border_1()
                    .border_color(hex_box_edge)
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .cursor(CursorStyle::IBeam)
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        hex_focus.focus(window, cx);
                    })
                    .child(
                        div()
                            .flex_none()
                            .font_family(
                                gpui_kit::component::Theme::global(cx)
                                    .mono_font_family
                                    .clone(),
                            )
                            .text_size(px(12.))
                            .text_color(look.muted)
                            .child("#"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .items_center()
                            .font_family(
                                gpui_kit::component::Theme::global(cx)
                                    .mono_font_family
                                    .clone(),
                            )
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(look.strong)
                            .child(Input::new(&hex_input)),
                    ),
            )
            .when(self.alpha, |d| {
                d.child(
                    div()
                        .w(px(36.))
                        .flex_none()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_right()
                        .font_features(tabular_figures())
                        .text_color(look.muted)
                        .child(format!("{pct_val}%")),
                )
            });

        let presets_row = (!self.presets.is_empty()).then(|| {
            let preset_els = self.presets.into_iter().enumerate().map(|(pi, p)| {
                let parsed = parse_css_color(&p.value)
                    .unwrap_or_else(|| parse_css_color(FALLBACK_COLOR).unwrap());
                let p_hex = format_hex(parsed, self.alpha);
                let checked = p_hex == hex;
                let p_hsla: Hsla = parsed.into();
                let ring_gap = look.overlay;
                let hairline = look.hairline;
                let ctrl_p = ctrl.clone();

                div()
                    .id((self.id.clone(), SharedString::from(format!("preset-{pi}"))))
                    .role(Role::RadioButton)
                    .aria_label(p.label)
                    .aria_toggled(checked.into())
                    .relative()
                    .size(PRESET_SIZE)
                    .flex_none()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        ctrl_p.update(cx, |this, cx| {
                            let hsv = rgba_to_hsva(parsed, this.hsva.h, this.alpha, this.hsva.s);
                            this.set_hsva(hsv, window, cx);
                        });
                    })
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                if checked {
                                    let outer = Bounds::new(
                                        point(bounds.left() - px(3.5), bounds.top() - px(3.5)),
                                        size(
                                            bounds.size.width + px(7.),
                                            bounds.size.height + px(7.),
                                        ),
                                    );
                                    paint::paint_box(
                                        outer,
                                        px(999.),
                                        px(1.5),
                                        Fill::Solid(ring_gap),
                                        p_hsla,
                                        &[],
                                        Scale {
                                            center: outer.center(),
                                            factor: 1.,
                                        },
                                        false,
                                        window,
                                    );
                                }
                                paint::paint_box(
                                    bounds,
                                    px(999.),
                                    px(0.5),
                                    Fill::Solid(p_hsla),
                                    hairline,
                                    &[],
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    false,
                                    window,
                                );
                            },
                        )
                        .size_full(),
                    )
            });

            div()
                .p(px(2.))
                .flex()
                .flex_wrap()
                .gap(px(8.))
                .children(preset_els)
        });

        let panel_w = self.width.unwrap_or(PANEL_WIDTH);

        div()
            .id(self.id)
            .w(panel_w)
            .max_w_full()
            .flex()
            .flex_col()
            .gap(px(14.))
            .font_family(theme.font_family)
            .text_size(px(13.5))
            .when_some(self.accessibility_label, |d, l| d.aria_label(l))
            .child(area_box)
            .child(hue_slider)
            .when_some(alpha_slider, |d, s| d.child(s))
            .child(fields_row)
            .when_some(presets_row, |d, p| d.child(p))
            .into_any_element()
    }
}

/// Swatch trigger button opening a floating [`ColorPickerPanel`] card.
#[derive(IntoElement)]
pub struct ColorPicker {
    id: ElementId,
    value: Option<SharedString>,
    default_value: SharedString,
    alpha: bool,
    presets: Vec<ColorPreset>,
    open: Option<bool>,
    default_open: bool,
    inline: bool,
    label: SharedString,
    show_value: bool,
    size: ColorPickerSize,
    disabled: bool,
    on_value_change: Option<ColorChangeCb>,
    on_open_change: Option<OpenChangeCb>,
    pin_state: Option<ColorPickerPinState>,
    freeze_at: Option<Duration>,
}

struct TriggerController {
    focus_handle: FocusHandle,
    initialized: bool,
    own_value: SharedString,
    open: bool,
    open_since: Option<Instant>,
    hovered: bool,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl ColorPicker {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            default_value: SharedString::from(FALLBACK_COLOR),
            alpha: false,
            presets: Vec::new(),
            open: None,
            default_open: false,
            inline: false,
            label: SharedString::from("Color"),
            show_value: true,
            size: ColorPickerSize::Md,
            disabled: false,
            on_value_change: None,
            on_open_change: None,
            pin_state: None,
            freeze_at: None,
        }
    }

    pub fn value(mut self, hex: impl Into<SharedString>) -> Self {
        self.value = Some(hex.into());
        self
    }

    pub fn default_value(mut self, hex: impl Into<SharedString>) -> Self {
        self.default_value = hex.into();
        self
    }

    pub fn alpha(mut self, alpha: bool) -> Self {
        self.alpha = alpha;
        self
    }

    pub fn presets(mut self, presets: impl IntoIterator<Item = ColorPreset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    #[doc(hidden)]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    pub fn show_value(mut self, show: bool) -> Self {
        self.show_value = show;
        self
    }

    pub fn size(mut self, size: ColorPickerSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_value_change(mut self, f: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_value_change = Some(Rc::new(f));
        self
    }

    pub fn on_open_change(mut self, f: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(f));
        self
    }

    #[doc(hidden)]
    pub fn force_state(mut self, state: ColorPickerPinState) -> Self {
        self.pin_state = Some(state);
        self
    }

    #[doc(hidden)]
    pub fn freeze_motion_at(mut self, at: Duration) -> Self {
        self.freeze_at = Some(at);
        self
    }
}

impl RenderOnce for ColorPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let look = ColorPickerLook::from_theme(&theme);
        let metrics = ColorTriggerMetrics::for_size(self.size, &theme);
        let reduce_motion = cx.reduce_motion();
        let frozen = self.freeze_at.is_some();

        let def_val = self.default_value.clone();
        let def_open = self.default_open;

        let ctrl_entity = window.use_keyed_state(self.id.clone(), cx, |_, cx| TriggerController {
            focus_handle: cx.focus_handle().tab_stop(true),
            initialized: false,
            own_value: def_val.clone(),
            open: def_open,
            open_since: None,
            hovered: false,
            trigger_bounds: Rc::new(Cell::new(Bounds::default())),
        });

        let (focus_handle, own_val, state_open, open_since, hovered, trigger_bounds) = ctrl_entity
            .update(cx, |c, _| {
                if !c.initialized {
                    c.own_value = def_val.clone();
                    c.open = def_open;
                    c.initialized = true;
                }
                (
                    c.focus_handle.clone(),
                    c.own_value.clone(),
                    c.open,
                    c.open_since,
                    c.hovered,
                    c.trigger_bounds.clone(),
                )
            });

        let is_controlled = self.value.is_some();
        let current_raw = self.value.clone().unwrap_or(own_val);
        let parsed = parse_css_color(&current_raw);
        let shown_hex = parsed
            .map(|c| format_hex(c, false).to_ascii_uppercase())
            .unwrap_or_else(|| current_raw.to_ascii_uppercase());
        let pct_str = parsed.and_then(|c| {
            (self.alpha && c.a < 0.999).then(|| format!("{}%", (c.a * 100.).round() as i32))
        });

        let is_open = !self.disabled
            && (self.open.unwrap_or(state_open) || self.pin_state.is_some_and(|p| p.open));
        let trig_hovered = !self.disabled && (hovered || self.pin_state.is_some_and(|p| p.hovered));
        let trig_focused = !self.disabled
            && ((focus_handle.is_focused(window) && window.last_input_was_keyboard())
                || self.pin_state.is_some_and(|p| p.focused));

        let enter_t = if !is_open || frozen || reduce_motion {
            1.
        } else if let Some(since) = open_since {
            let p = (since.elapsed().as_secs_f32() / ENTER_DURATION.as_secs_f32()).clamp(0., 1.);
            if p < 1. {
                window.request_animation_frame();
            }
            1. - (1. - p).powi(3)
        } else {
            1.
        };

        let sw_hsla: Hsla = parsed
            .unwrap_or_else(|| parse_css_color(FALLBACK_COLOR).unwrap())
            .into();
        let sw_r = metrics.swatch_radius;
        let sw_dark = look.checker_dark;
        let sw_light = look.checker_light;
        let sw_hairline = look.hairline;
        let trig_bg = look.surface;
        let trig_edge = if trig_hovered || is_open {
            look.line_hover
        } else {
            look.line
        };
        let trig_shadow = [css_shadow(0., 1., 2., paint::rgba(0, 0, 0, 0.04))];
        let trig_r = metrics.radius;
        let trig_focus_col = look.focus;
        let ctrl_h = ctrl_entity.clone();
        let ctrl_c = ctrl_entity.clone();
        let ctrl_k = ctrl_entity.clone();
        let on_open = self.on_open_change.clone();
        let on_open_k = self.on_open_change.clone();

        let mono_font = gpui_kit::component::Theme::global(cx)
            .mono_font_family
            .clone();

        let mut trigger_btn = div()
            .id((self.id.clone(), "trigger"))
            .role(Role::Button)
            .aria_label(SharedString::from(format!("{}: {}", self.label, shown_hex)))
            .aria_expanded(is_open)
            .relative()
            .h(metrics.height)
            .flex()
            .flex_initial()
            .items_center()
            .gap(px(6.))
            .when(self.show_value, |d| {
                d.pl(metrics.pad_left).pr(metrics.pad_right)
            })
            .when(!self.show_value, |d| d.w(metrics.height).justify_center())
            .when(self.disabled, |d| d.opacity(0.5).cursor(CursorStyle::Arrow))
            .when(!self.disabled, |d| {
                d.track_focus(&focus_handle)
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(move |over, _, cx| {
                        ctrl_h.update(cx, |s, cx| {
                            if s.hovered != *over {
                                s.hovered = *over;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        let next_open = !is_open;
                        ctrl_c.update(cx, |s, cx| {
                            s.open = next_open;
                            if next_open {
                                s.open_since = Some(Instant::now());
                            }
                            cx.notify();
                        });
                        if let Some(cb) = &on_open {
                            cb(next_open, window, cx);
                        }
                    })
                    .on_key_down(move |ev: &KeyDownEvent, window, cx| {
                        if ev.keystroke.key == "escape" && is_open {
                            cx.stop_propagation();
                            ctrl_k.update(cx, |s, cx| {
                                s.open = false;
                                cx.notify();
                            });
                            if let Some(cb) = &on_open_k {
                                cb(false, window, cx);
                            }
                        }
                    })
            })
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        paint::paint_box(
                            bounds,
                            trig_r,
                            px(1.),
                            Fill::Solid(trig_bg),
                            trig_edge,
                            &trig_shadow,
                            Scale {
                                center: bounds.center(),
                                factor: 1.,
                            },
                            false,
                            window,
                        );
                        if trig_focused {
                            paint::paint_focus_ring(
                                bounds,
                                trig_r,
                                trig_focus_col,
                                Scale {
                                    center: bounds.center(),
                                    factor: 1.,
                                },
                                window,
                            );
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .size(metrics.swatch)
                    .flex_none()
                    .rounded(sw_r)
                    .overflow_hidden()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                paint_checkerboard(bounds, px(4.), sw_dark, sw_light, window);
                                paint::paint_box(
                                    bounds,
                                    sw_r,
                                    px(0.5),
                                    Fill::Solid(sw_hsla),
                                    sw_hairline,
                                    &[],
                                    Scale {
                                        center: bounds.center(),
                                        factor: 1.,
                                    },
                                    false,
                                    window,
                                );
                            },
                        )
                        .size_full(),
                    ),
            );

        if self.show_value {
            trigger_btn = trigger_btn.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .font_family(mono_font)
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(look.strong)
                    .child(shown_hex)
                    .when_some(pct_str, |d, pct| {
                        d.child(div().text_color(look.muted).child(pct))
                    }),
            );
        }

        let popup = if is_open {
            let ctrl_vc = ctrl_entity.clone();
            let user_vc = self.on_value_change.clone();
            let panel = ColorPickerPanel::new((self.id.clone(), "panel"))
                .value(current_raw)
                .alpha(self.alpha)
                .presets(self.presets)
                .accessibility_label(self.label)
                .on_value_change(move |hex, window, cx| {
                    if !is_controlled {
                        ctrl_vc.update(cx, |s, cx| {
                            s.own_value = SharedString::from(hex.to_owned());
                            cx.notify();
                        });
                    }
                    if let Some(cb) = &user_vc {
                        cb(hex, window, cx);
                    }
                });

            Some(
                div()
                    .id((self.id.clone(), "pop"))
                    .p(px(14.))
                    .rounded(theme.radius_lg + px(6.))
                    .bg(look.overlay)
                    .shadow(look.pop_shadows)
                    .opacity(enter_t)
                    .child(panel)
                    .into_any_element(),
            )
        } else {
            None
        };

        let host = ColorPickerHostElement {
            id: self.id.clone(),
            trigger: trigger_btn.into_any_element(),
            popup,
            inline: self.inline,
            enter_t,
            trigger_bounds,
            controller: ctrl_entity,
        };

        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .items_start()
            .font_family(theme.font_family)
            .child(host)
            .into_any_element()
    }
}

struct ColorPickerHostElement {
    id: ElementId,
    trigger: AnyElement,
    popup: Option<AnyElement>,
    inline: bool,
    enter_t: f32,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    controller: Entity<TriggerController>,
}

impl IntoElement for ColorPickerHostElement {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct ColorHostPrepaint {
    trigger_hitbox: Hitbox,
    inline_popup: Option<AnyElement>,
}

impl Element for ColorPickerHostElement {
    type RequestLayoutState = ();
    type PrepaintState = ColorHostPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "clp-host").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.trigger.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> ColorHostPrepaint {
        self.trigger.prepaint(window, cx);
        self.trigger_bounds.set(bounds);
        let trigger_hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);

        let inline_popup = if let Some(pop) = self.popup.take() {
            let anchored = AnchoredColorPopup {
                id: self.id.clone(),
                card: Some(pop),
                trigger_bounds: self.trigger_bounds.clone(),
                enter_t: self.enter_t,
                inline: self.inline,
                controller: self.controller.clone(),
            }
            .into_any_element();
            if self.inline {
                let mut el = anchored;
                let avail = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
                el.layout_as_root(avail, window, cx);
                el.prepaint_at(point(px(0.), px(0.)), window, cx);
                Some(el)
            } else {
                window.defer_draw(anchored, point(px(0.), px(0.)), 1000, None);
                None
            }
        } else {
            None
        };

        ColorHostPrepaint {
            trigger_hitbox,
            inline_popup,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut ColorHostPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.trigger.paint(window, cx);
        if let Some(mut pop) = prepaint.inline_popup.take() {
            pop.paint(window, cx);
            return;
        }
        let hb = prepaint.trigger_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || ev.button != MouseButton::Left {
                return;
            }
            if ctrl.read(cx).open && !hb.is_hovered(window) {
                ctrl.update(cx, |s, cx| {
                    s.open = false;
                    cx.notify();
                });
            }
        });
    }
}

struct AnchoredColorPopup {
    id: ElementId,
    card: Option<AnyElement>,
    trigger_bounds: Rc<Cell<Bounds<Pixels>>>,
    enter_t: f32,
    inline: bool,
    controller: Entity<TriggerController>,
}

impl IntoElement for AnchoredColorPopup {
    type Element = Self;
    fn into_element(self) -> Self {
        self
    }
}

struct AnchoredColorPrepaint {
    card: AnyElement,
    popup_hitbox: Hitbox,
}

impl Element for AnchoredColorPopup {
    type RequestLayoutState = ();
    type PrepaintState = AnchoredColorPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some((self.id.clone(), "clp-pop-anchor").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (
            window.request_layout(gpui_kit::Style::default(), [], cx),
            (),
        )
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> AnchoredColorPrepaint {
        let tb = self.trigger_bounds.get();
        let mut card = self.card.take().expect("card");
        let avail = size(AvailableSpace::MaxContent, AvailableSpace::MinContent);
        let popup_size = card.layout_as_root(avail, window, cx);
        let viewport = if self.inline {
            Bounds::new(
                point(px(-1_000_000.), px(-1_000_000.)),
                size(px(2_000_000.), px(2_000_000.)),
            )
        } else {
            Bounds::new(point(px(0.), px(0.)), window.viewport_size())
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let placed = overlay::place_side_with(
            tb,
            popup_size,
            viewport,
            OverlaySide::Bottom,
            OverlayAlign::Start,
            px(6.),
            VIEWPORT_MARGIN,
            rtl,
            PlaceOptions {
                flip_align: false,
                flip_align_beside: false,
                prefer_bottom_fallback: true,
            },
        );
        let drift = placed.side.enter_drift(self.enter_t, DRIFT);
        let origin = placed.origin + drift;
        card.prepaint_at(origin, window, cx);
        let popup_hitbox =
            window.insert_hitbox(Bounds::new(origin, popup_size), HitboxBehavior::BlockMouse);
        AnchoredColorPrepaint { card, popup_hitbox }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        prepaint: &mut AnchoredColorPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let hb = prepaint.popup_hitbox.clone();
        let ctrl = self.controller.clone();
        window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture
                && ev.button == MouseButton::Left
                && hb.is_hovered(window)
            {
                let _ = &ctrl;
                cx.stop_propagation();
            }
        });
        prepaint.card.paint(window, cx);
    }
}

fn paint_checkerboard(
    bounds: Bounds<Pixels>,
    cell: Pixels,
    dark: Hsla,
    light: Hsla,
    window: &mut Window,
) {
    let step = cell.as_f32().max(2.);
    let cols = (bounds.size.width.as_f32() / step).ceil() as usize;
    let rows = (bounds.size.height.as_f32() / step).ceil() as usize;
    for r in 0..rows {
        for c in 0..cols {
            let x = bounds.left() + px(c as f32 * step);
            let y = bounds.top() + px(r as f32 * step);
            let w = px((bounds.right().as_f32() - x.as_f32()).min(step));
            let h = px((bounds.bottom().as_f32() - y.as_f32()).min(step));
            let col = if (r + c) % 2 == 0 { dark } else { light };
            window.paint_quad(quad(
                Bounds::new(point(x, y), size(w, h)),
                Corners::all(px(0.)),
                col,
                gpui_kit::Edges::all(px(0.)),
                Hsla::transparent_black(),
                gpui_kit::BorderStyle::Solid,
            ));
        }
    }
}

fn paint_hue_rail(bounds: Bounds<Pixels>, hairline: Hsla, window: &mut Window) {
    let stops = [
        paint::hex(0xff0000),
        paint::hex(0xffff00),
        paint::hex(0x00ff00),
        paint::hex(0x00ffff),
        paint::hex(0x0000ff),
        paint::hex(0xff00ff),
        paint::hex(0xff0000),
    ];
    let seg_w = bounds.size.width / 6.;
    for idx in 0..6 {
        let seg = Bounds::new(
            point(bounds.left() + seg_w * idx as f32, bounds.top()),
            size(seg_w + px(0.5), bounds.size.height),
        );
        let c = Corners {
            top_left: if idx == 0 { px(6.) } else { px(0.) },
            bottom_left: if idx == 0 { px(6.) } else { px(0.) },
            top_right: if idx == 5 { px(6.) } else { px(0.) },
            bottom_right: if idx == 5 { px(6.) } else { px(0.) },
        };
        window.paint_quad(quad(
            seg,
            c,
            linear_gradient(
                90.,
                linear_color_stop(stops[idx], 0.),
                linear_color_stop(stops[idx + 1], 1.),
            ),
            gpui_kit::Edges::all(px(0.)),
            Hsla::transparent_black(),
            gpui_kit::BorderStyle::Solid,
        ));
    }
    paint::paint_box(
        bounds,
        px(6.),
        px(1.),
        Fill::Solid(Hsla::transparent_black()),
        hairline,
        &[],
        Scale {
            center: bounds.center(),
            factor: 1.,
        },
        false,
        window,
    );
}
