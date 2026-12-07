//! NotificationStack: story cells matching `stories/notification-stack.json` plus a live demo.

use gpui_kit::*;
use riff_ui::button::Button;
use riff_ui::notification_stack::{
    Notice, NoticeAction, NoticePattern, NotificationStack, NotificationStackPin,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &["width", "notices"];

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let raw_notices = props
        .objects("notices")
        .ok_or_else(|| "missing notices prop".to_owned())?;
    let mut notices = Vec::with_capacity(raw_notices.len());
    for raw in raw_notices {
        let nid = raw
            .str("id")
            .ok_or_else(|| "notice missing id".to_owned())?;
        let title = raw.str("title").unwrap_or("");
        let text = raw.str("text").unwrap_or("");
        let mut n = Notice::new(nid.to_owned(), title.to_owned(), text.to_owned());
        if let Some(badge) = raw.str("badge") {
            n = n.badge(badge.to_owned());
        }
        if let Some(pat) = raw.str("pattern") {
            n = match pat {
                "orbit" => n.pattern(NoticePattern::Orbit),
                "grid" => n.pattern(NoticePattern::Grid),
                "rays" => n.pattern(NoticePattern::Rays),
                other => return Err(format!("unknown pattern {other:?}")),
            };
        }
        if let Some(act) = raw.object("action") {
            let label = act.str("label").unwrap_or("");
            let mut na = NoticeAction::new(label.to_owned()).external(act.bool("external"));
            if let Some(href) = act.str("href") {
                na = na.href(href.to_owned());
            }
            n = n.action(na);
        }
        notices.push(n);
    }

    let mut stack = NotificationStack::new(SharedString::from(format!("story-ns-{id}")), notices);
    if let Some(w) = props.f32("width") {
        stack = stack.w(px(w));
    }
    if matches!(pin.state, Some(PinnedState::Hover | PinnedState::Active)) {
        stack = stack.pin(NotificationStackPin {
            close_hover: true,
            btn_hover: true,
        });
    }
    Ok(stack.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

#[derive(Default)]
struct Demo {
    generation: usize,
    dismissed: Vec<String>,
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak_d = cx.entity().downgrade();
        let weak_r = cx.entity().downgrade();
        let gen_id = self.generation;

        let notices = vec![
            Notice::new(
                "release",
                "Agent memory is live",
                "Agents can now recall workspace conventions across runs.",
            )
            .badge("Release")
            .pattern(NoticePattern::Orbit)
            .action(
                NoticeAction::new("Read changelog")
                    .href("/changelog")
                    .external(true),
            ),
            Notice::new(
                "maint",
                "Scheduled maintenance",
                "We'll be offline on Sunday from 02:00 to 03:00 UTC.",
            )
            .badge("Notice")
            .pattern(NoticePattern::Grid)
            .action(
                NoticeAction::new("View status")
                    .href("/status")
                    .external(true),
            ),
            Notice::new(
                "keys",
                "Rotate API token",
                "Your production token expires in 7 days.",
            )
            .badge("Security")
            .pattern(NoticePattern::Rays)
            .action(NoticeAction::new("Manage tokens")),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(
                NotificationStack::new(SharedString::from(format!("demo-ns-{gen_id}")), notices)
                    .w(px(360.))
                    .on_dismiss(move |notice, _, cx| {
                        let title = notice.title.to_string();
                        let _ = weak_d.update(cx, |this, cx| {
                            this.dismissed.push(title);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        Button::new("demo-ns-reset")
                            .label("Reset stack")
                            .secondary()
                            .small()
                            .on_click(move |_, _, cx| {
                                let _ = weak_r.update(cx, |this, cx| {
                                    this.generation += 1;
                                    this.dismissed.clear();
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(theme.muted)
                            .child(format!("Dismissed: {}", self.dismissed.len())),
                    ),
            )
    }
}
