use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::root_cause_tree::{
    EvidenceBlock, GateKind, HypothesisStatus, RootCauseNode, RootCauseTree, RootCauseTreePin,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["title", "width", "can_action", "failure", "selected_id"];

const NODE_PROPS: &[&str] = &[
    "id", "title", "detail", "status", "gate", "icon", "files", "verdict", "evidence", "at_secs",
    "children",
];

const EVIDENCE_PROPS: &[&str] = &["kind", "source", "body"];

fn parse_evidence(p: &Props) -> Result<EvidenceBlock, String> {
    if let Some(unknown) = p.keys().find(|k| !EVIDENCE_PROPS.contains(k)) {
        return Err(format!("unknown evidence prop {unknown:?}"));
    }
    let kind = p.str("kind").ok_or("evidence.kind must be a string")?;
    let body = p.str("body").ok_or("evidence.body must be a string")?;
    let mut ev = EvidenceBlock::new(kind.to_owned(), body.to_owned());
    if let Some(src) = p.str("source") {
        ev = ev.source(src.to_owned());
    }
    Ok(ev)
}

fn parse_node(p: &Props) -> Result<RootCauseNode, String> {
    if let Some(unknown) = p.keys().find(|k| !NODE_PROPS.contains(k)) {
        return Err(format!("unknown node prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("node.id must be a string")?;
    let title = p.str("title").ok_or("node.title must be a string")?;
    let mut node = RootCauseNode::new(id.to_owned(), title.to_owned());

    if let Some(detail) = p.str("detail") {
        node = node.detail(detail.to_owned());
    }
    if let Some(status) = p.str("status") {
        let parsed = match status {
            "open" => HypothesisStatus::Open,
            "checking" => HypothesisStatus::Checking,
            "ruled-out" => HypothesisStatus::RuledOut,
            "confirmed" => HypothesisStatus::Confirmed,
            other => return Err(format!("unknown node.status {other:?}")),
        };
        node = node.status(parsed);
    }
    if let Some(gate) = p.str("gate") {
        let parsed = match gate {
            "or" => GateKind::Or,
            "and" => GateKind::And,
            other => return Err(format!("unknown node.gate {other:?}")),
        };
        node = node.gate(parsed);
    }
    if let Some(icon) = p.str("icon") {
        node = node.icon(icon.to_owned());
    }
    if let Some(files) = p.strings("files") {
        node = node.files(files.into_iter().map(ToOwned::to_owned));
    }
    if let Some(verdict) = p.str("verdict") {
        node = node.verdict(verdict.to_owned());
    }
    if let Some(ev) = p.object("evidence") {
        node = node.evidence(parse_evidence(&ev)?);
    }
    if let Some(secs) = p.i64("at_secs") {
        node = node.at_secs(secs.max(0) as u64);
    }
    if let Some(children) = p.objects("children") {
        let parsed = children
            .iter()
            .map(parse_node)
            .collect::<Result<Vec<_>, _>>()?;
        node = node.children(parsed);
    }
    Ok(node)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown root-cause-tree prop {unknown:?}"));
    }

    let failure_props = props.object("failure").ok_or("failure must be an object")?;
    let failure = parse_node(&failure_props)?;

    let mut rct_pin = RootCauseTreePin {
        freeze: pin.freeze,
        ..Default::default()
    };
    if let Some(sel) = props.str("selected_id") {
        rct_pin.selected_id = Some(sel.to_owned().into());
    }

    let mut el = RootCauseTree::new(format!("story-rct-{id}"), failure).pin(rct_pin);
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }
    if props.bool("can_action") {
        el = el.on_action(|_, _, _, _| {});
    }

    Ok(el.into_any_element())
}

struct TreeDemoView {
    log: String,
}

impl Render for TreeDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_sel = cx.entity().clone();
        let this_act = cx.entity().clone();

        let failure = RootCauseNode::new("fail", "Checkout 502 spike")
            .detail("18% error rate")
            .icon("alert-triangle")
            .gate(GateKind::Or)
            .files(["api/checkout/route.ts"])
            .children([
                RootCauseNode::new("tls", "Expired TLS cert")
                    .status(HypothesisStatus::RuledOut)
                    .icon("shield")
                    .files(["infra/tls/edge.pem"])
                    .at_secs(34)
                    .verdict("Edge certificate is valid for 64 more days."),
                RootCauseNode::new("pool", "DB pool exhausted")
                    .status(HypothesisStatus::Confirmed)
                    .gate(GateKind::And)
                    .icon("database")
                    .files(["api/db/pool.ts"])
                    .at_secs(92)
                    .verdict("All 40 Postgres connections saturated within 12s.")
                    .children([
                        RootCauseNode::new("idle", "Idle timeout dropped")
                            .status(HypothesisStatus::RuledOut)
                            .files(["api/db/config.ts"])
                            .at_secs(118)
                            .verdict("Idle timeout remains 30s across all replicas."),
                        RootCauseNode::new("retry", "Unbounded retry loop")
                            .status(HypothesisStatus::Confirmed)
                            .icon("git-commit-horizontal")
                            .files(["api/payments/charge.ts", "api/db/pool.ts"])
                            .at_secs(169)
                            .verdict("Recent refactor removed the retry cap on transient 503 responses.")
                            .evidence(
                                EvidenceBlock::new(
                                    "diff",
                                    "-  if (attempt > 3) throw err;\n+  return charge(ctx, attempt + 1);",
                                )
                                .source("api/payments/charge.ts:48"),
                            ),
                    ]),
                RootCauseNode::new("redis", "Redis eviction storm")
                    .status(HypothesisStatus::Open)
                    .icon("server")
                    .files(["infra/redis.conf"]),
            ]);

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                RootCauseTree::new("root-cause-tree-demo", failure)
                    .w(px(680.))
                    .on_select(move |node, _, cx| {
                        let msg = format!("Selected: {}", node.title);
                        this_sel.update(cx, |v, cx| {
                            v.log = msg;
                            cx.notify();
                        });
                    })
                    .on_action(move |node, action, _, cx| {
                        let msg = format!("{action:?} on {}", node.title);
                        this_act.update(cx, |v, cx| {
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

pub const DEMO: Option<DemoFn> = Some(|_, cx: &mut App| {
    AnyView::from(cx.new(|_| {
        TreeDemoView {
            log: "Click any node to inspect its evidence, or run Retry / Fix it on the root cause."
                .into(),
        }
    }))
});
