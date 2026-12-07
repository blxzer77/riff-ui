use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, CursorStyle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use riff_ui::diff_timeline::{
    DiffAgent, DiffEdit, DiffLine, DiffLineKind, DiffTimeline, DiffTimelinePin,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "agent", "context", "edits", "elapsed", "live", "duration", "max_rows", "width",
];
const AGENT_PROPS: &[&str] = &["id", "name"];
const EDIT_PROPS: &[&str] = &["at", "file", "added", "removed", "diff"];
const DIFF_LINE_PROPS: &[&str] = &["kind", "text"];

fn parse_diff_line(p: &Props) -> Result<DiffLine, String> {
    if let Some(unknown) = p.keys().find(|k| !DIFF_LINE_PROPS.contains(k)) {
        return Err(format!("unknown diff line prop {unknown:?}"));
    }
    let kind = match p.str("kind").ok_or("diff.kind must be a string")? {
        "add" => DiffLineKind::Add,
        "del" => DiffLineKind::Del,
        "ctx" => DiffLineKind::Ctx,
        other => return Err(format!("unknown diff.kind {other:?}")),
    };
    let text = p.str("text").ok_or("diff.text must be a string")?;
    Ok(DiffLine::new(kind, text.to_owned()))
}

fn parse_edit(p: &Props) -> Result<DiffEdit, String> {
    if let Some(unknown) = p.keys().find(|k| !EDIT_PROPS.contains(k)) {
        return Err(format!("unknown edit prop {unknown:?}"));
    }
    let at = f64::from(p.f32("at").ok_or("edit.at must be a number")?);
    let file = p.str("file").ok_or("edit.file must be a string")?;
    let added = p
        .i64("added")
        .ok_or("edit.added must be an integer")?
        .max(0) as u64;
    let removed = p
        .i64("removed")
        .ok_or("edit.removed must be an integer")?
        .max(0) as u64;
    let mut edit = DiffEdit::new(at, file.to_owned(), added, removed);
    if let Some(lines) = p.objects("diff") {
        let parsed = lines
            .iter()
            .map(parse_diff_line)
            .collect::<Result<Vec<_>, _>>()?;
        edit = edit.diff(parsed);
    }
    Ok(edit)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown diff-timeline prop {unknown:?}"));
    }

    let agent_obj = props
        .object("agent")
        .ok_or("agent must be an object with id and name")?;
    if let Some(unknown) = agent_obj.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let agent_id = agent_obj.str("id").ok_or("agent.id must be a string")?;
    let agent_name = agent_obj.str("name").ok_or("agent.name must be a string")?;
    let agent = DiffAgent::new(agent_id.to_owned(), agent_name.to_owned());

    let edits = props
        .objects("edits")
        .map(|arr| arr.iter().map(parse_edit).collect::<Result<Vec<_>, _>>())
        .transpose()?
        .unwrap_or_default();

    let mut el = DiffTimeline::new(format!("story-dtl-{id}"), agent, edits)
        .live(props.bool("live"))
        .pin(DiffTimelinePin {
            freeze: pin.freeze,
            ..Default::default()
        });

    if let Some(ctx) = props.str("context") {
        el = el.context(ctx.to_owned());
    }
    if let Some(elapsed) = props.f32("elapsed") {
        el = el.elapsed(f64::from(elapsed));
    }
    if let Some(duration) = props.f32("duration") {
        el = el.duration(f64::from(duration));
    }
    if let Some(max_rows) = props.i64("max_rows") {
        el = el.max_rows(max_rows.max(1) as usize);
    }
    if let Some(w) = props.f32("width") {
        el = el.w(px(w));
    }

    Ok(el.into_any_element())
}

struct DiffTimelineDemoView {
    live: bool,
    elapsed: Option<f64>,
    edits: Vec<DiffEdit>,
}

impl Render for DiffTimelineDemoView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_live = cx.entity().clone();
        let this_half = cx.entity().clone();
        let this_full = cx.entity().clone();

        let mut chart = DiffTimeline::new(
            "diff-timeline-demo",
            DiffAgent::new("repo-agent-214", "Repo agent"),
            self.edits.clone(),
        )
        .context("PR #214")
        .live(self.live)
        .w(px(580.));

        if let Some(t) = self.elapsed {
            chart = chart.elapsed(t);
        }

        let btn = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .px(px(10.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(theme.subtle)
                .border_1()
                .border_color(theme.border)
                .text_size(px(12.))
                .text_color(theme.ink)
                .cursor(CursorStyle::PointingHand)
                .child(label)
        };

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        btn(
                            "dtl-toggle-live",
                            if self.live {
                                "Mode: Live"
                            } else {
                                "Mode: Completed"
                            },
                        )
                        .on_click(move |_, _, cx| {
                            this_live.update(cx, |v, cx| {
                                v.live = !v.live;
                                cx.notify();
                            });
                        }),
                    )
                    .child(btn("dtl-half", "Scrub 65s").on_click(move |_, _, cx| {
                        this_half.update(cx, |v, cx| {
                            v.elapsed = Some(65.0);
                            v.live = true;
                            cx.notify();
                        });
                    }))
                    .child(btn("dtl-full", "Full run").on_click(move |_, _, cx| {
                        this_full.update(cx, |v, cx| {
                            v.elapsed = None;
                            v.live = false;
                            cx.notify();
                        });
                    })),
            )
            .child(chart)
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|_| DiffTimelineDemoView {
        live: false,
        elapsed: None,
        edits: vec![
            DiffEdit::new(12.0, "src/auth/verify.ts", 48, 14).diff([
                DiffLine::ctx("export function verifyWebhook(req: Request) {"),
                DiffLine::del("  return checkLegacyHmac(req.headers);"),
                DiffLine::add("  return verifySignatureV2(req.headers, req.body);"),
            ]),
            DiffEdit::new(34.0, "src/auth/verify.ts", 22, 6),
            DiffEdit::new(58.0, "data/webhook-fixtures.csv", 64, 8),
            DiffEdit::new(82.0, "assets/flow-diagram.svg", 0, 0),
            DiffEdit::new(106.0, "docs/webhook-migration.md", 39, 11),
        ],
    })
    .into()
}

pub const DEMO: Option<DemoFn> = Some(demo);
