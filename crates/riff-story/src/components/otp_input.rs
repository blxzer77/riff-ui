//! OtpInput: story cells matching `stories/otp-input.json` plus a live demo.

use gpui_kit::*;
use riff_ui::otp_input::{OtpAlign, OtpInput, OtpInputPinState, OtpSeparator, OtpStatus};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "length",
    "separator",
    "numeric",
    "defaultValue",
    "status",
    "errorMessage",
    "successLabel",
    "resend",
    "resendIn",
    "resendReady",
    "align",
    "disabled",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let status = match props.str("status") {
        None | Some("idle") => OtpStatus::Idle,
        Some("verifying") => OtpStatus::Verifying,
        Some("error") => OtpStatus::Error,
        Some("success") => OtpStatus::Success,
        Some(other) => return Err(format!("unknown status {other:?}")),
    };
    let align = match props.str("align") {
        None | Some("start") => OtpAlign::Start,
        Some("center") => OtpAlign::Center,
        Some(other) => return Err(format!("unknown align {other:?}")),
    };
    let separator = if props.bool("separator") {
        OtpSeparator::Middle
    } else if let Some(n) = props.i64("separator") {
        OtpSeparator::Every(n.max(1) as usize)
    } else {
        OtpSeparator::None
    };

    let mut otp = OtpInput::new(SharedString::from(format!("story-otp-{id}")))
        .status(status)
        .align(align)
        .separator(separator);
    if let Some(w) = props.f32("width") {
        otp = otp.w(px(w));
    }
    if let Some(len) = props.i64("length") {
        otp = otp.length(len.max(1) as usize);
    }
    if !props.bool_or("numeric", true) {
        otp = otp.numeric(false);
    }
    if let Some(dv) = props.str("defaultValue") {
        otp = otp.default_value(dv.to_owned());
    }
    if let Some(msg) = props.str("errorMessage") {
        otp = otp.error_message(msg.to_owned());
    }
    if let Some(lbl) = props.str("successLabel") {
        otp = otp.success_label(lbl.to_owned());
    }
    if props.bool("resend") {
        let secs = if props.bool("resendReady") {
            0
        } else {
            props.i64("resendIn").unwrap_or(30).max(0) as u32
        };
        otp = otp.resend_in(secs);
    }
    if props.bool("disabled") {
        otp = otp.disabled(true);
    }
    if pin.state.is_some() || props.bool("resendReady") {
        otp = otp.force_state(OtpInputPinState {
            focused: pin.state == Some(PinnedState::Focus),
            active_index: None,
            resend_ready: props.bool("resendReady"),
        });
    }
    if let Some(at) = pin.freeze {
        otp = otp.freeze_motion_at(at);
    }

    Ok(otp.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    code: String,
    status: OtpStatus,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            code: String::new(),
            status: OtpStatus::Idle,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(360.))
            .child(
                OtpInput::new("demo-otp")
                    .separator(OtpSeparator::Middle)
                    .value(self.code.clone())
                    .status(self.status)
                    .error_message("Try code 123456 to verify.")
                    .resend_in(15)
                    .auto_focus(true)
                    .on_change({
                        let weak = weak.clone();
                        move |next, _, cx| {
                            let s = next.to_owned();
                            _ = weak.update(cx, |this, cx| {
                                this.code = s;
                                if this.status == OtpStatus::Error {
                                    this.status = OtpStatus::Idle;
                                }
                                cx.notify();
                            });
                        }
                    })
                    .on_complete({
                        let weak = weak.clone();
                        move |code, _, cx| {
                            let ok = code == "123456";
                            _ = weak.update(cx, |this, cx| {
                                this.status = if ok {
                                    OtpStatus::Success
                                } else {
                                    OtpStatus::Error
                                };
                                cx.notify();
                            });
                        }
                    }),
            )
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "code={:?} · status={:?} (hint: 123456)",
                self.code, self.status
            )))
    }
}
