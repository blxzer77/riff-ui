//! CodeBlock: story cells matching `stories/code-block.json` plus a live demo.

use gpui_kit::*;
use riff_ui::code_block::{CodeBlock, CodeBlockPin};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "code",
    "language",
    "filename",
    "showLineNumbers",
    "highlightLines",
    "wrap",
    "maxHeight",
    "copyable",
];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let code = props
        .str("code")
        .ok_or_else(|| "missing code prop".to_owned())?;

    let mut cb = CodeBlock::new(
        SharedString::from(format!("story-cb-{id}")),
        code.to_owned(),
    );
    if let Some(lang) = props.str("language") {
        cb = cb.language(lang.to_owned());
    }
    if let Some(filename) = props.str("filename") {
        cb = cb.filename(filename.to_owned());
    }
    if props.bool("showLineNumbers") {
        cb = cb.show_line_numbers(true);
    }
    if let Some(lines) = props.i64s("highlightLines") {
        cb = cb.highlight_lines(lines.into_iter().filter(|&n| n > 0).map(|n| n as usize));
    }
    if props.bool("wrap") {
        cb = cb.wrap(true);
    }
    if let Some(mh) = props.f32("maxHeight") {
        cb = cb.max_height(px(mh));
    }
    if props.keys().any(|k| k == "copyable") {
        cb = cb.copyable(props.bool_or("copyable", true));
    }
    if let Some(w) = props.f32("width") {
        cb = cb.w(px(w));
    }

    let mut cpin = CodeBlockPin::default();
    match pin.state {
        Some(PinnedState::Hover | PinnedState::Active) => cpin.copy_hover = true,
        Some(PinnedState::Focus) => cpin.copy_focus = true,
        None => {}
    }
    cb = cb.pin(cpin);

    Ok(cb.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    copied_count: usize,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak = cx.entity().downgrade();
        let count = self.copied_count;

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .max_w(px(560.))
            .child(
                CodeBlock::new(
                    "demo-code-block",
                    "import { defineAgent } from \"@acme/agents\";\n\nexport const reviewer = defineAgent({\n  name: \"Code reviewer\",\n  model: \"claude-opus\",\n  tools: [\"github\", \"linear\"],\n  // Ask before anything leaves the repo\n  approval: { required: true, timeout: \"2h\" },\n  maxSteps: 24,\n});",
                )
                .language("ts")
                .filename("agents/reviewer.ts")
                .show_line_numbers(true)
                .highlight_lines([7, 8])
                .on_copy(move |_, _, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        this.copied_count += 1;
                        cx.notify();
                    });
                }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("Copied {count} time(s)")),
            )
    }
}
