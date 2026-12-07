use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::chat_composer::{ApprovalState, ChatComposer, ChatComposerPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const PIN_TRACE: [f32; 16] = [
    0.0, 0.0, 0.0, 0.25, 0.6, 0.9, 0.5, 0.35, 0.85, 1.0, 0.65, 0.4, 0.75, 0.55, 0.3, 0.2,
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(
            key,
            "width" | "folder" | "pin_message" | "pin_model" | "pin_approval" | "pin_recording"
        ) {
            return Err(format!("unknown chat-composer prop: {key}"));
        }
    }

    let width = props.f32("width").unwrap_or(560.0);
    let folder = props.str("folder");
    let pin_message = props.str("pin_message");
    let pin_model = props.str("pin_model");
    let pin_approval = match props.str("pin_approval") {
        None => None,
        Some("idle") => Some(ApprovalState::Idle),
        Some("loading") => Some(ApprovalState::Loading),
        Some("done") => Some(ApprovalState::Done),
        Some(other) => return Err(format!("unknown pin_approval value: {other}")),
    };
    let pin_recording = props.bool("pin_recording");

    let mut comp = ChatComposer::new(id.to_owned()).width(px(width));
    if let Some(f) = folder {
        comp = comp.folder(f.to_owned());
    }

    let mut cpin = ChatComposerPin {
        message: pin_message.map(|s| s.to_owned().into()),
        selected_model: pin_model.map(|s| s.to_owned().into()),
        approval: pin_approval,
        recording: pin_recording.then_some(true),
        freeze: pin.freeze,
        ..Default::default()
    };
    if pin_recording {
        cpin.heard = Some("Draft a short update for the team".into());
        cpin.trace = Some(PIN_TRACE);
    }

    comp = comp.pin(cpin);
    Ok(comp.into_any_element())
}

struct ChatComposerDemoView {
    log: Vec<String>,
}

impl Render for ChatComposerDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let e1 = cx.entity().clone();
        let e2 = cx.entity().clone();
        let e3 = cx.entity().clone();
        let e4 = cx.entity().clone();
        let e5 = cx.entity().clone();
        let e6 = cx.entity().clone();

        div()
            .pt(px(180.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ChatComposer::new("chat-composer-demo")
                    .on_send(move |msg, model, _, cx| {
                        e1.update(cx, |v, cx| {
                            v.log.push(format!("Sent ({model}): {msg}"));
                            cx.notify();
                        });
                    })
                    .on_model_change(move |m, _, cx| {
                        e2.update(cx, |v, cx| {
                            v.log.push(format!("Model: {}", m.name));
                            cx.notify();
                        });
                    })
                    .on_folder_change(move |f, _, cx| {
                        e3.update(cx, |v, cx| {
                            v.log.push(format!("Folder: {}", f.unwrap_or("none")));
                            cx.notify();
                        });
                    })
                    .on_apps_change(move |ids, _, cx| {
                        let list = ids
                            .iter()
                            .map(|s| s.as_ref())
                            .collect::<Vec<_>>()
                            .join(", ");
                        e4.update(cx, |v, cx| {
                            v.log.push(format!("Connected apps: [{list}]"));
                            cx.notify();
                        });
                    })
                    .on_attach(move |_, cx| {
                        e5.update(cx, |v, cx| {
                            v.log.push("Attach clicked".into());
                            cx.notify();
                        });
                    })
                    .on_request_approval(move |_, cx| {
                        e6.update(cx, |v, cx| {
                            v.log.push("Requested unrestricted access".into());
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(
                        self.log
                            .last()
                            .cloned()
                            .unwrap_or_else(|| "Try typing, switching models/folders/apps, requesting approval, or voice input.".into()),
                    ),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| ChatComposerDemoView { log: Vec::new() }).into()
}
