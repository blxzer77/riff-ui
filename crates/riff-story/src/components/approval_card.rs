//! Approval Card: story cells + interactive demo.

use std::time::Duration;

use gpui_kit::{
    AnyElement, AppContext as _, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    TestSupportExt as _, Window, div, px,
};
use riff_ui::approval_card::{
    ApprovalActions, ApprovalCard, ApprovalCardPin, ApprovalDetail, ApprovalIcon, ApprovalRisk,
    ApprovalStatus,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const ROOT_PROPS: &[&str] = &[
    "title",
    "description",
    "risk",
    "icon",
    "details",
    "preview",
    "defaultStatus",
    "expiresIn",
    "allowAlways",
    "alwaysLabel",
    "approveLabel",
    "denyLabel",
    "editLabel",
    "shortcuts",
    "label",
    "actions",
    "canEdit",
    "width",
];
const DETAIL_PROPS: &[&str] = &["label", "value"];

fn parse_detail(raw: &Props) -> Result<ApprovalDetail, String> {
    if let Some(unknown) = raw.keys().find(|k| !DETAIL_PROPS.contains(k)) {
        return Err(format!("unknown approval detail prop: {unknown}"));
    }
    let label = raw.str("label").ok_or("detail missing label")?;
    let value = raw.str("value").ok_or("detail missing value")?;
    Ok(ApprovalDetail::new(label.to_owned(), value.to_owned()))
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !ROOT_PROPS.contains(k)) {
        return Err(format!("unknown approval-card prop: {unknown}"));
    }
    let title = props.str("title").ok_or("approval-card missing title")?;
    let width = props.f32("width").unwrap_or(480.0);

    let mut card = ApprovalCard::new(format!("story-ap-{id}"), title.to_owned())
        .width(px(width))
        .on_approve(|_, _, _| {})
        .on_deny(|_, _, _| {})
        .pin(ApprovalCardPin {
            freeze: Some(pin.freeze.unwrap_or(Duration::ZERO)),
            always_checked: None,
        });

    if let Some(desc) = props.str("description") {
        card = card.description(desc.to_owned());
    }
    if let Some(risk) = props.str("risk") {
        let parsed = match risk {
            "low" => ApprovalRisk::Low,
            "medium" => ApprovalRisk::Medium,
            "high" => ApprovalRisk::High,
            other => return Err(format!("unknown approval risk: {other}")),
        };
        card = card.risk(parsed);
    }
    if let Some(icon) = props.str("icon") {
        let parsed = match icon {
            "shield-check" => ApprovalIcon::ShieldCheck,
            "mail" => ApprovalIcon::Mail,
            "trash" => ApprovalIcon::Trash,
            "rocket" => ApprovalIcon::Rocket,
            "terminal" => ApprovalIcon::Terminal,
            "database" => ApprovalIcon::Database,
            "credit-card" => ApprovalIcon::CreditCard,
            other => return Err(format!("unknown approval icon: {other}")),
        };
        card = card.icon(parsed);
    }
    if let Some(raw_details) = props.objects("details") {
        let mut details = Vec::with_capacity(raw_details.len());
        for d in &raw_details {
            details.push(parse_detail(d)?);
        }
        card = card.details(details);
    }
    if let Some(preview) = props.str("preview") {
        card = card.preview_text(preview.to_owned());
    }
    if let Some(status) = props.str("defaultStatus") {
        let parsed = match status {
            "pending" => ApprovalStatus::Pending,
            "approved" => ApprovalStatus::Approved,
            "denied" => ApprovalStatus::Denied,
            other => return Err(format!("unknown approval status: {other}")),
        };
        card = card.default_status(parsed);
    }
    if let Some(secs) = props.i64("expiresIn") {
        card = card.expires_in(secs.max(0) as u32);
    }
    card = card.allow_always(props.bool_or("allowAlways", true));
    if let Some(lbl) = props.str("alwaysLabel") {
        card = card.always_label(lbl.to_owned());
    }
    if let Some(lbl) = props.str("approveLabel") {
        card = card.approve_label(lbl.to_owned());
    }
    if let Some(lbl) = props.str("denyLabel") {
        card = card.deny_label(lbl.to_owned());
    }
    if let Some(lbl) = props.str("editLabel") {
        card = card.edit_label(lbl.to_owned());
    }
    card = card.shortcuts(props.bool_or("shortcuts", true));
    if let Some(lbl) = props.str("label") {
        card = card.label(lbl.to_owned());
    }
    if let Some(actions) = props.str("actions") {
        let parsed = match actions {
            "tray" => ApprovalActions::Tray,
            "card" => ApprovalActions::Card,
            other => return Err(format!("unknown approval actions: {other}")),
        };
        card = card.actions(parsed);
    }
    if props.bool("canEdit") {
        card = card.on_edit(|_, _| {});
    }

    Ok(div().w(px(width)).child(card).into_any_element())
}

