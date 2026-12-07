use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::email_draft::{DraftContact, DraftLink, DraftTone, EmailDraft};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if key != "variant" {
            return Err(format!("unknown email-draft prop: {key}"));
        }
    }
    let draft = match props.str("variant").unwrap_or("default") {
        "default" => EmailDraft::new(id.to_owned()),
        "no-attachment" => EmailDraft::new(id.to_owned())
            .reference("INV-4091")
            .account("Kestrel Labs")
            .amount("$2,400")
            .status(Some("Overdue 3 days"))
            .agent("Billing agent")
            .contacts([DraftContact::new("Maya Lin", "maya@kestrel.dev")])
            .attachment(None::<&str>)
            .tones([
                DraftTone::new("friendly", "Friendly", |c| {
                    let first = c.name.split_whitespace().next().unwrap_or("");
                    format!(
                        "Hi {first}, quick reminder that invoice INV-4091 ($2,400) was due three days ago. You can settle it online here:"
                    )
                }),
                DraftTone::new("short", "Short", |c| {
                    let first = c.name.split_whitespace().next().unwrap_or("");
                    format!("Hi {first}, invoice INV-4091 ($2,400) is 3 days past due:")
                }),
            ])
            .link(DraftLink::new("Pay invoice", "#")),
        other => return Err(format!("unknown email-draft variant: {other}")),
    };
    Ok(div().w(px(520.)).child(draft).into_any_element())
}

struct EmailDraftDemoView {
    status: String,
}

impl Render for EmailDraftDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this_s = cx.entity().clone();
        let this_d = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                EmailDraft::new("ed-demo")
                    .on_send(move |mail, _, cx| {
                        let summary = format!(
                            "Sent to {} <{}> (attachment: {})",
                            mail.to.name,
                            mail.to.email,
                            mail.attachment.as_deref().unwrap_or("none")
                        );
                        this_s.update(cx, |v, cx| {
                            v.status = summary;
                            cx.notify();
                        });
                    })
                    .on_discard(move |_, cx| {
                        this_d.update(cx, |v, cx| {
                            v.status = "Draft discarded (click Undo to restore)".into();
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
    cx.new(|_| EmailDraftDemoView {
        status: "Switch recipient or tone, click paragraph/pencil to edit inline, remove attachment, or Send / Discard".into(),
    })
    .into()
}
