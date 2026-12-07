//! Project Flow: story cells + interactive replay, play/pause, timeline
//! scrubber, and light/dark theme override demo.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui_kit::*;
use riff_ui::button::{Button, ButtonSize};
use riff_ui::project_flow::{ProjectFlow, ProjectFlowPin, ProjectFlowTheme, TIMELINE_TOTAL_MS};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "freezeMs", "theme", "label", "fadeColor"];

fn parse_hex(s: &str) -> Result<Hsla, String> {
    let raw = s
        .strip_prefix('#')
        .ok_or_else(|| format!("expected #rrggbb color, got {s:?}"))?;
    let expanded = if raw.len() == 3 {
        let bytes = raw.as_bytes();
        format!(
            "{0}{0}{1}{1}{2}{2}",
            bytes[0] as char, bytes[1] as char, bytes[2] as char
        )
    } else if raw.len() == 6 {
        raw.to_owned()
    } else {
        return Err(format!("expected 3- or 6-digit hex color, got {s:?}"));
    };
    let val = u32::from_str_radix(&expanded, 16).map_err(|_| format!("invalid hex color {s:?}"))?;
    Ok(rgb(val).into())
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let width = props.f32("width").unwrap_or(720.0);
    let mut flow = ProjectFlow::new(SharedString::from(format!("story-{id}"))).w(px(width));

    if let Some(theme_str) = props.str("theme") {
        let theme = ProjectFlowTheme::from_id(theme_str)
            .ok_or_else(|| format!("unknown theme {theme_str:?}"))?;
        flow = flow.theme(theme);
    }
    if let Some(label) = props.str("label") {
        flow = flow.label(label.to_owned());
    }
    if let Some(fade) = props.str("fadeColor") {
        flow = flow.fade_color(Some(parse_hex(fade)?));
    }

    let freeze = match props.i64("freezeMs") {
        Some(ms) if ms >= 0 => Some(Duration::from_millis(ms as u64)),
        Some(ms) => return Err(format!("freezeMs must be non-negative, got {ms}")),
        None => pin.freeze,
    };
    if let Some(at) = freeze {
        flow = flow.pin(ProjectFlowPin { freeze: Some(at) });
    }

    Ok(div().w(px(width)).child(flow).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    playing: bool,
    scrub_ms: u64,
    replay_seq: u64,
    theme_override: Option<ProjectFlowTheme>,
    bar_bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            playing: true,
            scrub_ms: TIMELINE_TOTAL_MS,
            replay_seq: 0,
            theme_override: None,
            bar_bounds: Rc::new(Cell::new(Bounds::default())),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let mut flow = ProjectFlow::new("pf-demo")
            .w(px(760.))
            .replay_token(self.replay_seq);

        if let Some(ov) = self.theme_override {
            flow = flow.theme(ov);
        }
        if !self.playing {
            flow = flow.pin(ProjectFlowPin {
                freeze: Some(Duration::from_millis(self.scrub_ms)),
            });
        }

        let bar_b_measure = self.bar_bounds.clone();
        let bar_b_click = self.bar_bounds.clone();
        let frac = (self.scrub_ms as f32 / TIMELINE_TOTAL_MS as f32).clamp(0.0, 1.0);
        let track_bg = theme.subtle;
        let fill_bg = theme.primary;
        let muted = theme.muted;

        let scrubber = div()
            .id("pf-demo-scrubber")
            .relative()
            .w(px(360.))
            .h(px(24.))
            .flex()
            .items_center()
            .cursor(CursorStyle::PointingHand)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    let b = bar_b_click.get();
                    if b.size.width > px(1.) {
                        let u = ((ev.position.x - b.origin.x) / b.size.width).clamp(0.0, 1.0);
                        this.playing = false;
                        this.scrub_ms = (u * TIMELINE_TOTAL_MS as f32).round() as u64;
                        cx.notify();
                    }
                }),
            )
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, _| {
                        bar_b_measure.set(bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0()
                .size_full(),
            )
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(track_bg)
                    .overflow_hidden()
                    .child(div().h_full().w(relative(frac)).rounded_full().bg(fill_bg)),
            );

        let presets = [
            ("0s", 0_u64),
            ("1.3s", 1300),
            ("2.5s", 2500),
            ("4.0s Drag", 4000),
            ("5.3s Link", 5300),
            ("6.0s Done", 6000),
        ]
        .into_iter()
        .map(|(label, ms)| {
            let active = !self.playing && self.scrub_ms == ms;
            let btn = Button::new(SharedString::from(format!("pf-demo-t-{ms}")))
                .size(ButtonSize::Sm)
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.playing = false;
                    this.scrub_ms = ms;
                    cx.notify();
                }));
            if active {
                btn.primary()
            } else {
                btn.secondary()
            }
        });

        let theme_btns = [
            ("Theme: Auto", None),
            ("Light", Some(ProjectFlowTheme::Light)),
            ("Dark", Some(ProjectFlowTheme::Dark)),
        ]
        .into_iter()
        .enumerate()
        .map(|(idx, (label, ov))| {
            let active = self.theme_override == ov;
            let btn = Button::new(SharedString::from(format!("pf-demo-theme-{idx}")))
                .size(ButtonSize::Sm)
                .label(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.theme_override = ov;
                    cx.notify();
                }));
            if active {
                btn.primary()
            } else {
                btn.secondary()
            }
        });

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .rounded(px(14.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.border)
                    .child(flow),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("pf-demo-replay")
                            .primary()
                            .size(ButtonSize::Sm)
                            .label("Replay")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.playing = true;
                                this.scrub_ms = 0;
                                this.replay_seq = this.replay_seq.wrapping_add(1);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("pf-demo-playpause")
                            .secondary()
                            .size(ButtonSize::Sm)
                            .label(if self.playing { "Pause" } else { "Play" })
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.playing {
                                    this.playing = false;
                                    if this.scrub_ms == 0 || this.scrub_ms >= TIMELINE_TOTAL_MS {
                                        this.scrub_ms = 4000;
                                    }
                                } else {
                                    this.playing = true;
                                    this.replay_seq = this.replay_seq.wrapping_add(1);
                                }
                                cx.notify();
                            })),
                    )
                    .children(theme_btns),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_3()
                    .child(scrubber)
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(muted)
                            .child(if self.playing {
                                "Live (0..6000ms)".to_owned()
                            } else {
                                format!("{}ms / {}ms", self.scrub_ms, TIMELINE_TOTAL_MS)
                            }),
                    ),
            )
            .child(div().flex().flex_wrap().gap_2().children(presets))
    }
}
