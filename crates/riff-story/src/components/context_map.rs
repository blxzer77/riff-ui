//! Context Map: story cells matching `stories/context-map.json` + interactive demo.

use gpui_kit::*;
use riff_ui::context_map::{
    ContextAgent, ContextBlock, ContextBlockItem, ContextCompaction, ContextIcon, ContextKind,
    ContextMap, ContextMapPin, ContextView,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "title",
    "blocks",
    "limit",
    "model",
    "modelIcon",
    "agents",
    "agent",
    "compaction",
    "view",
    "status",
];

const BLOCK_PROPS: &[&str] = &["id", "label", "kind", "tokens", "detail", "icon", "items"];
const ITEM_PROPS: &[&str] = &["label", "icon"];
const AGENT_PROPS: &[&str] = &["id", "name", "model", "icon", "limit"];
const COMPACTION_PROPS: &[&str] = &["before", "summarized", "dropped", "summary"];

fn parse_kind(raw: &str) -> Result<ContextKind, String> {
    match raw {
        "system" => Ok(ContextKind::System),
        "tools" => Ok(ContextKind::Tools),
        "memory" => Ok(ContextKind::Memory),
        "file" => Ok(ContextKind::File),
        "chat" => Ok(ContextKind::Chat),
        "result" => Ok(ContextKind::Result),
        "summary" => Ok(ContextKind::Summary),
        other => Err(format!("unknown context kind {other:?}")),
    }
}

fn parse_block(raw: &Props) -> Result<ContextBlock, String> {
    if let Some(unknown) = raw.keys().find(|k| !BLOCK_PROPS.contains(k)) {
        return Err(format!("unknown block prop {unknown:?}"));
    }
    let id = raw.str("id").ok_or_else(|| "block missing id".to_owned())?;
    let label = raw
        .str("label")
        .ok_or_else(|| "block missing label".to_owned())?;
    let kind = parse_kind(
        raw.str("kind")
            .ok_or_else(|| "block missing kind".to_owned())?,
    )?;
    let tokens = raw
        .f32("tokens")
        .ok_or_else(|| "block missing tokens".to_owned())?;

    let mut blk = ContextBlock::new(id.to_owned(), label.to_owned(), kind, f64::from(tokens));
    if let Some(detail) = raw.str("detail") {
        blk = blk.detail(detail.to_owned());
    }
    if let Some(ic) = raw.str("icon") {
        blk = blk.icon(ContextIcon::lucide(ic));
    }
    if let Some(raw_items) = raw.objects("items") {
        let mut items = Vec::with_capacity(raw_items.len());
        for it in &raw_items {
            if let Some(unknown) = it.keys().find(|k| !ITEM_PROPS.contains(k)) {
                return Err(format!("unknown item prop {unknown:?}"));
            }
            let lbl = it
                .str("label")
                .ok_or_else(|| "block item missing label".to_owned())?;
            let mut item = ContextBlockItem::new(lbl.to_owned());
            if let Some(ic) = it.str("icon") {
                item = item.icon(ContextIcon::lucide(ic));
            }
            items.push(item);
        }
        blk = blk.items(items);
    }
    Ok(blk)
}

fn parse_agent(raw: &Props) -> Result<ContextAgent, String> {
    if let Some(unknown) = raw.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let id = raw.str("id").ok_or_else(|| "agent missing id".to_owned())?;
    let name = raw
        .str("name")
        .ok_or_else(|| "agent missing name".to_owned())?;
    let mut ag = ContextAgent::new(id.to_owned(), name.to_owned());
    if let Some(m) = raw.str("model") {
        ag = ag.model(m.to_owned());
    }
    if let Some(ic) = raw.str("icon") {
        ag = ag.icon(ContextIcon::lucide(ic));
    }
    if let Some(lim) = raw.f32("limit") {
        ag = ag.limit(f64::from(lim));
    }
    Ok(ag)
}

