//! riff-uiux `NumberTicker`: odometer-style animated numbers where each digit
//! column rolls smoothly to its new value while static currency/separators stay put.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use gpui_kit::{
    App, Bounds, ContentMask, ElementId, Entity, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, TextRun, Window, canvas, div, font, point, px,
};

use crate::paint::{format_grouped, tabular_figures};
use crate::theme::RiffTheme;

const DEFAULT_DURATION_MS: f32 = 900.;

/// Formatting options for [`NumberTicker`], mirroring common `Intl.NumberFormat` uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberFormat {
    pub prefix: SharedString,
    pub suffix: SharedString,
    pub decimals: Option<usize>,
    pub grouping: bool,
    pub percent: bool,
}

impl Default for NumberFormat {
    fn default() -> Self {
        Self {
            prefix: SharedString::default(),
            suffix: SharedString::default(),
            decimals: None,
            grouping: true,
            percent: false,
        }
    }
}

impl NumberFormat {
    pub fn decimal() -> Self {
        Self::default()
    }

    pub fn currency(symbol: impl Into<SharedString>) -> Self {
        Self {
            prefix: symbol.into(),
            ..Self::default()
        }
    }

    pub fn percent() -> Self {
        Self {
            suffix: "%".into(),
            percent: true,
            ..Self::default()
        }
    }

    pub fn decimals(mut self, digits: usize) -> Self {
        self.decimals = Some(digits);
        self
    }

    pub fn grouping(mut self, grouping: bool) -> Self {
        self.grouping = grouping;
        self
    }

    pub fn prefix(mut self, prefix: impl Into<SharedString>) -> Self {
        self.prefix = prefix.into();
        self
    }

    pub fn suffix(mut self, suffix: impl Into<SharedString>) -> Self {
        self.suffix = suffix.into();
        self
    }

