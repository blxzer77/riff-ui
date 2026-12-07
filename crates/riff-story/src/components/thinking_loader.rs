//! ThinkingLoader: story cells matching `stories/thinking-loader.json` plus a live demo.

use gpui_kit::*;
use riff_ui::button::Button;
use riff_ui::thinking_loader::{
    ThinkingLoader, ThinkingLoaderPin, ThinkingLoaderSize, ThinkingLoaderVariant,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["phases", "phase", "done", "doneLabel", "size", "variant"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }

    let mut tl = ThinkingLoader::new(SharedString::from(format!("story-tl-{id}")));

    if let Some(phases) = props.strings("phases") {
        tl = tl.phases(phases.into_iter().map(str::to_owned));
    }
    if let Some(phase) = props.i64("phase") {
        tl = tl.phase(phase.max(0) as usize);
    }
    if props.bool("done") {
        tl = tl.done(true);
    }
    if let Some(dl) = props.str("doneLabel") {
        tl = tl.done_label(dl.to_owned());
    }
    if let Some(size) = props.str("size") {
        tl = tl.size(match size {
            "sm" => ThinkingLoaderSize::Sm,
            "md" => ThinkingLoaderSize::Md,
            other => return Err(format!("unknown size {other:?}")),
        });
    }
    if let Some(variant) = props.str("variant") {
        tl = tl.variant(match variant {
            "pill" => ThinkingLoaderVariant::Pill,
            "plain" => ThinkingLoaderVariant::Plain,
            other => return Err(format!("unknown variant {other:?}")),
        });
    }

    if let Some(freeze) = pin.freeze {
        tl = tl.pin(ThinkingLoaderPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }

    Ok(tl.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    done: bool,
    plain: bool,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let done = self.done;
        let plain = self.plain;
        let w_done = cx.entity().downgrade();
        let w_var = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(16.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("demo-tl-done")
                            .label(if done { "Restart" } else { "Mark done" })
                            .secondary()
                            .small()
                            .on_click(move |_, _, cx| {
                                let _ = w_done.update(cx, |this, cx| {
                                    this.done = !this.done;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("demo-tl-var")
                            .label(if plain {
                                "Pill variant"
                            } else {
                                "Plain variant"
                            })
                            .secondary()
                            .small()
                            .on_click(move |_, _, cx| {
                                let _ = w_var.update(cx, |this, cx| {
                                    this.plain = !this.plain;
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                ThinkingLoader::new("demo-thinking-loader")
                    .interval_ms(1800)
                    .loop_phases(true)
                    .done(done)
                    .variant(if plain {
                        ThinkingLoaderVariant::Plain
                    } else {
                        ThinkingLoaderVariant::Pill
                    }),
            )
    }
}
