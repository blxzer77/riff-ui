use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};
use riff_ui::inline_diff::{DiffSegment, InlineDiff, InlineDiffPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "original",
    "suggested",
    "changes",
    "label",
    "width",
    "pin_done",
];

const CHANGE_PROPS: &[&str] = &["type", "text", "remove", "insert"];

const DEMO_LABEL: &str = "Suggested by AI · Make it shorter";
const DEMO_ORIGINAL: &str = "Hi everyone, we are very excited to announce that the new dashboard is now available for all users. It loads a lot faster than before, and you can now export any report to CSV with just a single click. Let us know what you think!";
const DEMO_SUGGESTED: &str = "Hi everyone, the new dashboard is now live for all users. It loads twice as fast, and you can now export any report to CSV in one click. Let us know what you think!";

fn parse_segment(p: &Props) -> Result<DiffSegment, String> {
    if let Some(unknown) = p.keys().find(|k| !CHANGE_PROPS.contains(k)) {
        return Err(format!("unknown inline-diff segment prop {unknown:?}"));
    }
    match p.str("type").ok_or("segment.type must be a string")? {
        "equal" => {
            let text = p.str("text").ok_or("equal segment.text must be a string")?;
            Ok(DiffSegment::equal(text.to_owned()))
        }
        "change" => {
            let remove = p.str("remove").unwrap_or("");
            let insert = p.str("insert").unwrap_or("");
            Ok(DiffSegment::change(remove.to_owned(), insert.to_owned()))
        }
        other => Err(format!("unknown inline-diff segment type {other:?}")),
    }
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown inline-diff prop {unknown:?}"));
    }

    let mut el = InlineDiff::new(format!("story-id-{id}"));

    if let Some(original) = props.str("original") {
        el = el.original(original.to_owned());
    }
    if let Some(suggested) = props.str("suggested") {
        el = el.suggested(suggested.to_owned());
    }
    if let Some(changes) = props.objects("changes") {
        let parsed = changes
            .iter()
            .map(parse_segment)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.changes(parsed);
    }
    if let Some(label) = props.str("label") {
        el = el.label(label.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if let Some(done_mode) = props.str("pin_done") {
        let id_pin = match done_mode {
            "accept_all" => InlineDiffPin {
                accept_all: true,
                ..Default::default()
            },
            "reject_all" => InlineDiffPin {
                reject_all: true,
                ..Default::default()
            },
            other => return Err(format!("unknown pin_done {other:?}")),
        };
        el = el.pin(id_pin);
    }

    Ok(el.into_any_element())
}

struct InlineDiffDemoView {
    epoch: usize,
    output: String,
    done: bool,
}

impl Render for InlineDiffDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_c = cx.entity().clone();
        let this_d = cx.entity().clone();
        let this_r = cx.entity().clone();

        div()
            .p(px(24.))
            .max_w(px(580.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                InlineDiff::new(format!("inline-diff-demo-{}", self.epoch))
                    .label(DEMO_LABEL)
                    .original(DEMO_ORIGINAL)
                    .suggested(DEMO_SUGGESTED)
                    .on_change(move |text, _, cx| {
                        let owned = text.to_owned();
                        this_c.update(cx, |v, cx| {
                            v.output = owned;
                            v.done = false;
                            cx.notify();
                        });
                    })
                    .on_done(move |text, _, cx| {
                        let owned = text.to_owned();
                        this_d.update(cx, |v, cx| {
                            v.output = owned;
                            v.done = true;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(if self.done {
                                "Status: All changes reviewed"
                            } else {
                                "Click a change or press Tab / Shift+Tab, Y / Enter, N / Backspace, Esc."
                            }),
                    )
                    .child(
                        div()
                            .id("inline-diff-demo-reset")
                            .role(Role::Button)
                            .h(px(26.))
                            .px(px(10.))
                            .rounded(px(7.))
                            .border_1()
                            .border_color(theme.border)
                            .flex()
                            .items_center()
                            .cursor(CursorStyle::PointingHand)
                            .text_size(px(12.))
                            .text_color(theme.ink)
                            .on_click(move |_, _, cx| {
                                this_r.update(cx, |v, cx| {
                                    v.epoch += 1;
                                    v.output = DEMO_ORIGINAL.to_owned();
                                    v.done = false;
                                    cx.notify();
                                });
                            })
                            .child("Reset"),
                    ),
            )
            .child(
                div()
                    .p(px(12.))
                    .rounded(px(10.))
                    .bg(theme.subtle)
                    .text_size(px(12.5))
                    .line_height(px(19.))
                    .text_color(theme.muted)
                    .child(self.output.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    AnyView::from(cx.new(|_| InlineDiffDemoView {
        epoch: 0,
        output: DEMO_ORIGINAL.to_owned(),
        done: false,
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);