struct ApprovalCardDemo {
    reset_count: u64,
    busy: bool,
    actions: ApprovalActions,
    log: String,
}

impl Render for ApprovalCardDemo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let weak = cx.entity().downgrade();
        let busy = self.busy;
        let actions = self.actions;

        let make_pill = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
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
                .cursor_pointer()
                .child(label)
                .test_support()
        };

        let reset_btn = {
            let weak = weak.clone();
            make_pill("ap-demo-reset", "Reset card").on_click(move |_, _, cx| {
                _ = weak.update(cx, |this, cx| {
                    this.reset_count += 1;
                    this.busy = false;
                    this.log =
                        "Reset to pending (30s countdown active; hover to pause).".to_owned();
                    cx.notify();
                });
            })
        };

        let busy_btn = {
            let weak = weak.clone();
            make_pill(
                "ap-demo-busy",
                if busy { "Clear busy" } else { "Simulate busy" },
            )
            .on_click(move |_, _, cx| {
                _ = weak.update(cx, |this, cx| {
                    this.busy = !this.busy;
                    cx.notify();
                });
            })
        };

        let placement_btn = {
            let weak = weak.clone();
            make_pill(
                "ap-demo-actions",
                if actions == ApprovalActions::Tray {
                    "Actions: Tray"
                } else {
                    "Actions: Card"
                },
            )
            .on_click(move |_, _, cx| {
                _ = weak.update(cx, |this, cx| {
                    this.actions = if this.actions == ApprovalActions::Tray {
                        ApprovalActions::Card
                    } else {
                        ApprovalActions::Tray
                    };
                    cx.notify();
                });
            })
        };

        let weak_approve = weak.clone();
        let weak_deny = weak.clone();
        let weak_edit = weak.clone();
        let weak_expire = weak;

        div()
            .w(px(480.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(reset_btn)
                    .child(busy_btn)
                    .child(placement_btn),
            )
            .child(
                ApprovalCard::new(
                    format!("ap-demo-{}", self.reset_count),
                    "Send renewal quote to Acme Corp",
                )
                .label("Step 4 · gmail.send")
                .description("Emails 3 external recipients from your inbox")
                .icon(ApprovalIcon::Mail)
                .risk(ApprovalRisk::High)
                .preview_text("Hi Dana — attached is the signed Q4 enterprise order form.")
                .details([
                    ApprovalDetail::new("To", "dana@acme.com, billing@acme.com"),
                    ApprovalDetail::new("Subject", "Q4 enterprise order form"),
                    ApprovalDetail::new("Attachment", "acme-q4-quote.pdf (148 KB)"),
                ])
                .expires_in(30)
                .actions(actions)
                .busy(busy)
                .width(px(480.))
                .on_approve(move |always, _, cx| {
                    let msg = if always {
                        "Approved (Always allow checked)".to_owned()
                    } else {
                        "Approved once".to_owned()
                    };
                    _ = weak_approve.update(cx, |this, cx| {
                        this.log = msg;
                        cx.notify();
                    });
                })
                .on_deny(move |reason, _, cx| {
                    let msg = format!("Denied ({reason:?})");
                    _ = weak_deny.update(cx, |this, cx| {
                        this.log = msg;
                        cx.notify();
                    });
                })
                .on_edit(move |_, cx| {
                    _ = weak_edit.update(cx, |this, cx| {
                        this.log = "Edit clicked — modify arguments before approving.".to_owned();
                        cx.notify();
                    });
                })
                .on_expire(move |_, cx| {
                    _ = weak_expire.update(cx, |this, cx| {
                        this.log = "Countdown expired — auto-denied.".to_owned();
                        cx.notify();
                    });
                }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(theme.muted)
                    .child(self.log.clone()),
            )
    }
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| {
    cx.new(|_| ApprovalCardDemo {
        reset_count: 0,
        busy: false,
        actions: ApprovalActions::Tray,
        log: "Hover card to pause countdown, toggle Always allow, or use Ctrl/Cmd+Enter & Esc."
            .to_owned(),
    })
    .into()
});
