use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::memory_panel::{Memory, MemoryAction, MemoryPanel};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "title",
    "width",
    "max_height",
    "enabled",
    "default_enabled",
    "categories",
    "added_source",
    "action_label",
    "memories",
];

const MEMORY_PROPS: &[&str] = &["id", "text", "category", "source", "date", "paused"];

fn parse_memory(p: &Props) -> Result<Memory, String> {
    if let Some(unknown) = p.keys().find(|k| !MEMORY_PROPS.contains(k)) {
        return Err(format!("unknown memory prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("memory.id must be a string")?;
    let text = p.str("text").ok_or("memory.text must be a string")?;
    let category = p
        .str("category")
        .ok_or("memory.category must be a string")?;
    let mut mem =
        Memory::new(id.to_owned(), text.to_owned(), category.to_owned()).paused(p.bool("paused"));
    if let Some(source) = p.str("source") {
        mem = mem.source(source.to_owned());
    }
    if let Some(date) = p.str("date") {
        mem = mem.date(date.to_owned());
    }
    Ok(mem)
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown memory-panel prop {unknown:?}"));
    }

    let memories = props
        .objects("memories")
        .map(|arr| arr.iter().map(parse_memory).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut panel = MemoryPanel::new(format!("story-mp-{id}"), memories);

    if let Some(title) = props.str("title") {
        panel = panel.title(title.to_owned());
    }
    if let Some(w) = props.f32("width") {
        panel = panel.w(px(w));
    }
    if let Some(mh) = props.f32("max_height") {
        panel = panel.max_height(px(mh));
    }
    if props.keys().any(|k| k == "enabled") {
        panel = panel.enabled(props.bool("enabled"));
    }
    if props.keys().any(|k| k == "default_enabled") {
        panel = panel.default_enabled(props.bool("default_enabled"));
    }
    if let Some(cats) = props.strings("categories") {
        panel = panel.categories(cats.into_iter().map(ToOwned::to_owned));
    }
    if let Some(src) = props.str("added_source") {
        panel = panel.added_source(src.to_owned());
    }
    if let Some(label) = props.str("action_label") {
        panel = panel.action(MemoryAction::new(label.to_owned(), |_, _| {}));
    }

    Ok(panel.into_any_element())
}

struct MemoryDemoView {
    log: String,
}

impl Render for MemoryDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_en = cx.entity().clone();
        let this_add = cx.entity().clone();
        let this_edit = cx.entity().clone();
        let this_pause = cx.entity().clone();
        let this_forget = cx.entity().clone();
        let this_restore = cx.entity().clone();
        let this_act = cx.entity().clone();

        let initial = vec![
            Memory::new(
                "m1",
                "Prefers concise bullet summaries without preamble",
                "Preferences",
            )
            .source("From chat")
            .date("Oct 14"),
            Memory::new(
                "m2",
                "Report schedule timestamps in Asia/Shanghai (UTC+8)",
                "Preferences",
            )
            .source("You added")
            .date("Oct 12"),
            Memory::new(
                "m3",
                "Leads billing and webhook infrastructure at Acme",
                "Work",
            )
            .source("From chat")
            .date("Oct 10"),
            Memory::new(
                "m4",
                "Migrating checkout webhooks to idempotent v2 schema",
                "Projects",
            )
            .source("From chat")
            .date("Oct 6")
            .paused(true),
        ];

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                MemoryPanel::new("memory-panel-demo", initial)
                    .categories(["Preferences", "Work", "Projects"])
                    .action(MemoryAction::new("Export", move |_, cx| {
                        this_act.update(cx, |v, cx| {
                            v.log = "Export clicked".into();
                            cx.notify();
                        });
                    }))
                    .on_enabled_change(move |enabled, _, cx| {
                        this_en.update(cx, |v, cx| {
                            v.log = format!("Memory enabled: {enabled}");
                            cx.notify();
                        });
                    })
                    .on_add(move |mem, _, cx| {
                        let msg = format!("Added [{}]: {}", mem.category, mem.text);
                        this_add.update(cx, |v, cx| {
                            v.log = msg;
                            cx.notify();
                        });
                    })
                    .on_edit(move |id, text, _, cx| {
                        let msg = format!("Edited {id}: {text}");
                        this_edit.update(cx, |v, cx| {
                            v.log = msg;
                            cx.notify();
                        });
                    })
                    .on_pause(move |id, paused, _, cx| {
                        let msg = format!("{} {id}", if paused { "Paused" } else { "Resumed" });
                        this_pause.update(cx, |v, cx| {
                            v.log = msg;
                            cx.notify();
                        });
                    })
                    .on_forget(move |id, _, cx| {
                        let msg = format!("Forgot {id} (click Undo on tray to restore)");
                        this_forget.update(cx, |v, cx| {
                            v.log = msg;
                            cx.notify();
                        });
                    })
                    .on_restore(move |mem, _, cx| {
                        let msg = format!("Restored {}", mem.id);
                        this_restore.update(cx, |v, cx| {
                            v.log = msg;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    AnyView::from(cx.new(|_| {
        MemoryDemoView {
        log: "Toggle Use memory, filter/search, hover rows to edit/pause/forget, or add a memory."
            .into(),
    }
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);
