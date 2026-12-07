//! Permission Request: story cells + interactive allow/deny/revoke demo.

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::permission_request::{
    PermissionAgent, PermissionAgentAvatar, PermissionDecision, PermissionPreviewIcon,
    PermissionPreviewItem, PermissionRequest, PermissionRisk, PermissionScope, PermissionToolIcon,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "width",
    "agent",
    "action",
    "target",
    "toolIcon",
    "risk",
    "reason",
    "preview",
    "previewTitle",
    "previewLimit",
    "scopes",
    "defaultScope",
    "duration",
    "decision",
    "now",
];
const AGENT_PROPS: &[&str] = &["name", "model", "avatar"];
const PREVIEW_PROPS: &[&str] = &["id", "label", "meta", "icon"];
const DECISION_PROPS: &[&str] = &["allow", "scope", "at", "until"];

fn parse_avatar(raw: &str) -> Result<PermissionAgentAvatar, String> {
    match raw {
        "claude" => Ok(PermissionAgentAvatar::Claude),
        "openai" => Ok(PermissionAgentAvatar::OpenAi),
        "gemini" => Ok(PermissionAgentAvatar::Gemini),
        "initials" => Ok(PermissionAgentAvatar::Initials),
        other => Err(format!("unknown agent avatar {other:?}")),
    }
}

fn parse_tool_icon(raw: &str) -> Result<PermissionToolIcon, String> {
    match raw {
        "github" => Ok(PermissionToolIcon::GitHub),
        "stripe" => Ok(PermissionToolIcon::Stripe),
        "mail" => Ok(PermissionToolIcon::Mail),
        other => Err(format!("unknown toolIcon {other:?}")),
    }
}

fn parse_risk(raw: &str) -> Result<PermissionRisk, String> {
    match raw {
        "safe" => Ok(PermissionRisk::Safe),
        "risky" => Ok(PermissionRisk::Risky),
        "destructive" => Ok(PermissionRisk::Destructive),
        other => Err(format!("unknown permission risk {other:?}")),
    }
}

fn parse_scope(raw: &str) -> Result<PermissionScope, String> {
    match raw {
        "once" => Ok(PermissionScope::Once),
        "timed" => Ok(PermissionScope::Timed),
        "always" => Ok(PermissionScope::Always),
        other => Err(format!("unknown permission scope {other:?}")),
    }
}

fn parse_preview_icon(raw: &str) -> Result<PermissionPreviewIcon, String> {
    match raw {
        "file" => Ok(PermissionPreviewIcon::File),
        "branch" => Ok(PermissionPreviewIcon::Branch),
        "mail" => Ok(PermissionPreviewIcon::Mail),
        "user" => Ok(PermissionPreviewIcon::User),
        "dollar" => Ok(PermissionPreviewIcon::Dollar),
        "dot" => Ok(PermissionPreviewIcon::Dot),
        other => Err(format!("unknown preview icon {other:?}")),
    }
}

fn parse_agent(p: &Props) -> Result<PermissionAgent, String> {
    if let Some(unknown) = p.keys().find(|k| !AGENT_PROPS.contains(k)) {
        return Err(format!("unknown agent prop {unknown:?}"));
    }
    let name = p.str("name").ok_or("agent missing name")?;
    let mut agent = PermissionAgent::new(name.to_owned());
    if let Some(model) = p.str("model") {
        agent = agent.model(model.to_owned());
    }
    if let Some(avatar) = p.str("avatar") {
        agent = agent.avatar(parse_avatar(avatar)?);
    }
    Ok(agent)
}

fn parse_preview_item(p: &Props) -> Result<PermissionPreviewItem, String> {
    if let Some(unknown) = p.keys().find(|k| !PREVIEW_PROPS.contains(k)) {
        return Err(format!("unknown preview item prop {unknown:?}"));
    }
    let id = p.str("id").ok_or("preview item missing id")?;
    let label = p.str("label").ok_or("preview item missing label")?;
    let mut item = PermissionPreviewItem::new(id.to_owned(), label.to_owned());
    if let Some(meta) = p.str("meta") {
        item = item.meta(meta.to_owned());
    }
    if let Some(icon) = p.str("icon") {
        item = item.icon(parse_preview_icon(icon)?);
    }
    Ok(item)
}

