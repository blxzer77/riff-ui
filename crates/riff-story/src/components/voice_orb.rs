//! Voice Orb: story cells + interactive state-cycling demo.

use gpui_kit::*;
use riff_ui::button::{Button, ButtonSize};
use riff_ui::voice_orb::{VoiceOrb, VoiceOrbLabel, VoiceOrbLabels, VoiceOrbPin, VoiceOrbState};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "state",
    "level",
    "size",
    "dots",
    "accent",
    "inkColor",
    "label",
    "interactive",
    "pressable",
];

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

    let state = match props.str("state") {
        Some(s) => VoiceOrbState::from_id(s).ok_or_else(|| format!("unknown state {s:?}"))?,
        None => VoiceOrbState::Idle,
    };

    let mut orb = VoiceOrb::new(SharedString::from(format!("story-{id}")))
        .state(state)
        .interactive(props.bool_or("interactive", true));

    if let Some(level) = props.f32("level") {
        orb = orb.level(level);
    }
    if let Some(size) = props.f32("size") {
        orb = orb.size(size);
    }
    if let Some(dots) = props.i64("dots") {
        if dots <= 0 {
            return Err(format!("dots must be positive, got {dots}"));
        }
        orb = orb.dots(dots as usize);
    }
    if let Some(accent) = props.str("accent") {
        orb = orb.accent(parse_hex(accent)?);
    }
    if let Some(ink) = props.str("inkColor") {
        orb = orb.ink_color(parse_hex(ink)?);
    }

    let label = if let Some(obj) = props.object("label") {
        const LABEL_KEYS: &[&str] = &["idle", "listening", "thinking", "speaking"];
        if let Some(unknown) = obj.keys().find(|k| !LABEL_KEYS.contains(k)) {
            return Err(format!("unknown label key {unknown:?}"));
        }
        let mut overrides = VoiceOrbLabels::new();
        if let Some(s) = obj.str("idle") {
            overrides = overrides.idle(s.to_owned());
        }
        if let Some(s) = obj.str("listening") {
            overrides = overrides.listening(s.to_owned());
        }
        if let Some(s) = obj.str("thinking") {
            overrides = overrides.thinking(s.to_owned());
        }
        if let Some(s) = obj.str("speaking") {
            overrides = overrides.speaking(s.to_owned());
        }
        VoiceOrbLabel::Custom(overrides)
    } else if !props.bool_or("label", true) {
        VoiceOrbLabel::Hidden
    } else {
        VoiceOrbLabel::Default
    };
    orb = orb.label(label);

    if props.bool("pressable") {
        orb = orb.on_press(|_, _| {});
    }

    let vo_pin = VoiceOrbPin {
        freeze: pin.freeze,
        hovered: matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)),
        pressed: pin.state == Some(PinnedState::Active),
        focus_visible: pin.state == Some(PinnedState::Focus),
    };
    if vo_pin.freeze.is_some() || vo_pin.hovered || vo_pin.pressed || vo_pin.focus_visible {
        orb = orb.pin(vo_pin);
    }

    Ok(orb.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    state: VoiceOrbState,
    violet_accent: bool,
    show_label: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            state: VoiceOrbState::Idle,
            violet_accent: false,
            show_label: true,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let mut orb = VoiceOrb::new("vo-demo")
            .state(self.state)
            .size(220.0)
            .label(self.show_label)
            .on_press(move |_, cx| {
                entity.update(cx, |this, cx| {
                    this.state = this.state.next();
                    cx.notify();
                });
            });
        if self.violet_accent {
            orb = orb.accent(rgb(0x7c5cff).into());
        }

        let state_buttons = [
            ("Idle", VoiceOrbState::Idle),
            ("Listening", VoiceOrbState::Listening),
            ("Thinking", VoiceOrbState::Thinking),
            ("Speaking", VoiceOrbState::Speaking),
        ]
        .into_iter()
        .map(|(text, target)| {
            let active = self.state == target;
            let btn = Button::new(SharedString::from(format!("vo-demo-{}", target.as_str())))
                .size(ButtonSize::Sm)
                .label(text)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.state = target;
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
            .items_center()
            .gap_4()
            .child(orb)
            .child(div().flex().flex_wrap().gap_2().children(state_buttons))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("vo-demo-accent")
                            .secondary()
                            .size(ButtonSize::Sm)
                            .label(if self.violet_accent {
                                "Accent: Violet"
                            } else {
                                "Accent: Default"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.violet_accent = !this.violet_accent;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("vo-demo-label")
                            .secondary()
                            .size(ButtonSize::Sm)
                            .label(if self.show_label {
                                "Hide label"
                            } else {
                                "Show label"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.show_label = !this.show_label;
                                cx.notify();
                            })),
                    ),
            )
    }
}