    pub fn format(&self, value: f64) -> String {
        if !value.is_finite() {
            return "–".to_owned();
        }
        let scaled = if self.percent { value * 100.0 } else { value };
        let negative = scaled < 0.0;
        let abs = scaled.abs();

        let (int_part, frac_part) = if let Some(d) = self.decimals {
            let formatted = format!("{abs:.prec$}", prec = d);
            if let Some((i, f)) = formatted.split_once('.') {
                (i.to_owned(), Some(f.to_owned()))
            } else {
                (formatted, None)
            }
        } else {
            // Up to 3 decimal digits, trimming trailing zeros (matches default Intl.NumberFormat)
            let rounded = (abs * 1000.0).round() / 1000.0;
            let s = format!("{rounded:.3}");
            let (i, f) = s.split_once('.').unwrap_or((&s, ""));
            let f_trimmed = f.trim_end_matches('0');
            if f_trimmed.is_empty() {
                (i.to_owned(), None)
            } else {
                (i.to_owned(), Some(f_trimmed.to_owned()))
            }
        };

        let grouped = if self.grouping {
            if let Ok(n) = int_part.parse::<u64>() {
                format_grouped(n)
            } else {
                int_part
            }
        } else {
            int_part
        };

        let mut out = String::new();
        if negative {
            out.push('-');
        }
        out.push_str(&self.prefix);
        out.push_str(&grouped);
        if let Some(frac) = frac_part {
            out.push('.');
            out.push_str(&frac);
        }
        out.push_str(&self.suffix);
        out
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TickerPart {
    Digit { key: String, digit: u8 },
    Static { key: String, ch: char },
}

/// Splits a formatted string from the right so the ones column (`d0`) keeps its
/// identity as digits are added or removed.
pub(crate) fn split_parts(text: &str) -> Vec<TickerPart> {
    let chars: Vec<char> = text.chars().collect();
    let mut parts = Vec::with_capacity(chars.len());
    let mut d = 0usize;
    let mut s = 0usize;
    for &c in chars.iter().rev() {
        if c.is_ascii_digit() {
            parts.push(TickerPart::Digit {
                key: format!("d{d}"),
                digit: (c as u8) - b'0',
            });
            d += 1;
        } else {
            parts.push(TickerPart::Static {
                key: format!("s{s}"),
                ch: c,
            });
            s += 1;
        }
    }
    parts.reverse();
    parts
}

fn mod10(n: f32) -> f32 {
    ((n % 10.0) + 10.0) % 10.0
}

fn ease_out_quart(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(4)
}

#[derive(Clone, Copy, Debug)]
struct DigitRoll {
    pos: f32,
    from: f32,
    to: f32,
}

struct TickerState {
    prev_value: f64,
    up: bool,
    rolls: HashMap<String, DigitRoll>,
    anim_start: Instant,
    delay_ms: f32,
    initialized: bool,
}

impl TickerState {
    fn new(delay_ms: f32) -> Self {
        Self {
            prev_value: 0.0,
            up: true,
            rolls: HashMap::new(),
            anim_start: Instant::now(),
            delay_ms,
            initialized: false,
        }
    }

    fn sync_target(&mut self, value: f64, parts: &[TickerPart], instant_snap: bool) {
        let value_changed = !self.initialized
            || (value.is_finite() && self.prev_value.is_finite() && value != self.prev_value)
            || (value.is_finite() != self.prev_value.is_finite());

        if !value_changed {
            return;
        }
        if value != self.prev_value && value.is_finite() && self.prev_value.is_finite() {
            self.up = value > self.prev_value;
        }
        self.prev_value = value;
        let first = !self.initialized;
        self.initialized = true;

        let mut alive = std::collections::HashSet::new();
        for p in parts {
            if let TickerPart::Digit { key, digit } = p {
                alive.insert(key.clone());
                let cur = self.rolls.get(key).copied().unwrap_or(DigitRoll {
                    pos: 0.0,
                    from: 0.0,
                    to: 0.0,
                });
                let target_d = *digit as f32;
                let delta = if self.up {
                    mod10(target_d - cur.pos)
                } else {
                    -mod10(cur.pos - target_d)
                };
                let next = if instant_snap {
                    DigitRoll {
                        pos: target_d,
                        from: target_d,
                        to: target_d,
                    }
                } else {
                    DigitRoll {
                        pos: cur.pos,
                        from: cur.pos,
                        to: cur.pos + delta,
                    }
                };
                self.rolls.insert(key.clone(), next);
            }
        }
        self.rolls.retain(|k, _| alive.contains(k));
        self.anim_start = Instant::now();
        if !first {
            self.delay_ms = 0.0;
        }
    }

    /// Evaluates current roll positions and returns whether animation is still active.
    fn sample(&mut self, duration_ms: f32, freeze: Option<Duration>, instant_snap: bool) -> bool {
        if instant_snap {
            for r in self.rolls.values_mut() {
                r.pos = r.to;
            }
            return false;
        }
        let elapsed_ms = if let Some(at) = freeze {
            at.as_secs_f32() * 1000.0
        } else {
            self.anim_start.elapsed().as_secs_f32() * 1000.0
        };
        if elapsed_ms < self.delay_ms {
            for r in self.rolls.values_mut() {
                r.pos = r.from;
            }
            return freeze.is_none();
        }
        let t = ((elapsed_ms - self.delay_ms) / duration_ms.max(1.0)).clamp(0.0, 1.0);
        let e = ease_out_quart(t);
        for r in self.rolls.values_mut() {
            r.pos = r.from + (r.to - r.from) * e;
        }
        t < 1.0 && freeze.is_none()
    }
}

/// Odometer-style animated number display.
#[derive(IntoElement)]
pub struct NumberTicker {
    id: ElementId,
    value: f64,
    format: NumberFormat,
    duration_ms: f32,
    delay_ms: f32,
    font_size: Pixels,
    font_weight: FontWeight,
    color: Option<Hsla>,
    reduce_motion: bool,
    freeze: Option<Duration>,
}

impl NumberTicker {
    pub fn new(id: impl Into<ElementId>, value: f64) -> Self {
        Self {
            id: id.into(),
            value,
            format: NumberFormat::default(),
            duration_ms: DEFAULT_DURATION_MS,
            delay_ms: 0.0,
            font_size: px(28.),
            font_weight: FontWeight::SEMIBOLD,
            color: None,
            reduce_motion: false,
            freeze: None,
        }
    }

    pub fn format(mut self, format: NumberFormat) -> Self {
        self.format = format;
        self
    }

    pub fn duration_ms(mut self, ms: f32) -> Self {
        self.duration_ms = ms.max(0.0);
        self
    }

    pub fn delay_ms(mut self, ms: f32) -> Self {
        self.delay_ms = ms.max(0.0);
        self
    }

    pub fn text_size(mut self, size: Pixels) -> Self {
        self.font_size = size;
        self
    }

    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
        self
    }

    pub fn text_color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn reduce_motion(mut self, reduce: bool) -> Self {
        self.reduce_motion = reduce;
        self
    }

    pub fn freeze(mut self, at: Duration) -> Self {
        self.freeze = Some(at);
        self
    }
}

impl RenderOnce for NumberTicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let color = self.color.unwrap_or(theme.ink);
        let formatted = self.format.format(self.value);
        let parts = split_parts(&formatted);