fn parse_decision(p: &Props) -> Result<PermissionDecision, String> {
    if let Some(unknown) = p.keys().find(|k| !DECISION_PROPS.contains(k)) {
        return Err(format!("unknown decision prop {unknown:?}"));
    }
    let allow = p.bool("allow");
    let scope = parse_scope(p.str("scope").unwrap_or("once"))?;
    let at = p.i64("at").ok_or("decision missing at timestamp")?;
    let until = p.i64("until");
    Ok(PermissionDecision {
        allow,
        scope,
        at,
        until,
    })
}

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown permission-request prop {unknown:?}"));
    }
    let agent_props = props
        .object("agent")
        .ok_or("permission-request missing agent")?;
    let agent = parse_agent(&agent_props)?;
    let action = props
        .str("action")
        .ok_or("permission-request missing action")?;

    let mut el = PermissionRequest::new(format!("story-pr-{id}"), agent, action.to_owned())
        // Align deterministic reference clock with host America/Los_Angeles (PST = UTC-8, 12h en-US).
        .tz_offset_mins(-480)
        .clock_24h(false);

    if let Some(w) = props.f32("width") {
        el = el.width(px(w));
    }
    if let Some(target) = props.str("target") {
        el = el.target(target.to_owned());
    }
    if let Some(ti) = props.str("toolIcon") {
        el = el.tool_icon(parse_tool_icon(ti)?);
    }
    if let Some(risk) = props.str("risk") {
        el = el.risk(parse_risk(risk)?);
    }
    if let Some(reason) = props.str("reason") {
        el = el.reason(reason.to_owned());
    }
    if let Some(preview) = props.objects("preview") {
        let items = preview
            .iter()
            .map(parse_preview_item)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.preview(items);
    }
    if let Some(title) = props.str("previewTitle") {
        el = el.preview_title(title.to_owned());
    }
    if let Some(limit) = props.i64("previewLimit") {
        if limit <= 0 {
            return Err(format!("previewLimit must be positive, got {limit}"));
        }
        el = el.preview_limit(limit as usize);
    }
    if let Some(scopes) = props.strings("scopes") {
        let parsed = scopes
            .into_iter()
            .map(parse_scope)
            .collect::<Result<Vec<_>, _>>()?;
        el = el.scopes(parsed);
    }
    if let Some(sc) = props.str("defaultScope") {
        el = el.default_scope(parse_scope(sc)?);
    }
    if let Some(dur) = props.i64("duration") {
        if dur <= 0 {
            return Err(format!("duration must be positive, got {dur}"));
        }
        el = el.duration_mins(dur as u32);
    }
    if let Some(dec_props) = props.object("decision") {
        el = el.decision(Some(parse_decision(&dec_props)?));
    }
    if let Some(now) = props.i64("now") {
        el = el.now_ms(now);
    }

    Ok(el.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct PermissionRequestDemo {
    last: String,
}

impl Render for PermissionRequestDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let e1 = cx.entity().downgrade();
        let e2 = cx.entity().downgrade();

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                PermissionRequest::new(
                    "pr-demo-risky",
                    PermissionAgent::new("Claude")
                        .model("Sonnet 4.5")
                        .avatar(PermissionAgentAvatar::Claude),
                    "push to main",
                )
                .target("acme/web")
                .tool_icon(PermissionToolIcon::GitHub)
                .risk(PermissionRisk::Risky)
                .reason("Applies the verified checkout tax fix after passing CI.")
                .preview([
                    PermissionPreviewItem::new("f1", "src/checkout/tax.ts")
                        .meta("+18 -4")
                        .icon(PermissionPreviewIcon::File),
                    PermissionPreviewItem::new("f2", "src/checkout/totals.ts")
                        .meta("+6 -2")
                        .icon(PermissionPreviewIcon::File),
                    PermissionPreviewItem::new("f3", "Branch main")
                        .meta("fast-forward")
                        .icon(PermissionPreviewIcon::Branch),
                    PermissionPreviewItem::new("f4", "tests/tax.spec.ts")
                        .meta("+24")
                        .icon(PermissionPreviewIcon::File),
                ])
                .tz_offset_mins(-480)
                .on_decision_change(move |dec, _, cx| {
                    let msg = match dec {
                        Some(d) if d.allow => format!("Allowed push to main ({:?})", d.scope),
                        Some(_) => "Denied push to main".into(),
                        None => "Reset push to main back to pending".into(),
                    };
                    let _ = e1.update(cx, |this, cx| {
                        this.last = msg;
                        cx.notify();
                    });
                }),
            )
            .child(
                PermissionRequest::new(
                    "pr-demo-destructive",
                    PermissionAgent::new("OpenAI")
                        .model("o3-mini")
                        .avatar(PermissionAgentAvatar::OpenAi),
                    "refund 12 duplicate invoices",
                )
                .target("Stripe · prod")
                .tool_icon(PermissionToolIcon::Stripe)
                .risk(PermissionRisk::Destructive)
                .reason("Reverses double-charged October renewals.")
                .preview([
                    PermissionPreviewItem::new("r1", "12 customer charges")
                        .meta("$4,320.00")
                        .icon(PermissionPreviewIcon::Dollar),
                    PermissionPreviewItem::new("r2", "Send refund receipts")
                        .meta("12 emails")
                        .icon(PermissionPreviewIcon::Mail),
                ])
                .tz_offset_mins(-480)
                .on_decision_change(move |dec, _, cx| {
                    let msg = match dec {
                        Some(d) if d.allow => format!("Allowed refunds ({:?})", d.scope),
                        Some(_) => "Denied refunds".into(),
                        None => "Reset refunds back to pending".into(),
                    };
                    let _ = e2.update(cx, |this, cx| {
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
    cx.new(|_| PermissionRequestDemo {
        last: "Switch scope, expand preview, Allow or Deny, then Revoke / Change to reopen".into(),
    })
    .into()
}
