//! Approval Gates: story cells + interactive approval queue demo.

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use riff_ui::approval_gates::{
    ApprovalGate, ApprovalGates, ApprovalGatesPin, DiffLine, GateDecision, GateDiffFile, GateKind,
    GateStatus,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &["width", "title", "task", "live", "gates"];
const GATE_PROPS: &[&str] = &[
    "id", "agent", "kind", "at", "blocking", "action", "reason", "input", "diff", "context",
    "files", "holds", "status", "note",
];
const DIFF_PROPS: &[&str] = &["file", "lines"];
const LINE_PROPS: &[&str] = &["kind", "text"];

fn parse_kind(raw: &str) -> Result<GateKind, String> {
    match raw {
        "tool" => Ok(GateKind::Tool),
        "file" => Ok(GateKind::File),
        "agent" => Ok(GateKind::Agent),
        "message" => Ok(GateKind::Message),
        other => Err(format!("unknown approval gate kind {other:?}")),
    }
}

fn parse_status(raw: &str) -> Result<GateStatus, String> {
    match raw {
        "pending" => Ok(GateStatus::Pending),
        "approved" => Ok(GateStatus::Approved),
        "edited" => Ok(GateStatus::Edited),
        "rejected" => Ok(GateStatus::Rejected),
        other => Err(format!("unknown approval gate status {other:?}")),
    }
}

fn parse_diff_line(p: &Props) -> Result<DiffLine, String> {
    if let Some(unknown) = p.keys().find(|k| !LINE_PROPS.contains(k)) {
        return Err(format!("unknown diff line prop {unknown:?}"));
    }
    let text = p.str("text").ok_or("diff line missing text")?;
    match p.str("kind").unwrap_or("ctx") {
        "add" => Ok(DiffLine::add(text.to_owned())),
        "del" => Ok(DiffLine::del(text.to_owned())),
        "ctx" => Ok(DiffLine::ctx(text.to_owned())),
        other => Err(format!("unknown diff line kind {other:?}")),
    }
}

fn parse_diff_file(p: &Props) -> Result<GateDiffFile, String> {
    if let Some(unknown) = p.keys().find(|k| !DIFF_PROPS.contains(k)) {
        return Err(format!("unknown diff file prop {unknown:?}"));
    }
    let file = p.str("file").ok_or("diff file missing file")?;
    let lines = p
        .objects("lines")
        .map(|arr| {
            arr.iter()
                .map(parse_diff_line)
                .collect::<Result<Vec<_>, _>>()
        })
        .transpose()?
        .unwrap_or_default();
    Ok(GateDiffFile::new(file.to_owned(), lines))
}

fn parse_gate(p: &Props) -> Result<ApprovalGate, String> {
    if let Some(unknown) = p.keys().find(|k| !GATE_PROPS.contains(k)) {
        return Err(format!("unknown gate prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("gate missing id")?;
    let agent = p.str("agent").ok_or("gate missing agent")?;
    let kind = parse_kind(p.str("kind").unwrap_or("tool"))?;
    let action = p.str("action").ok_or("gate missing action")?;

    let mut gate = ApprovalGate::new(id.to_owned(), agent.to_owned(), kind, action.to_owned());
    if let Some(at) = p.str("at") {
        gate = gate.at(at.to_owned());
    }
    if p.keys().any(|k| k == "blocking") {
        gate = gate.blocking(p.bool("blocking"));
    }
    if let Some(reason) = p.str("reason") {
        gate = gate.reason(reason.to_owned());
    }
    if let Some(input) = p.str("input") {
        gate = gate.input(input.to_owned());
    }
    if let Some(diff) = p.objects("diff") {
        let parsed = diff
            .iter()
            .map(parse_diff_file)
            .collect::<Result<Vec<_>, _>>()?;
        gate = gate.diff(parsed);
    }
    if let Some(ctx) = p.strings("context") {
        gate = gate.context(ctx.into_iter().map(str::to_owned));
    }
    if let Some(files) = p.strings("files") {
        gate = gate.files(files.into_iter().map(str::to_owned));
    }
    if let Some(holds) = p.strings("holds") {
        gate = gate.holds(holds.into_iter().map(str::to_owned));
    }
    if let Some(status) = p.str("status") {
        gate = gate.status(parse_status(status)?);
    }
    if let Some(note) = p.str("note") {
        gate = gate.note(note.to_owned());
    }
    Ok(gate)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown approval-gates prop {unknown:?}"));
    }
    let gates = props
        .objects("gates")
        .map(|arr| arr.iter().map(parse_gate).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut el = ApprovalGates::new(format!("story-ag-{id}"), gates)
        .live(props.bool_or("live", true))
        .pin(ApprovalGatesPin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(w) = props.f32("width") {
        el = el.width(px(w));
    }
    if let Some(title) = props.str("title") {
        el = el.title(title.to_owned());
    }
    if let Some(task) = props.str("task") {
        el = el.task(task.to_owned());
    }

    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

fn demo_gates() -> Vec<ApprovalGate> {
    vec![
        ApprovalGate::new(
            "g1",
            "Claude",
            GateKind::File,
            "Update Pro plan monthly seat price",
        )
        .at("2m ago")
        .reason("Applies the approved Q3 rate table before syncing Stripe.")
        .diff([GateDiffFile::new(
            "src/billing/plans.ts",
            [
                DiffLine::ctx("export const PRO_PLAN = {"),
                DiffLine::del("  seatMonthlyUsd: 24,"),
                DiffLine::add("  seatMonthlyUsd: 29,"),
                DiffLine::ctx("  annualDiscount: 0.2,"),
            ],
        )])
        .context([
            "Compared current Stripe prices against Q3 rate sheet",
            "Verified enterprise grandfathered accounts are excluded",
        ])
        .files(["src/billing/plans.ts", "src/billing/stripe-sync.ts"])
        .holds(["Sync Stripe catalog", "Publish release notes"]),
        ApprovalGate::new(
            "g2",
            "Gemini",
            GateKind::Message,
            "Post rollout notice to #billing",
        )
        .at("1m ago")
        .reason("Alerts support and finance before price changes take effect.")
        .input(
            "Heads-up: Pro monthly pricing moves from $24 to $29/seat starting Monday. Existing annual contracts remain unchanged.",
        )
        .holds(["Close launch checklist"]),
        ApprovalGate::new(
            "g3",
            "Deploy bot",
            GateKind::Tool,
            "Trigger staging billing migration",
        )
        .at("just now")
        .reason("Validates invoice preview math with the new rate table.")
        .input("{\n  \"env\": \"staging\",\n  \"dryRun\": false\n}"),
        ApprovalGate::new(
            "g0",
            "Claude",
            GateKind::Tool,
            "Read current Stripe price catalog",
        )
        .at("6m ago")
        .status(GateStatus::Approved)
        .reason("Pulled 14 active prices across USD and EUR."),
    ]
}

struct ApprovalGatesDemo {
    generation: usize,
    last: String,
}

impl Render for ApprovalGatesDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let e_decide = cx.entity().downgrade();
        let e_reset = cx.entity().downgrade();
        let epoch = self.generation;

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .id("ag-demo-reset")
                    .role(Role::Button)
                    .self_start()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded(px(8.))
                    .bg(theme.subtle)
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .cursor(CursorStyle::PointingHand)
                    .on_click(move |_, _, cx| {
                        let _ = e_reset.update(cx, |this, cx| {
                            this.generation += 1;
                            this.last = "Reset approval queue".into();
                            cx.notify();
                        });
                    })
                    .child("Reset queue"),
            )
            .child(
                ApprovalGates::new(format!("ag-demo-{epoch}"), demo_gates())
                    .task("Q3 pricing rollout")
                    .width(px(600.))
                    .on_decide(move |gate_id, decision, _, cx| {
                        let msg = match decision {
                            GateDecision::Approve => format!("Approved {gate_id}"),
                            GateDecision::ApproveWithChanges(note) => {
                                format!("Approved {gate_id} with changes: {note}")
                            }
                            GateDecision::Reject => format!("Rejected {gate_id} (stopped run)"),
                        };
                        let _ = e_decide.update(cx, |this, cx| {
                            this.last = msg;
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.last.clone()),
            )
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| ApprovalGatesDemo {
        generation: 0,
        last:
            "Approve, ask for changes, reject, page cards, click back cards, or expand decided rows"
                .into(),
    })
    .into()
}
