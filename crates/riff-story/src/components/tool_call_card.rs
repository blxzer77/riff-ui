use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::theme::RiffTheme;
use riff_ui::tool_call_card::{
    ToolCallCard, ToolCallCardPin, ToolCallGroup, ToolCallIcon, ToolCallStatus,
};

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const CARD_PROPS: &[&str] = &[
    "kind",
    "name",
    "status",
    "summary",
    "icon",
    "args",
    "result",
    "error",
    "duration",
    "default_open",
    "open_on_error",
    "can_retry",
    "max_code_height",
    "width",
];

const GROUP_PROPS: &[&str] = &[
    "kind",
    "label",
    "running_label",
    "duration",
    "default_open",
    "cards",
    "width",
];

fn parse_status(s: &str) -> Result<ToolCallStatus, String> {
    match s {
        "running" => Ok(ToolCallStatus::Running),
        "success" => Ok(ToolCallStatus::Success),
        "error" => Ok(ToolCallStatus::Error),
        other => Err(format!("unknown tool-call status {other:?}")),
    }
}

fn parse_icon(s: &str) -> Result<ToolCallIcon, String> {
    match s {
        "wrench" => Ok(ToolCallIcon::Wrench),
        "globe" => Ok(ToolCallIcon::Globe),
        "database" => Ok(ToolCallIcon::Database),
        "search" => Ok(ToolCallIcon::Search),
        "file" => Ok(ToolCallIcon::File),
        "terminal" => Ok(ToolCallIcon::Terminal),
        "mail" => Ok(ToolCallIcon::Mail),
        other => Err(format!("unknown tool-call icon {other:?}")),
    }
}

fn build_card(
    id: String,
    props: &Props,
    pin: Pin,
    apply_width: bool,
) -> Result<ToolCallCard, String> {
    if let Some(unknown) = props.keys().find(|k| !CARD_PROPS.contains(k)) {
        return Err(format!("unknown tool-call-card prop {unknown:?}"));
    }
    let name = props.str("name").ok_or("name must be a string")?;
    let status = parse_status(props.str("status").unwrap_or("success"))?;

    let mut card = ToolCallCard::new(id, name.to_owned())
        .status(status)
        .default_open(props.bool("default_open"))
        .open_on_error(props.bool_or("open_on_error", true))
        .pin(ToolCallCardPin {
            freeze: pin.freeze.or(Some(Duration::ZERO)),
            now_ms: None,
        });

    if let Some(summary) = props.str("summary") {
        card = card.summary(summary.to_owned());
    }
    if let Some(icon) = props.str("icon") {
        card = card.icon(parse_icon(icon)?);
    }
    if let Some(args) = props.str("args") {
        card = card.args(args.to_owned());
    }
    if let Some(result) = props.str("result") {
        card = card.result(result.to_owned());
    }
    if let Some(error) = props.str("error") {
        card = card.error(error.to_owned());
    }
    if let Some(duration) = props.f32("duration") {
        card = card.duration(f64::from(duration));
    }
    if let Some(max_h) = props.f32("max_code_height") {
        card = card.max_code_height(px(max_h));
    }
    if props.bool("can_retry") {
        card = card.on_retry(|_, _| {});
    }
    if apply_width && let Some(w) = props.f32("width") {
        card = card.w(px(w));
    }

    Ok(card)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    match props.str("kind") {
        Some("group") => {
            if let Some(unknown) = props.keys().find(|k| !GROUP_PROPS.contains(k)) {
                return Err(format!("unknown tool-call-group prop {unknown:?}"));
            }
            let raw_cards = props
                .objects("cards")
                .ok_or("group cell requires cards array")?;
            let cards = raw_cards
                .iter()
                .enumerate()
                .map(|(idx, p)| build_card(format!("story-tcl-{id}-c{idx}"), p, pin, false))
                .collect::<Result<Vec<_>, _>>()?;

            let mut group = ToolCallGroup::new(format!("story-tcl-group-{id}"), cards)
                .default_open(props.bool("default_open"));
            if let Some(label) = props.str("label") {
                group = group.label(label.to_owned());
            }
            if let Some(rl) = props.str("running_label") {
                group = group.running_label(rl.to_owned());
            }
            if let Some(dur) = props.f32("duration") {
                group = group.duration(f64::from(dur));
            }
            if let Some(w) = props.f32("width") {
                group = group.w(px(w));
            }
            Ok(group.into_any_element())
        }
        None | Some("card") => {
            Ok(build_card(format!("story-tcl-{id}"), props, pin, true)?.into_any_element())
        }
        Some(other) => Err(format!("unknown kind {other:?}")),
    }
}

