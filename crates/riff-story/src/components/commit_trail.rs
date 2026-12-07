//! Commit Trail: story cells + interactive demo.

use std::collections::BTreeMap;

use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, Context, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Window, div, px,
};
use riff_ui::commit_trail::{
    CommitEntry, CommitTrail, CommitTrailPin, default_commits, default_refs,
};
use riff_ui::theme::RiffTheme;

use crate::registry::{DemoFn, Pin};
use crate::story::Props;

const PROPS: &[&str] = &[
    "branch",
    "branches",
    "commits",
    "refs",
    "hasMore",
    "defaultOpen",
    "defaultExpanded",
    "width",
];

fn parse_commit(raw: &Props) -> Result<CommitEntry, String> {
    let id = raw
        .str("id")
        .ok_or_else(|| "commit missing string 'id'".to_owned())?;
    let hash = raw
        .str("hash")
        .ok_or_else(|| "commit missing string 'hash'".to_owned())?;
    let message = raw
        .str("message")
        .ok_or_else(|| "commit missing string 'message'".to_owned())?;
    let author = raw
        .str("author")
        .ok_or_else(|| "commit missing string 'author'".to_owned())?;
    let time = raw.str("time").unwrap_or("now");

    let mut entry = CommitEntry::new(id, hash, message, author, time)
        .agent(raw.bool("agent"))
        .pending(raw.bool("pending"));
    if let Some(co) = raw.str("coAuthor") {
        entry = entry.co_author(co);
    }
    if let Some(date) = raw.str("date") {
        entry = entry.date(date);
    }
    if let Some(kind) = raw.str("kind") {
        entry = entry.kind(kind);
    }
    if let Some(tag) = raw.str("tag") {
        entry = entry.tag(tag);
    }
    if let Some(body) = raw.str("body") {
        entry = entry.body(body);
    }
    if raw.i64("files").is_some() || raw.i64("added").is_some() || raw.i64("removed").is_some() {
        entry = entry.diff(
            raw.i64("files").unwrap_or(0).max(0) as u32,
            raw.i64("added").unwrap_or(0).max(0) as u32,
            raw.i64("removed").unwrap_or(0).max(0) as u32,
        );
    }
    if let Some(sub) = raw.objects("commits") {
        let mut children = Vec::with_capacity(sub.len());
        for c in &sub {
            children.push(parse_commit(c)?);
        }
        entry = entry.commits(children);
    }
    Ok(entry)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|k| !PROPS.contains(k)) {
        return Err(format!("unknown commit-trail prop {unknown:?}"));
    }
    let width = props.f32("width").unwrap_or(452.0);
    let commits = match props.objects("commits") {
        Some(list) => {
            let mut out = Vec::with_capacity(list.len());
            for item in &list {
                out.push(parse_commit(item)?);
            }
            out
        }
        None => default_commits(),
    };

    let mut trail = CommitTrail::new(SharedString::from(format!("story-{id}")), commits)
        .has_more(props.bool("hasMore"))
        .width(px(width));
    if let Some(branch) = props.str("branch") {
        trail = trail.branch(branch);
    }
    if let Some(branches) = props.strings("branches") {
        trail = trail.branches(branches);
    }
    if let Some(refs_obj) = props.object("refs") {
        let mut map = BTreeMap::new();
        for k in refs_obj.keys() {
            if let Some(v) = refs_obj.str(k) {
                map.insert(
                    SharedString::from(k.to_owned()),
                    SharedString::from(v.to_owned()),
                );
            }
        }
        trail = trail.refs(map);
    }
    if let Some(open_id) = props.str("defaultOpen") {
        trail = trail.default_open(open_id);
    }
    if let Some(expanded) = props.strings("defaultExpanded") {
        trail = trail.default_expanded(expanded);
    }
    if let Some(freeze) = pin.freeze {
        trail = trail.pin(CommitTrailPin {
            freeze: Some(freeze),
            ..Default::default()
        });
    }

    Ok(div().w(px(width)).child(trail).into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(demo);

struct CommitTrailDemo {
    branch: SharedString,
    last: String,
}

impl Render for CommitTrailDemo {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx).clone();
        let ent_branch = cx.entity().downgrade();
        let ent_open = cx.entity().downgrade();
        let ent_copy = cx.entity().downgrade();

        div()
            .w(px(452.))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                CommitTrail::new("cmt-demo", default_commits())
                    .branch(self.branch.clone())
                    .branches(["main", "feat/tax-fallback", "release/2.19"])
                    .refs(default_refs())
                    .has_more(true)
                    .default_expanded(["c2"])
                    .on_branch_change(move |branch, _, cx| {
                        let _ = ent_branch.update(cx, |this, cx| {
                            this.branch = branch.clone();
                            this.last = format!("Switched branch -> {branch}");
                            cx.notify();
                        });
                    })
                    .on_open_change(move |open_id, _, cx| {
                        let _ = ent_open.update(cx, |this, cx| {
                            this.last = match open_id {
                                Some(id) => format!("Expanded commit {id}"),
                                None => "Collapsed commit details".into(),
                            };
                            cx.notify();
                        });
                    })
                    .on_copy(move |hash, _, cx| {
                        let _ = ent_copy.update(cx, |this, cx| {
                            this.last = format!("Copied hash {hash}");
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
    cx.new(|_| CommitTrailDemo {
        branch: "main".into(),
        last: "Click a commit to expand details, click the merge to fold sub-commits, hover `ref` chips, or switch branches."
            .into(),
    })
    .into()
}
