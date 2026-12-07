use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::theme::RiffTheme;
use riff_ui::tips_panel::{Tip, TipTextPart, TipsPanel};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

fn sample_tips() -> Vec<Tip> {
    vec![
        Tip::new("cmd", "Jump anywhere fast", "", "Try shortcut")
            .description_parts([
                TipTextPart::Text("Press ".into()),
                TipTextPart::Kbd("⌘K".into()),
                TipTextPart::Text(" to search pages, run commands or switch workspaces.".into()),
            ])
            .done_label("Tried")
            .primary(true),
        Tip::new(
            "sync",
            "Sync your calendar",
            "See upcoming meetings right beside your daily notes.",
            "Connect",
        )
        .done_label("Connected"),
        Tip::new(
            "invite",
            "Invite teammates",
            "Share drafts and leave inline comments together.",
            "Send invites",
        )
        .done_label("Sent"),
    ]
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "width" | "pin_done" | "with_close") {
            return Err(format!("unknown tips-panel prop: {key}"));
        }
    }

    let width = props.f32("width").unwrap_or(680.0);
    let with_close = props.bool_or("with_close", true);
    let pin_done: Vec<String> = props
        .strings("pin_done")
        .unwrap_or_default()
        .into_iter()
        .map(ToOwned::to_owned)
        .collect();

    let mut panel = TipsPanel::new(id.to_owned(), sample_tips())
        .title("Quick tips")
        .width(px(width))
        .initial_done(pin_done);
    if with_close {
        panel = panel.on_close(|_, _| {});
    }

    Ok(panel.into_any_element())
}

struct TipsDemoView {
    status: String,
}

impl Render for TipsDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                TipsPanel::new("tips-demo", sample_tips())
                    .title("Quick tips")
                    .on_close(move |_, cx| {
                        this.update(cx, |v, cx| {
                            v.status = "Close clicked".into();
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| TipsDemoView {
        status: "Click any tip button to mark it done".into(),
    })
    .into()
}
