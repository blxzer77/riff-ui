//! EmptyState: story cells matching `stories/empty-state.json` plus a live demo.

use gpui_kit::*;
use riff_ui::button::{Button, ButtonIcon};
use riff_ui::empty_state::EmptyState;
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "height",
    "title",
    "text",
    "icon",
    "action",
    "actionIcon",
    "actions",
    "bare",
    "tall",
];

fn icon_path(name: &str) -> Result<ButtonIcon, String> {
    let valid = matches!(name, "search" | "folder" | "plus" | "calendar" | "inbox");
    if !valid {
        return Err(format!("unknown icon {name:?}"));
    }
    Ok(ButtonIcon::path(format!("icons/{name}.svg")))
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let title = props
        .str("title")
        .ok_or_else(|| "missing title prop".to_owned())?;

    let mut es = EmptyState::new(title.to_owned());
    if let Some(text) = props.str("text") {
        es = es.text(text.to_owned());
    }
    if let Some(icon) = props.str("icon") {
        if icon == "none" {
            es = es.no_icon();
        } else {
            es = es.icon(icon_path(icon)?);
        }
    }
    if props.bool("bare") {
        es = es.bare(true);
    }
    if props.bool("tall") {
        es = es.tall(true);
    }

    if let Some(actions) = props.objects("actions") {
        for (i, a) in actions.into_iter().enumerate() {
            let label = a
                .str("label")
                .ok_or_else(|| "action missing label".to_owned())?;
            let mut btn = Button::new(SharedString::from(format!("{id}-act-{i}")))
                .label(label.to_owned())
                .small();
            btn = match a.str("variant").unwrap_or("secondary") {
                "primary" => btn.primary(),
                "secondary" => btn.secondary(),
                "ghost" => btn.ghost(),
                "destructive" => btn.destructive(),
                other => return Err(format!("unknown action variant {other:?}")),
            };
            es = es.action(btn);
        }
    } else if let Some(action_label) = props.str("action") {
        let mut btn = Button::new(SharedString::from(format!("{id}-act")))
            .label(action_label.to_owned())
            .secondary()
            .small();
        if let Some(ic) = props.str("actionIcon") {
            btn = btn.icon(icon_path(ic)?);
        }
        es = es.action(btn);
    }

    if let Some(h) = props.f32("height") {
        let w = props.f32("width").unwrap_or(380.);
        return Ok(div().w(px(w)).h(px(h)).child(es).into_any_element());
    }
    if let Some(w) = props.f32("width") {
        es = es.w(px(w));
    }
    Ok(es.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    clicks: usize,
    bare: bool,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak_act = cx.entity().downgrade();
        let weak_toggle = cx.entity().downgrade();
        let clicks = self.clicks;
        let bare = self.bare;

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .max_w(px(520.))
            .child(
                div().flex().items_center().gap(px(8.)).child(
                    Button::new("demo-est-toggle")
                        .label(if bare {
                            "Switch to framed"
                        } else {
                            "Switch to bare"
                        })
                        .secondary()
                        .small()
                        .on_click(move |_, _, cx| {
                            let _ = weak_toggle.update(cx, |this, cx| {
                                this.bare = !this.bare;
                                cx.notify();
                            });
                        }),
                ),
            )
            .child(
                EmptyState::new("No schedules yet")
                    .text("Runs you ask an agent to repeat show up here, with their next time.")
                    .bare(bare)
                    .action(
                        Button::new("demo-est-new")
                            .label("New schedule")
                            .secondary()
                            .small()
                            .icon(ButtonIcon::path("icons/plus.svg"))
                            .on_click(move |_, _, cx| {
                                let _ = weak_act.update(cx, |this, cx| {
                                    this.clicks += 1;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("Action clicked {clicks} time(s)")),
            )
    }
}