struct ToolCallDemoView {
    retries: usize,
    webhook_status: ToolCallStatus,
    log: String,
}

impl Render for ToolCallDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let this_retry = cx.entity().clone();

        let retry_card = ToolCallCard::new("demo-tcl-retry", "send_webhook")
            .status(self.webhook_status)
            .summary("POST /v1/hooks/stripe")
            .icon(ToolCallIcon::Globe)
            .args(
                r#"{"endpoint":"https://hooks.acme.io/stripe","event":"invoice.paid","attempt":3}"#,
            )
            .when_error(
                self.webhook_status == ToolCallStatus::Error,
                "HTTP 504 Gateway Timeout after 3 retries",
            )
            .when_result(
                self.webhook_status == ToolCallStatus::Success,
                r#"{"status":200,"delivered":true,"latency_ms":184}"#,
            )
            .duration(184.0)
            .default_open(true)
            .w(px(460.))
            .on_retry(move |_, cx| {
                this_retry.update(cx, |v, cx| {
                    v.retries += 1;
                    v.webhook_status = ToolCallStatus::Success;
                    v.log = format!("Retried webhook (#{}) -> succeeded", v.retries);
                    cx.notify();
                });
            });

        let group = ToolCallGroup::new(
            "demo-tcl-group",
            vec![
                ToolCallCard::new("demo-g1", "search_docs")
                    .icon(ToolCallIcon::Search)
                    .summary("Found 8 sections")
                    .duration(420.0)
                    .args(r#"{"query":"webhook signature verification","limit":8}"#)
                    .result(r#"{"hits":8,"top_match":"docs/webhooks.md"}"#),
                ToolCallCard::new("demo-g2", "query_invoices")
                    .icon(ToolCallIcon::Database)
                    .summary("48 rows")
                    .duration(1180.0)
                    .args(r#"{"status":"open","currency":"EUR","limit":50}"#)
                    .result(r#"{"rows":48,"total_cents":1482000}"#),
                ToolCallCard::new("demo-g3", "read_policy")
                    .icon(ToolCallIcon::File)
                    .summary("refunds.md")
                    .duration(340.0)
                    .result("Refunds under $100 are auto-approved within 14 days."),
            ],
        )
        .w(px(460.));

        div()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(retry_card)
            .child(group)
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

trait DemoCardExt {
    fn when_error(self, cond: bool, msg: &str) -> Self;
    fn when_result(self, cond: bool, res: &str) -> Self;
}

impl DemoCardExt for ToolCallCard {
    fn when_error(self, cond: bool, msg: &str) -> Self {
        if cond {
            self.error(msg.to_owned())
        } else {
            self
        }
    }

    fn when_result(self, cond: bool, res: &str) -> Self {
        if cond {
            self.result(res.to_owned())
        } else {
            self
        }
    }
}

fn demo(_window: &mut Window, cx: &mut App) -> AnyView {
    AnyView::from(cx.new(|_| ToolCallDemoView {
        retries: 0,
        webhook_status: ToolCallStatus::Error,
        log: "Click headers to expand/collapse, copy JSON sections, or click Retry.".into(),
    }))
}

pub const DEMO: Option<DemoFn> = Some(demo);
