//! Memory Graph: story cells + interactive live demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::button::Button;
use riff_ui::memory_graph::{
    MemoryAgent, MemoryArtifact, MemoryCatalogTool, MemoryGraph, MemoryGraphPin, MemoryItem,
    MemoryLogo, MemoryTool,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "agent",
    "title",
    "memories",
    "tools",
    "using",
    "recalling",
    "learning",
    "catalog",
    "now",
    "width",
    "openMemory",
    "openTool",
];
const AGENT_PROPS: &[&str] = &["id", "name", "subtitle", "logo"];
const MEMORY_PROPS: &[&str] = &[
    "id", "text", "source", "tag", "via", "artifact", "learned", "used", "disabled", "outdated",
    "replaces", "related",
];
const ARTIFACT_PROPS: &[&str] = &["name", "kind", "logo"];
const TOOL_PROPS: &[&str] = &[
    "id", "name", "logo", "access", "scope", "note", "calls", "used", "disabled",
];
const CATALOG_PROPS: &[&str] = &["id", "name", "logo", "access", "scope", "note"];

fn parse_agent(props: &Props) -> Result<MemoryAgent, String> {
    if let Some(unknown) = props.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown memory-graph agent prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "memory-graph agent missing id".to_owned())?;
    let name = props
        .str("name")
        .ok_or_else(|| "memory-graph agent missing name".to_owned())?;
    let mut ag = MemoryAgent::new(id.to_owned(), name.to_owned());
    if let Some(sub) = props.str("subtitle") {
        ag = ag.subtitle(sub.to_owned());
    }
    if let Some(logo) = props.str("logo") {
        ag = ag.logo(MemoryLogo::brand(logo.to_owned()));
    }
    Ok(ag)
}

fn parse_artifact(props: &Props) -> Result<MemoryArtifact, String> {
    if let Some(unknown) = props.keys().find(|k| !ARTIFACT_PROPS.contains(k)) {
        return Err(format!("unknown memory-graph artifact prop {unknown:?}"));
    }
    let name = props
        .str("name")
        .ok_or_else(|| "memory-graph artifact missing name".to_owned())?;
    let mut art = MemoryArtifact::new(name.to_owned());
    if let Some(kind) = props.str("kind") {
        art = art.kind(kind.to_owned());
    }
    if let Some(logo) = props.str("logo") {
        art = art.logo(MemoryLogo::brand(logo.to_owned()));
    }
    Ok(art)
}

