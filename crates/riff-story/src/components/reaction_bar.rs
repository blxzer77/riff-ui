use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px,
};
use riff_ui::reaction_bar::{ReactionBar, ReactionKey, ReactionState};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

pub const DEMO: Option<DemoFn> = Some(demo);

pub fn cell(id: &str, props: &Props, _pin: Pin) -> Result<AnyElement, String> {
    for key in props.keys() {
        if !matches!(
            key,
            "like"
                | "like_active"
                | "comment"
                | "comment_active"
                | "repost"
                | "repost_active"
                | "share"
                | "share_active"
                | "actions"
        ) {
            return Err(format!("unknown reaction-bar prop: {key}"));
        }
    }

    let mut bar = ReactionBar::new(id.to_owned()).reduce_motion(true);
    let pairs = [
        (ReactionKey::Like, "like", "like_active"),
        (ReactionKey::Comment, "comment", "comment_active"),
        (ReactionKey::Repost, "repost", "repost_active"),
        (ReactionKey::Share, "share", "share_active"),
    ];
    for (rk, count_k, active_k) in pairs {
        let count = props.i64(count_k);
        let active = props.bool(active_k);
        if count.is_some() || active {
            bar = bar.reaction(
                rk,
                ReactionState::new(count.unwrap_or(0).max(0) as u64).active(active),
            );
        }
    }

    if let Some(actions) = props.strings("actions")
        && !actions.is_empty()
    {
        let mut parsed = Vec::new();
        for a in actions {
            parsed.push(match a {
                "like" => ReactionKey::Like,
                "comment" => ReactionKey::Comment,
                "repost" => ReactionKey::Repost,
                "share" => ReactionKey::Share,
                other => return Err(format!("unknown reaction action: {other}")),
            });
        }
        bar = bar.actions(parsed);
    }

    Ok(bar.into_any_element())
}

struct ReactionDemoView {
    last: String,
}

impl Render for ReactionDemoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.global::<RiffTheme>().clone();
        let this = cx.entity().clone();
        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                ReactionBar::new("rb-demo")
                    .reaction(ReactionKey::Like, ReactionState::new(1248))
                    .reaction(ReactionKey::Comment, ReactionState::new(38))
                    .reaction(ReactionKey::Repost, ReactionState::new(14500))
                    .on_react(move |key, st, _, cx| {
                        this.update(cx, |v, cx| {
                            v.last = format!("{key:?} -> count={}, active={}", st.count, st.active);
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
    cx.new(|_| ReactionDemoView {
        last: "Click any reaction to pop, fill, and update count".into(),
    })
    .into()
}
