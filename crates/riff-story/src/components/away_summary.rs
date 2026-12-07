use std::time::Duration;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::away_summary::{AwayItem, AwayItemKind, AwaySummary};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

const NOW: i64 = 1_763_038_800_000;
const SINCE: i64 = NOW - 8_040_000;

fn sample_items() -> Vec<AwayItem> {
    vec![
        AwayItem::new("a1", "Approve vendor payout", AwayItemKind::NeedsYou)
            .detail("$4,200 to Linear GmbH · due today"),
        AwayItem::new("a2", "Confirm Q4 budget shift", AwayItemKind::NeedsYou)
            .detail("Moves $8,000 from ads to cloud spend"),
        AwayItem::new("a3", "Stripe webhook sync", AwayItemKind::Failed)
            .detail("Timed out after 3 retries on EU endpoint"),
        AwayItem::new("a4", "Published release notes", AwayItemKind::Done)
            .detail("v2.14 summary posted to #releases"),
        AwayItem::new("a5", "Triaged 14 support tickets", AwayItemKind::Done)
            .detail("2 urgent routed to on-call"),
        AwayItem::new("a6", "Updated CRM deal stages", AwayItemKind::Done)
            .detail("6 opportunities synced from email"),
        AwayItem::new("a7", "Archived stale feature flags", AwayItemKind::Done)
            .detail("Removed 4 flags merged in Q3"),
        AwayItem::new("a8", "Refreshed weekly KPI digest", AwayItemKind::Done)
            .detail("Shared with leadership channel"),
    ]
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(key, "width" | "variant" | "defaultCollapsed") {
            return Err(format!("unknown away-summary prop: {key}"));
        }
    }
    let width = props.f32("width").unwrap_or(560.0);
    let variant = props.str("variant").unwrap_or("default");
    let items = match variant {
        "default" => sample_items(),
        "narrow" => sample_items().into_iter().take(4).collect(),
        "empty" => Vec::new(),
        other => return Err(format!("unknown away-summary variant: {other}")),
    };
    let default_collapsed = props.bool("defaultCollapsed");

    Ok(div()
        .w(px(width))
        .child(
            AwaySummary::new(id.to_owned(), SINCE, items)
                .now(NOW)
                .limit(5)
                .default_collapsed(default_collapsed)
                .width(px(width))
                .freeze_motion_at(pin.freeze.unwrap_or(Duration::ZERO))
                .on_action(|_, _, _| {})
                .on_dismiss(|_, _| {}),
        )
        .into_any_element())
}

struct AwayDemoView {
    items: Vec<AwayItem>,
    last: String,
}

impl Render for AwayDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this_a = cx.entity().clone();
        let this_d = cx.entity().clone();

        div()
            .w(px(560.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                AwaySummary::new("aw-demo", SINCE, self.items.clone())
                    .now(NOW)
                    .limit(5)
                    .on_action(move |item, _, cx| {
                        let id = item.id.clone();
                        let title = item.title.clone();
                        let kind = item.kind;
                        this_a.update(cx, |v, cx| {
                            if matches!(kind, AwayItemKind::NeedsYou | AwayItemKind::Failed)
                                && let Some(slot) = v.items.iter_mut().find(|i| i.id == id)
                            {
                                slot.kind = AwayItemKind::Done;
                            }
                            v.last = format!("Triggered action on \"{title}\" ({id})");
                            cx.notify();
                        });
                    })
                    .on_dismiss(move |_, cx| {
                        this_d.update(cx, |v, cx| {
                            v.last = "Collapsed summary — click the divider pill to reopen".into();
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
    cx.new(|_| AwayDemoView {
        items: sample_items(),
        last: "Click Decide / Retry to mark items done in place, Show 3 more, or Got it".into(),
    })
    .into()
}
