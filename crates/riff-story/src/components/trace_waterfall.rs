//! Trace Waterfall: story cells + interactive live demo.

use std::time::Duration;

use gpui_kit::*;
use riff_ui::theme::RiffTheme;
use riff_ui::trace_waterfall::{
    TraceSpan, TraceSpanKind, TraceSpanStatus, TraceWaterfall, TraceWaterfallPin,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "title",
    "root",
    "now",
    "minRange",
    "markSlowest",
    "defaultCollapsed",
];
const SPAN_PROPS: &[&str] = &[
    "id",
    "name",
    "kind",
    "detail",
    "model",
    "start",
    "end",
    "status",
    "cost",
    "tokensIn",
    "tokensOut",
    "error",
    "input",
    "output",
    "children",
];

fn parse_span(props: &Props) -> Result<TraceSpan, String> {
    if let Some(unknown) = props.keys().find(|k| !SPAN_PROPS.contains(k)) {
        return Err(format!("unknown trace span prop {unknown:?}"));
    }
    let id = props
        .str("id")
        .ok_or_else(|| "trace span missing id".to_owned())?;
    let name = props
        .str("name")
        .ok_or_else(|| "trace span missing name".to_owned())?;
    let kind_str = props.str("kind").unwrap_or("agent");
    let kind = TraceSpanKind::from_str_id(kind_str)
        .ok_or_else(|| format!("unknown trace span kind {kind_str:?}"))?;
    let start = f64::from(props.f32("start").unwrap_or(0.0));

    let mut span = TraceSpan::new(id.to_owned(), name.to_owned(), kind, start);
    if let Some(detail) = props.str("detail") {
        span = span.detail(detail.to_owned());
    }
    if let Some(model) = props.str("model") {
        span = span.model(model.to_owned());
    }
    if let Some(end) = props.f32("end") {
        span = span.end(f64::from(end));
    }
    if let Some(status) = props.str("status") {
        let parsed = TraceSpanStatus::from_str_id(status)
            .ok_or_else(|| format!("unknown trace span status {status:?}"))?;
        span = span.status(parsed);
    }
    if let Some(cost) = props.f32("cost") {
        span = span.cost(f64::from(cost));
    }
    let tin = props.i64("tokensIn").map(|n| n.max(0) as u64);
    let tout = props.i64("tokensOut").map(|n| n.max(0) as u64);
    if tin.is_some() || tout.is_some() {
        span = span.tokens(tin.unwrap_or(0), tout.unwrap_or(0));
    }
    if let Some(err) = props.str("error") {
        span = span.error(err.to_owned());
    }
    if let Some(inp) = props.str("input") {
        span = span.input(inp.to_owned());
    }
    if let Some(out) = props.str("output") {
        span = span.output(out.to_owned());
    }
    if let Some(children) = props.objects("children") {
        let mut parsed = Vec::with_capacity(children.len());
        for child in &children {
            parsed.push(parse_span(child)?);
        }
        span = span.children(parsed);
    }
    Ok(span)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let root_props = props
        .object("root")
        .ok_or_else(|| "trace-waterfall cell missing root".to_owned())?;
    let root = parse_span(&root_props)?;
    let width = props.f32("width").unwrap_or(720.0);

    let mut el =
        TraceWaterfall::new(SharedString::from(format!("story-{id}")), root).width(px(width));
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(now) = props.f32("now") {
        el = el.now(f64::from(now));
    }
    if let Some(min_r) = props.f32("minRange") {
        el = el.min_range(f64::from(min_r));
    }
    el = el.mark_slowest(props.bool_or("markSlowest", true));
    if let Some(col) = props.strings("defaultCollapsed") {
        el = el.default_collapsed(col.into_iter().map(str::to_owned));
    }
    el = el.pin(TraceWaterfallPin {
        freeze: pin.freeze.or(Some(Duration::ZERO)),
    });
    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| Demo {
        status: "Click any span for details, fold subagents to see child marks, or use arrow keys"
            .to_owned(),
    })
    .into()
});

fn demo_trace() -> TraceSpan {
    TraceSpan::new("root", "Release planner", TraceSpanKind::Agent, 0.0)
        .end(14_200.0)
        .input("Prepare Q4 release notes and verify staging API")
        .output("Drafted release notes and flagged 1 preview timeout")
        .children([
            TraceSpan::new("research", "Researcher", TraceSpanKind::Subagent, 400.0)
                .end(6_800.0)
                .detail("2 calls")
                .children([
                    TraceSpan::new("plan-llm", "Plan queries", TraceSpanKind::Llm, 500.0)
                        .end(2_400.0)
                        .model("sonnet-4.5")
                        .cost(0.018)
                        .tokens(1_840, 420),
                    TraceSpan::new("fetch-prs", "GitHub PRs", TraceSpanKind::Tool, 2_500.0)
                        .end(6_600.0)
                        .detail("42 merged")
                        .cost(0.002),
                ]),
            TraceSpan::new(
                "synth-llm",
                "Draft release notes",
                TraceSpanKind::Llm,
                7_000.0,
            )
            .end(12_800.0)
            .model("opus-4.5")
            .cost(0.094)
            .tokens(4_210, 1_360)
            .input("Summarize 42 merged PRs into New, Improved, Fixed")
            .output("Generated structured release notes for v2.14"),
            TraceSpan::new("smoke-tool", "Staging smoke", TraceSpanKind::Tool, 12_900.0)
                .end(14_100.0)
                .detail("POST /health")
                .error("504 Gateway Timeout on preview host"),
        ])
}

struct Demo {
    status: String,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(740.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.status.clone()),
            )
            .child(
                TraceWaterfall::new("trw-demo", demo_trace())
                    .width(px(740.))
                    .on_open_change(move |id, _, cx| {
                        let msg = match id {
                            Some(sid) => format!("Inspecting span {sid}"),
                            None => "Closed span details".to_owned(),
                        };
                        let _ = weak.update(cx, |this, cx| {
                            this.status = msg;
                            cx.notify();
                        });
                    }),
            )
    }
}
