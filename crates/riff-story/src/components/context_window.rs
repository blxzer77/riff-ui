//! Context Window: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div, px, rgb,
};
use riff_ui::context_window::{
    ContextItem, ContextModelIcon, ContextPart, ContextWindow, ContextWindowPin,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const ROOT_PROPS: &[&str] = &[
    "width",
    "title",
    "limit",
    "model",
    "model_icon",
    "warn_at",
    "cells",
    "columns",
    "action_label",
    "open_part",
    "hovered_part",
    "parts",
];

const PART_PROPS: &[&str] = &[
    "id", "label", "tokens", "items", "locked", "compact", "color",
];

const ITEM_PROPS: &[&str] = &["id", "label", "tokens"];

fn parse_hex_color(raw: &str) -> Result<Hsla, String> {
    let hex_str = raw
        .strip_prefix('#')
        .ok_or_else(|| format!("expected #rrggbb color, got {raw:?}"))?;
    if hex_str.len() != 6 {
        return Err(format!("expected 6-digit hex color, got {raw:?}"));
    }
    let val = u32::from_str_radix(hex_str, 16).map_err(|_| format!("invalid hex color {raw:?}"))?;
    Ok(rgb(val).into())
}

fn parse_item(raw: &Props) -> Result<ContextItem, String> {
    if let Some(unknown) = raw.keys().find(|k| !ITEM_PROPS.contains(k)) {
        return Err(format!("unknown context-window item prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("context item missing id")?;
    let label = raw.str("label").ok_or("context item missing label")?;
    let tokens = raw
        .i64("tokens")
        .ok_or("context item missing tokens")?
        .max(0) as u64;
    Ok(ContextItem::new(id.to_owned(), label.to_owned(), tokens))
}

fn parse_part(raw: &Props) -> Result<ContextPart, String> {
    if let Some(unknown) = raw.keys().find(|k| !PART_PROPS.contains(k)) {
        return Err(format!("unknown context-window part prop: {unknown}"));
    }
    let id = raw.str("id").ok_or("context part missing id")?;
    let label = raw.str("label").ok_or("context part missing label")?;
    let tokens = raw.i64("tokens").unwrap_or(0).max(0) as u64;
    let mut part = ContextPart::new(id.to_owned(), label.to_owned(), tokens);

    if let Some(raw_items) = raw.objects("items") {
        let items = raw_items
            .iter()
            .map(parse_item)
            .collect::<Result<Vec<_>, _>>()?;
        part = part.items(items);
    }
    if raw.bool("locked") {
        part = part.locked(true);
    }
    if let Some(share) = raw.f32("compact") {
        part = part.compact_share(share);
    } else if raw.bool("compact") {
        part = part.compact(true);
    }
    if let Some(color) = raw.str("color") {
        part = part.color(parse_hex_color(color)?);
    }
    Ok(part)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown context-window prop: {unknown}"));
    }
    let limit = props
        .i64("limit")
        .ok_or("context-window missing limit")?
        .max(0) as u64;
    let raw_parts = props
        .objects("parts")
        .ok_or("context-window missing parts array")?;
    let parts = raw_parts
        .iter()
        .map(parse_part)
        .collect::<Result<Vec<_>, _>>()?;

    let width = props.f32("width").unwrap_or(360.0);
    let mut el = ContextWindow::new(format!("story-cw-{id}"), limit, parts)
        .width(px(width))
        .pin(ContextWindowPin {
            hovered_part: props.str("hovered_part").map(|s| s.to_owned().into()),
            open_part: props.str("open_part").map(|s| s.to_owned().into()),
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
        });

    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(model) = props.str("model") {
        el = el.model(model.to_owned());
    }
    if let Some(icon) = props.str("model_icon") {
        let parsed = match icon {
            "claude" => ContextModelIcon::Claude,
            "openai" => ContextModelIcon::OpenAi,
            "gemini" => ContextModelIcon::Gemini,
            other => return Err(format!("unknown context-window model_icon: {other}")),
        };
        el = el.model_icon(parsed);
    }
    if let Some(warn_at) = props.f32("warn_at") {
        el = el.warn_at(warn_at);
    }
    if let Some(cells) = props.i64("cells") {
        el = el.cells(cells.max(1) as usize);
    }
    if let Some(columns) = props.i64("columns") {
        el = el.columns(columns.max(1) as usize);
    }
    if let Some(label) = props.str("action_label") {
        el = el.action_button(label.to_owned(), |_, _| {});
    }

    Ok(div().w(px(width)).child(el).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct ContextWindowDemo {
    revision: usize,
    last: String,
}

fn demo_parts() -> Vec<ContextPart> {
    vec![
        ContextPart::new("system", "System", 4_200).locked(true),
        ContextPart::new("memory", "Memory", 11_800),
        ContextPart::new("tools", "Tools", 26_400),
        ContextPart::with_items(
            "files",
            "Files",
            vec![
                ContextItem::new("f1", "src/auth/session.ts", 14_400),
                ContextItem::new("f2", "src/api/routes.ts", 11_800),
                ContextItem::new("f3", "docs/schema.sql", 9_200),
            ],
        ),
        ContextPart::new("conv", "Conversation", 97_800).compact(true),
    ]
}

impl Render for ContextWindowDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak_action = cx.entity().downgrade();
        let weak_reset = cx.entity().downgrade();
        let key = format!("cw-demo-{}", self.revision);

        let reset_btn = div()
            .id("cw-demo-reset")
            .role(Role::Button)
            .aria_label("Reset context window")
            .h(px(28.))
            .px(px(12.))
            .rounded_full()
            .bg(theme.subtle)
            .border_1()
            .border_color(theme.border)
            .flex()
            .items_center()
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.ink)
            .cursor(CursorStyle::PointingHand)
            .on_click(move |_, _, cx| {
                let _ = weak_reset.update(cx, |v, cx| {
                    v.revision += 1;
                    v.last = "Reset context window back to initial 175.6K tokens".into();
                    cx.notify();
                });
            })
            .child("Reset")
            .test_support();

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ContextWindow::new(key, 200_000, demo_parts())
                    .model("claude-opus-4-6")
                    .model_icon(ContextModelIcon::Claude)
                    .action_button("New chat", move |_, cx| {
                        let _ = weak_action.update(cx, |v, cx| {
                            v.revision += 1;
                            v.last = "Started a fresh chat session".into();
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(reset_btn)
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(self.last.clone()),
                    ),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| ContextWindowDemo {
        revision: 0,
        last: "Hover cells or rows, click Files to remove items, or Compact Conversation.".into(),
    })
    .into()
}