        let delay_ms = self.delay_ms;
        let state: Entity<TickerState> =
            window.use_keyed_state(ElementId::from((self.id.clone(), "state")), cx, |_, _| {
                TickerState::new(delay_ms)
            });

        let instant_snap = self.reduce_motion || self.duration_ms <= 0.0;
        let (positions, still_running) = state.update(cx, |s, _| {
            s.sync_target(self.value, &parts, instant_snap);
            let running = s.sample(self.duration_ms, self.freeze, instant_snap);
            let pos: HashMap<String, f32> = s
                .rolls
                .iter()
                .map(|(k, r)| (k.clone(), mod10(r.pos)))
                .collect();
            (pos, running)
        });

        if still_running {
            window.request_animation_frame();
        }

        let font_size = self.font_size;
        let line_height = font_size * 1.15;
        let weight = self.font_weight;
        let mut tnum_font = font(theme.font_family.clone());
        tnum_font.weight = weight;
        tnum_font.features = tabular_figures();

        // Measure one tabular digit width so every odometer column has uniform width
        let digit_width = {
            let run = TextRun {
                len: 1,
                font: tnum_font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(SharedString::from("0"), font_size, &[run], None)
                .width
        };

        let mut track = div()
            .flex()
            .items_start()
            .h(line_height)
            .font(tnum_font.clone())
            .text_size(font_size)
            .line_height(line_height)
            .text_color(color);

        for part in parts {
            match part {
                TickerPart::Static { ch, .. } => {
                    track = track.child(
                        div()
                            .h(line_height)
                            .line_height(line_height)
                            .whitespace_nowrap()
                            .child(ch.to_string()),
                    );
                }
                TickerPart::Digit { key, digit } => {
                    let pos = positions.get(&key).copied().unwrap_or(digit as f32);
                    let f_paint = tnum_font.clone();
                    track = track.child(
                        div().w(digit_width).h(line_height).overflow_hidden().child(
                            canvas(
                                |_, _, _| (),
                                move |bounds: Bounds<Pixels>, _, window: &mut Window, cx| {
                                    let base_d = pos.floor() as u8 % 10;
                                    let next_d = (base_d + 1) % 10;
                                    let frac = pos.fract();
                                    let lh_f = f32::from(line_height);

                                    window.with_content_mask(
                                        Some(ContentMask { bounds }),
                                        |window| {
                                            let mut paint_digit = |d: u8, y_off: f32| {
                                                // Subtle fade near top/bottom edges while rolling
                                                let edge_dist = 1.0 - (y_off.abs() / lh_f);
                                                let alpha = (edge_dist / 0.25).clamp(0.0, 1.0);
                                                let mut c = color;
                                                c.a *= alpha;
                                                let s = SharedString::from(d.to_string());
                                                let run = TextRun {
                                                    len: s.len(),
                                                    font: f_paint.clone(),
                                                    color: c,
                                                    background_color: None,
                                                    underline: None,
                                                    strikethrough: None,
                                                };
                                                let shaped = window.text_system().shape_line(
                                                    s,
                                                    font_size,
                                                    &[run],
                                                    None,
                                                );
                                                let dx = (bounds.size.width - shaped.width) * 0.5;
                                                let _ = shaped.paint(
                                                    point(
                                                        bounds.origin.x + dx,
                                                        bounds.origin.y + px(y_off),
                                                    ),
                                                    line_height,
                                                    gpui_kit::TextAlign::Left,
                                                    None,
                                                    window,
                                                    cx,
                                                );
                                            };

                                            paint_digit(base_d, -frac * lh_f);
                                            if frac > 0.001 {
                                                paint_digit(next_d, (1.0 - frac) * lh_f);
                                            }
                                        },
                                    );
                                },
                            )
                            .size_full(),
                        ),
                    );
                }
            }
        }

        div()
            .id(self.id)
            .role(Role::Status)
            .aria_label(SharedString::from(formatted))
            .flex()
            .h(line_height)
            .child(track)
    }
}