fn parse_compaction(raw: &Props) -> Result<ContextCompaction, String> {
    if let Some(unknown) = raw.keys().find(|k| !COMPACTION_PROPS.contains(k)) {
        return Err(format!("unknown compaction prop {unknown:?}"));
    }
    let raw_before = raw.objects("before").unwrap_or_default();
    let mut before = Vec::with_capacity(raw_before.len());
    for b in &raw_before {
        before.push(parse_block(b)?);
    }
    let mut comp = ContextCompaction::new(before);
    if let Some(s) = raw.strings("summarized") {
        comp = comp.summarized(s.into_iter().map(str::to_owned));
    }
    if let Some(d) = raw.strings("dropped") {
        comp = comp.dropped(d.into_iter().map(str::to_owned));
    }
    if let Some(sum_id) = raw.str("summary") {
        comp = comp.summary(sum_id.to_owned());
    }
    Ok(comp)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let raw_blocks = props.objects("blocks").unwrap_or_default();
    let mut blocks = Vec::with_capacity(raw_blocks.len());
    for b in &raw_blocks {
        blocks.push(parse_block(b)?);
    }
    let limit = props.f32("limit").unwrap_or(200_000.0);

    let mut el = ContextMap::new(
        SharedString::from(format!("story-cmp-{id}")),
        blocks,
        f64::from(limit),
    );
    if let Some(w) = props.f32("width") {
        el = el.width(px(w));
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(model) = props.str("model") {
        el = el.model(model.to_owned());
    }
    if let Some(ic) = props.str("modelIcon") {
        el = el.model_icon(ContextIcon::lucide(ic));
    }
    if let Some(raw_agents) = props.objects("agents") {
        let mut agents = Vec::with_capacity(raw_agents.len());
        for a in &raw_agents {
            agents.push(parse_agent(a)?);
        }
        el = el.agents(agents);
    }
    if let Some(agent) = props.str("agent") {
        el = el.agent(agent.to_owned());
    }
    if props.keys().any(|k| k == "compaction") {
        if let Some(comp_obj) = props.object("compaction") {
            el = el.compaction(Some(parse_compaction(&comp_obj)?));
        } else {
            el = el.compaction(None);
        }
    }
    if let Some(v) = props.str("view") {
        let view = match v {
            "before" => ContextView::Before,
            "after" => ContextView::After,
            other => return Err(format!("unknown context view {other:?}")),
        };
        el = el.view(view);
    }
    if let Some(st) = props.str("status") {
        el = el.status(st.to_owned());
    }
    if let Some(freeze) = pin.freeze {
        el = el.pin(ContextMapPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }

    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

fn demo_agents() -> Vec<ContextAgent> {
    vec![
        ContextAgent::new("planner", "Release Planner")
            .model("Claude Sonnet 4.5")
            .icon(ContextIcon::lucide("folder"))
            .limit(200_000.0),
        ContextAgent::new("worker", "Patch Worker")
            .model("Claude Opus 4.5")
            .icon(ContextIcon::lucide("file-code"))
            .limit(128_000.0),
    ]
}

fn demo_blocks(agent_id: &str) -> (Vec<ContextBlock>, Option<ContextCompaction>) {
    if agent_id == "worker" {
        return (
            vec![
                ContextBlock::new("sys", "System", ContextKind::System, 7_200.0),
                ContextBlock::new("tools", "Tools", ContextKind::Tools, 14_800.0)
                    .icon(ContextIcon::lucide("settings"))
                    .items([
                        ContextBlockItem::new("read_file").icon(ContextIcon::lucide("file-text")),
                        ContextBlockItem::new("search_repo").icon(ContextIcon::lucide("search")),
                        ContextBlockItem::new("run_tests").icon(ContextIcon::lucide("repeat")),
                    ]),
                ContextBlock::new("files", "billing.rs + 4", ContextKind::File, 44_000.0)
                    .icon(ContextIcon::lucide("file-code")),
                ContextBlock::new("chat", "Conversation", ContextKind::Chat, 29_500.0),
                ContextBlock::new("res", "Test output", ContextKind::Result, 18_400.0),
            ],
            None,
        );
    }

    let after = vec![
        ContextBlock::new("sys", "System", ContextKind::System, 8_400.0)
            .detail("Workspace instructions and safety guardrails"),
        ContextBlock::new("tools", "Tools", ContextKind::Tools, 15_600.0)
            .icon(ContextIcon::lucide("settings"))
            .items([
                ContextBlockItem::new("read_file").icon(ContextIcon::lucide("file-text")),
                ContextBlockItem::new("search_repo").icon(ContextIcon::lucide("search")),
                ContextBlockItem::new("run_tests").icon(ContextIcon::lucide("repeat")),
                ContextBlockItem::new("write_patch").icon(ContextIcon::lucide("pencil")),
            ]),
        ContextBlock::new("mem", "Memory", ContextKind::Memory, 11_200.0),
        ContextBlock::new("sum-1", "Session summary", ContextKind::Summary, 12_400.0)
            .detail("Distilled 22 prior turns and 4 tool logs"),
        ContextBlock::new("chat", "Recent turns", ContextKind::Chat, 19_800.0),
    ];

    let compaction = ContextCompaction::new([
        ContextBlock::new("sys", "System", ContextKind::System, 8_400.0),
        ContextBlock::new("tools", "Tools", ContextKind::Tools, 15_600.0),
        ContextBlock::new("mem", "Memory", ContextKind::Memory, 11_200.0),
        ContextBlock::new("old-chat", "Turns 1–22", ContextKind::Chat, 58_000.0),
        ContextBlock::new("old-res", "Test logs", ContextKind::Result, 36_000.0),
        ContextBlock::new(
            "stale-file",
            "legacy_schema.sql",
            ContextKind::File,
            24_000.0,
        ),
        ContextBlock::new("old-trace", "Debug trace", ContextKind::Result, 15_800.0),
    ])
    .summarized(["old-chat", "old-res"])
    .dropped(["stale-file", "old-trace"])
    .summary("sum-1");

    (after, Some(compaction))
}

struct Demo {
    agent: String,
    view: ContextView,
    status_log: String,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let (blocks, compaction) = demo_blocks(&self.agent);
        let entity_ag = cx.entity().downgrade();
        let entity_view = cx.entity().downgrade();
        let entity_sel = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                ContextMap::new("cmp-demo", blocks, 200_000.0)
                    .width(px(640.))
                    .agents(demo_agents())
                    .agent(self.agent.clone())
                    .compaction(compaction)
                    .view(self.view)
                    .on_agent_change(move |id, _, cx| {
                        let next = id.to_owned();
                        let _ = entity_ag.update(cx, |this, cx| {
                            this.agent = next.clone();
                            this.view = ContextView::After;
                            this.status_log = format!("Switched agent -> {next}");
                            cx.notify();
                        });
                    })
                    .on_view_change(move |v, _, cx| {
                        let _ = entity_view.update(cx, |this, cx| {
                            this.view = v;
                            this.status_log = format!("View -> {v:?}");
                            cx.notify();
                        });
                    })
                    .on_select(move |blk, _, cx| {
                        let msg = match blk {
                            Some(b) => format!("Pinned block: {} ({})", b.label, b.id),
                            None => "Unpinned block".to_owned(),
                        };
                        let _ = entity_sel.update(cx, |this, cx| {
                            this.status_log = msg;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status_log.clone()),
            )
    }
}

fn demo(_: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo {
        agent: "planner".to_owned(),
        view: ContextView::After,
        status_log:
            "Hover or click blocks to inspect, switch agents, or toggle Before / After compaction."
                .to_owned(),
    })
    .into()
}
