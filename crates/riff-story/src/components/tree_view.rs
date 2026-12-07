//! TreeView: story cells matching `stories/tree-view.json` plus a live demo.

use gpui_kit::*;
use riff_ui::button::{Button, ButtonIcon};
use riff_ui::theme::RiffTheme;
use riff_ui::tree_view::{TreeNode, TreeView, TreeViewPin};

use crate::registry::{DemoFn, Pin};
use crate::story::{PinnedState, Props};

const PROPS: &[&str] = &[
    "width",
    "items",
    "defaultExpanded",
    "defaultSelected",
    "guides",
    "emptyText",
];

const NODE_PROPS: &[&str] = &[
    "id", "label", "icon", "openIcon", "meta", "disabled", "children",
];

fn icon_path(name: &str) -> Result<ButtonIcon, String> {
    let valid = matches!(
        name,
        "folder" | "folder-open" | "file-text" | "file-code" | "lock"
    );
    if !valid {
        return Err(format!("unknown tree-view icon {name:?}"));
    }
    Ok(ButtonIcon::path(format!("icons/{name}.svg")))
}

fn parse_nodes(raws: Vec<Props>) -> Result<Vec<TreeNode>, String> {
    let mut out = Vec::with_capacity(raws.len());
    for raw in raws {
        if let Some(unknown) = raw.keys().find(|k| !NODE_PROPS.contains(k)) {
            return Err(format!("unknown node prop {unknown:?}"));
        }
        let id = raw.str("id").ok_or_else(|| "node missing id".to_owned())?;
        let label = raw.str("label").unwrap_or("");
        let mut node = if let Some(children) = raw.objects("children") {
            TreeNode::branch(id.to_owned(), label.to_owned(), parse_nodes(children)?)
        } else {
            TreeNode::leaf(id.to_owned(), label.to_owned())
        };
        if let Some(ic) = raw.str("icon") {
            node = node.icon(icon_path(ic)?);
        }
        if let Some(ic) = raw.str("openIcon") {
            node = node.open_icon(icon_path(ic)?);
        }
        if let Some(meta) = raw.str("meta") {
            node = node.meta(meta.to_owned());
        }
        if raw.bool("disabled") {
            node = node.disabled(true);
        }
        out.push(node);
    }
    Ok(out)
}

pub fn cell(id: &str, props: &Props, pin: Pin) -> Result<AnyElement, String> {
    if let Some(unknown) = props.keys().find(|key| !PROPS.contains(key)) {
        return Err(format!("unknown prop {unknown:?}"));
    }
    let raw_items = props
        .objects("items")
        .ok_or_else(|| "missing items prop".to_owned())?;
    let items = parse_nodes(raw_items)?;

    let mut tv = TreeView::new(SharedString::from(format!("story-tv-{id}")), items)
        .aria_label("Tree")
        .guides(props.bool_or("guides", true));

    if let Some(exp) = props.strings("defaultExpanded") {
        tv = tv.default_expanded(exp.into_iter().map(str::to_owned));
    }
    if let Some(sel) = props.str("defaultSelected") {
        tv = tv.default_selected(sel.to_owned());
    }
    if let Some(empty) = props.str("emptyText") {
        tv = tv.empty_text(empty.to_owned());
    }
    if let Some(w) = props.f32("width") {
        tv = tv.w(px(w));
    }
    if matches!(pin.state, Some(PinnedState::Focus)) {
        tv = tv.pin(TreeViewPin {
            focus_all: true,
            ..Default::default()
        });
    }

    Ok(tv.into_any_element())
}

pub const DEMO: Option<DemoFn> = Some(|_, cx| cx.new(|_| Demo::default()).into());

struct Demo {
    selected: Option<SharedString>,
    expanded: Vec<SharedString>,
    guides: bool,
}

impl Default for Demo {
    fn default() -> Self {
        Self {
            selected: Some("prompts/system".into()),
            expanded: vec!["prompts".into(), "evals".into()],
            guides: true,
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = RiffTheme::global(cx);
        let weak_sel = cx.entity().downgrade();
        let weak_exp = cx.entity().downgrade();
        let weak_guides = cx.entity().downgrade();
        let weak_close = cx.entity().downgrade();
        let selected_label = self
            .selected
            .as_ref()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "none".to_owned());
        let guides = self.guides;

        let items = vec![
            TreeNode::branch(
                "prompts",
                "prompts",
                vec![
                    TreeNode::leaf("prompts/system", "system.md")
                        .icon(ButtonIcon::path("icons/file-text.svg"))
                        .meta("4 KB"),
                    TreeNode::leaf("prompts/tools", "tools.md")
                        .icon(ButtonIcon::path("icons/file-text.svg"))
                        .meta("2 KB"),
                ],
            )
            .icon(ButtonIcon::path("icons/folder.svg"))
            .open_icon(ButtonIcon::path("icons/folder-open.svg")),
            TreeNode::branch(
                "evals",
                "evals",
                vec![
                    TreeNode::leaf("evals/suite", "regression.json")
                        .icon(ButtonIcon::path("icons/file-code.svg"))
                        .meta("12 KB"),
                    TreeNode::branch("evals/empty", "pending", vec![])
                        .icon(ButtonIcon::path("icons/folder.svg"))
                        .open_icon(ButtonIcon::path("icons/folder-open.svg")),
                ],
            )
            .icon(ButtonIcon::path("icons/folder.svg"))
            .open_icon(ButtonIcon::path("icons/folder-open.svg")),
            TreeNode::leaf("secrets", "secrets.env")
                .icon(ButtonIcon::path("icons/lock.svg"))
                .meta("locked")
                .disabled(true),
            TreeNode::leaf("agent", "agent.yaml")
                .icon(ButtonIcon::path("icons/file-code.svg"))
                .meta("1 KB"),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w(px(300.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("demo-tv-guides")
                            .label(if guides { "Hide guides" } else { "Show guides" })
                            .secondary()
                            .small()
                            .on_click(move |_, _, cx| {
                                let _ = weak_guides.update(cx, |this, cx| {
                                    this.guides = !this.guides;
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        Button::new("demo-tv-close")
                            .label("Collapse all")
                            .secondary()
                            .small()
                            .on_click(move |_, _, cx| {
                                let _ = weak_close.update(cx, |this, cx| {
                                    this.expanded.clear();
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .child(
                TreeView::new("demo-tree-view", items)
                    .aria_label("Workspace")
                    .guides(guides)
                    .expanded(self.expanded.clone())
                    .selected(self.selected.clone())
                    .on_expanded_change(move |ids, _, cx| {
                        let next = ids.to_vec();
                        let _ = weak_exp.update(cx, |this, cx| {
                            this.expanded = next;
                            cx.notify();
                        });
                    })
                    .on_select(move |id, _, _, cx| {
                        let picked = id.clone();
                        let _ = weak_sel.update(cx, |this, cx| {
                            this.selected = Some(picked);
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(theme.muted)
                    .child(format!("Selected: {selected_label}")),
            )
    }
}