fn parse_memory(props: &Props) -> Result<MemoryItem, String> {
    if let Some(unknown) = props.keys().find(|k| !MEMORY_PROPS.contains(k)) {
        return Err(format!("unknown memory-graph memory prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "memory-graph memory missing id".to_owned())?;
    let text = props
        .str("text")
        .ok_or_else(|| "memory-graph memory missing text".to_owned())?;
    let mut m = MemoryItem::new(id.to_owned(), text.to_owned());
    if let Some(s) = props.str("source") {
        m = m.source(s.to_owned());
    }
    if let Some(t) = props.str("tag") {
        m = m.tag(t.to_owned());
    }
    if let Some(v) = props.str("via") {
        m = m.via(v.to_owned());
    }
    if let Some(art) = props.object("artifact") {
        m = m.artifact(parse_artifact(&art)?);
    }
    if let Some(l) = props.i64("learned") {
        m = m.learned(l);
    }
    if let Some(u) = props.i64("used") {
        m = m.used(u);
    }
    if props.bool("disabled") {
        m = m.disabled(true);
    }
    if props.bool("outdated") {
        m = m.outdated(true);
    }
    if let Some(r) = props.str("replaces") {
        m = m.replaces(r.to_owned());
    }
    if let Some(rel) = props.strings("related") {
        m = m.related(rel.into_iter().map(str::to_owned));
    }
    Ok(m)
}

fn parse_tool(props: &Props) -> Result<MemoryTool, String> {
    if let Some(unknown) = props.keys().find(|k| !TOOL_PROPS.contains(k)) {
        return Err(format!("unknown memory-graph tool prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "memory-graph tool missing id".to_owned())?;
    let name = props
        .str("name")
        .ok_or_else(|| "memory-graph tool missing name".to_owned())?;
    let mut t = MemoryTool::new(id.to_owned(), name.to_owned());
    if let Some(logo) = props.str("logo") {
        t = t.logo(MemoryLogo::brand(logo.to_owned()));
    }
    if let Some(a) = props.str("access") {
        t = t.access(a.to_owned());
    }
    if let Some(s) = props.str("scope") {
        t = t.scope(s.to_owned());
    }
    if let Some(n) = props.str("note") {
        t = t.note(n.to_owned());
    }
    if let Some(c) = props.i64("calls") {
        let calls = u64::try_from(c).map_err(|_| format!("invalid negative calls {c}"))?;
        t = t.calls(calls);
    }
    if let Some(u) = props.i64("used") {
        t = t.used(u);
    }
    if props.bool("disabled") {
        t = t.disabled(true);
    }
    Ok(t)
}

fn parse_catalog_tool(props: &Props) -> Result<MemoryCatalogTool, String> {
    if let Some(unknown) = props.keys().find(|k| !CATALOG_PROPS.contains(k)) {
        return Err(format!("unknown memory-graph catalog prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "memory-graph catalog item missing id".to_owned())?;
    let name = props
        .str("name")
        .ok_or_else(|| "memory-graph catalog item missing name".to_owned())?;
    let mut t = MemoryCatalogTool::new(id.to_owned(), name.to_owned());
    if let Some(logo) = props.str("logo") {
        t = t.logo(MemoryLogo::brand(logo.to_owned()));
    }
    if let Some(a) = props.str("access") {
        t = t.access(a.to_owned());
    }
    if let Some(s) = props.str("scope") {
        t = t.scope(s.to_owned());
    }
    if let Some(n) = props.str("note") {
        t = t.note(n.to_owned());
    }
    Ok(t)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let agent_props = props
        .object("agent")
        .ok_or_else(|| "memory-graph cell missing agent".to_owned())?;
    let agent = parse_agent(&agent_props)?;
    let width = props.f32("width").unwrap_or(760.0);

    let mut graph =
        MemoryGraph::new(SharedString::from(format!("story-{id}")), agent).width(px(width));
    if let Some(title) = props.str("title") {
        graph = graph.title(title.to_owned());
    }
    if let Some(mem_objs) = props.objects("memories") {
        let mut mems = Vec::with_capacity(mem_objs.len());
        for m in &mem_objs {
            mems.push(parse_memory(m)?);
        }
        graph = graph.memories(mems);
    }
    if let Some(tool_objs) = props.objects("tools") {
        let mut tools = Vec::with_capacity(tool_objs.len());
        for t in &tool_objs {
            tools.push(parse_tool(t)?);
        }
        graph = graph.tools(tools);
    }
    if let Some(using) = props.strings("using") {
        graph = graph.using(using.into_iter().map(str::to_owned));
    }
    if let Some(recalling) = props.strings("recalling") {
        graph = graph.recalling(recalling.into_iter().map(str::to_owned));
    }
    if props.bool("learning") {
        graph = graph.learning(true);
    }
    if let Some(cat_objs) = props.objects("catalog") {
        let mut cat = Vec::with_capacity(cat_objs.len());
        for c in &cat_objs {
            cat.push(parse_catalog_tool(c)?);
        }
        graph = graph.catalog(cat);
    }
    if let Some(now) = props.i64("now") {
        graph = graph.now(now);
    }

    graph = graph.pin(MemoryGraphPin {
        open_memory: props
            .str("openMemory")
            .map(|s| SharedString::from(s.to_owned())),
        open_tool: props
            .str("openTool")
            .map(|s| SharedString::from(s.to_owned())),
        open_more_memories: false,
        open_more_tools: false,
        open_add: false,
        freeze: pin.freeze.or(Some(Duration::ZERO)),
    });
    Ok(graph.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

const DEMO_NOW: i64 = 1_731_614_400_000;

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| Demo {
        memories: demo_memories(),
        tools: demo_tools(),
        catalog: demo_catalog(),
        live: true,
        next_file_idx: 1,
        last_event:
            "Hover or click memories, tools, or the center Atlas card to inspect, toggle, forget, or add"
                .to_owned(),
    })
    .into()
}

fn demo_memories() -> Vec<MemoryItem> {
    vec![
        MemoryItem::new("m1", "Annual plans get 20% discount")
            .source("Q4 Pricing deck")
            .tag("Pricing")
            .via("notion")
            .artifact(MemoryArtifact::new("pricing-2025.xlsx"))
            .learned(DEMO_NOW - 5 * 86_400_000)
            .used(DEMO_NOW - 3 * 3_600_000)
            .related(["m2"]),
        MemoryItem::new("m2", "Checkout requires idempotency keys")
            .source("GitHub PR #418")
            .tag("API")
            .via("github")
            .artifact(MemoryArtifact::new("checkout-spec.md"))
            .learned(DEMO_NOW - 2 * 86_400_000)
            .used(DEMO_NOW - 12 * 60_000)
            .related(["m1"]),
        MemoryItem::new("m3", "Use Inter Medium on all headings")
            .source("Design tokens")
            .tag("Design")
            .via("figma")
            .artifact(MemoryArtifact::new("riff-tokens.fig"))
            .learned(DEMO_NOW - 9 * 86_400_000)
            .used(DEMO_NOW - 86_400_000),
        MemoryItem::new("m4", "Enterprise MSA caps liability at 12mo")
            .source("Legal review")
            .tag("Legal")
            .artifact(MemoryArtifact::new("msa-template.pdf"))
            .learned(DEMO_NOW - 5 * 86_400_000),
        MemoryItem::new("m5", "Release sync every Tuesday 10am")
            .source("Team calendar")
            .tag("Ops")
            .artifact(MemoryArtifact::new("Weekly Release Sync").kind("calendar"))
            .learned(DEMO_NOW - 2 * 86_400_000),
        MemoryItem::new("m6", "EU invoices require VAT ID line")
            .source("Finance thread")
            .tag("Billing")
            .via("slack")
            .artifact(MemoryArtifact::new("Re: EU VAT rollout").kind("mail"))
            .learned(DEMO_NOW - 2 * 86_400_000),
    ]
}

fn demo_tools() -> Vec<MemoryTool> {
    vec![
        MemoryTool::brand("github", "GitHub", "github")
            .access("Read & write")
            .scope("riff-org/*")
            .calls(42)
            .used(DEMO_NOW - 12 * 60_000),
        MemoryTool::brand("notion", "Notion", "notion")
            .access("Read only")
            .scope("Product wiki")
            .calls(19)
            .used(DEMO_NOW - 3 * 3_600_000),
        MemoryTool::brand("figma", "Figma", "figma")
            .access("Read only")
            .scope("Design system")
            .calls(7)
            .used(DEMO_NOW - 86_400_000),
        MemoryTool::brand("slack", "Slack", "slack")
            .access("Post summaries")
            .scope("#launches")
            .calls(11)
            .used(DEMO_NOW - 2 * 86_400_000),
    ]
}

fn demo_catalog() -> Vec<MemoryCatalogTool> {
    vec![
        MemoryCatalogTool::brand("linear", "Linear", "linear")
            .access("Read & write")
            .scope("Engineering")
            .note("Sync launch issues and cycle status"),
        MemoryCatalogTool::brand("stripe", "Stripe", "stripe")
            .access("Read only")
            .scope("Billing")
            .note("Inspect plans, coupons, and webhooks"),
        MemoryCatalogTool::brand("vercel", "Vercel", "vercel")
            .access("Read only")
            .scope("Preview builds")
            .note("Check preview URLs and build logs"),
    ]
}

struct Demo {
    memories: Vec<MemoryItem>,
    tools: Vec<MemoryTool>,
    catalog: Vec<MemoryCatalogTool>,
    live: bool,
    next_file_idx: usize,
    last_event: String,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let w_live = cx.entity().downgrade();
        let w_rst = cx.entity().downgrade();
        let w_tm = cx.entity().downgrade();
        let w_fg = cx.entity().downgrade();
        let w_tt = cx.entity().downgrade();
        let w_at = cx.entity().downgrade();
        let w_af = cx.entity().downgrade();

        let mut graph = MemoryGraph::new(
            "mg-demo",
            MemoryAgent::new("atlas", "Atlas").subtitle("Product strategist"),
        )
        .title("Workspace memory")
        .memories(self.memories.clone())
        .tools(self.tools.clone())
        .catalog(self.catalog.clone())
        .now(DEMO_NOW)
        .width(px(760.))
        .on_toggle_memory(move |id, enabled, _, cx| {
            let mid = id.to_owned();
            let _ = w_tm.update(cx, |this, cx| {
                if let Some(m) = this.memories.iter_mut().find(|m| m.id.as_ref() == mid) {
                    m.disabled = !enabled;
                }
                this.last_event = format!(
                    "{} memory {mid}",
                    if enabled { "Enabled" } else { "Disabled" }
                );
                cx.notify();
            });
        })
        .on_forget(move |id, _, cx| {
            let mid = id.to_owned();
            let _ = w_fg.update(cx, |this, cx| {
                this.memories.retain(|m| m.id.as_ref() != mid);
                this.last_event = format!("Forgot memory {mid}");
                cx.notify();
            });
        })
        .on_toggle_tool(move |id, enabled, _, cx| {
            let tid = id.to_owned();
            let _ = w_tt.update(cx, |this, cx| {
                if let Some(t) = this.tools.iter_mut().find(|t| t.id.as_ref() == tid) {
                    t.disabled = !enabled;
                }
                this.last_event = format!(
                    "{} tool {tid}",
                    if enabled { "Enabled" } else { "Disabled" }
                );
                cx.notify();
            });
        })
        .on_add_tool(move |tool, _, cx| {
            let added = tool.clone();
            let _ = w_at.update(cx, |this, cx| {
                this.catalog.retain(|c| c.id != added.id);
                let mut mt = MemoryTool::new(added.id.clone(), added.name.clone()).calls(0);
                if let Some(logo) = added.logo.clone() {
                    mt = mt.logo(logo);
                }
                if let Some(a) = added.access.clone() {
                    mt = mt.access(a);
                }
                if let Some(s) = added.scope.clone() {
                    mt = mt.scope(s);
                }
                this.tools.push(mt);
                this.last_event = format!("Connected {}", added.name);
                cx.notify();
            });
        })
        .on_add_files(move |_, cx| {
            let _ = w_af.update(cx, |this, cx| {
                let n = this.next_file_idx;
                this.next_file_idx += 1;
                this.memories.push(
                    MemoryItem::new(
                        format!("upload-{n}"),
                        format!("Uploaded brief #{n} requirements"),
                    )
                    .source("Uploaded file")
                    .tag("Upload")
                    .artifact(MemoryArtifact::new(format!("launch-brief-{n}.md")))
                    .learned(DEMO_NOW),
                );
                this.last_event = format!("Learned launch-brief-{n}.md");
                cx.notify();
            });
        });

        if self.live {
            graph = graph.using(["github"]).recalling(["m2", "m3"]);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(760.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .text_color(theme.muted)
                            .child(self.last_event.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                Button::new("mg-demo-live")
                                    .small()
                                    .secondary()
                                    .label(if self.live {
                                        "Pause live"
                                    } else {
                                        "Simulate live"
                                    })
                                    .on_click(move |_, _, cx| {
                                        let _ = w_live.update(cx, |this, cx| {
                                            this.live = !this.live;
                                            this.last_event = if this.live {
                                                "Simulating live recall & GitHub use".to_owned()
                                            } else {
                                                "Paused live activity".to_owned()
                                            };
                                            cx.notify();
                                        });
                                    }),
                            )
                            .child(
                                Button::new("mg-demo-reset")
                                    .small()
                                    .secondary()
                                    .label("Reset")
                                    .on_click(move |_, _, cx| {
                                        let _ = w_rst.update(cx, |this, cx| {
                                            this.memories = demo_memories();
                                            this.tools = demo_tools();
                                            this.catalog = demo_catalog();
                                            this.live = true;
                                            this.next_file_idx = 1;
                                            this.last_event = "Reset memory graph".to_owned();
                                            cx.notify();
                                        });
                                    }),
                            ),
                    ),
            )
            .child(graph)
    }
}
