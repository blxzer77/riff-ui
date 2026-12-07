use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use gpui_kit::{
    Context, IntoElement, Modifiers, ParentElement as _, Render, SharedString, TestAppContext,
    Window, div, point, px,
};

use super::{TreeNode, TreeView, collect_visible, compute_indent, normalize};
use crate::init;

#[test]
fn normalize_deduplicates_ids_and_preserves_empty_branches() {
    let items = vec![
        TreeNode::branch(
            "src",
            "src",
            vec![
                TreeNode::leaf("a", "a.rs"),
                TreeNode::leaf("a", "duplicate.rs"),
                TreeNode::branch("empty", "empty", vec![]),
            ],
        ),
        TreeNode::leaf("src", "dup-root"),
    ];
    let (roots, by_id) = normalize(&items);
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].kids.as_ref().unwrap().len(), 2);
    assert!(by_id.contains_key(&SharedString::from("empty")));
    assert!(by_id[&SharedString::from("empty")].kids.is_some());

    let open: HashSet<SharedString> = ["src".into()].into_iter().collect();
    let vis = collect_visible(&roots, &open);
    assert_eq!(vis.len(), 3);
}

#[test]
fn indent_caps_at_45_percent_of_width() {
    assert_eq!(compute_indent(0, Some(200.)), 0.);
    assert_eq!(compute_indent(2, Some(200.)), 36.);
    // 10 * 18 = 180 > 0.45 * 200 = 90
    assert_eq!(compute_indent(10, Some(200.)), 90.);
}

struct Harness {
    selected_log: Rc<RefCell<Vec<String>>>,
    expanded_log: Rc<RefCell<Vec<Vec<String>>>>,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let sel = self.selected_log.clone();
        let exp = self.expanded_log.clone();
        let items = vec![
            TreeNode::branch(
                "prompts",
                "prompts",
                vec![
                    TreeNode::leaf("system", "system.md").meta("4 KB"),
                    TreeNode::leaf("tools", "tools.md").disabled(true),
                ],
            ),
            TreeNode::branch("drafts", "drafts", vec![]),
            TreeNode::leaf("agent", "agent.yaml").meta("2 KB"),
        ];
        div().child(
            TreeView::new("tv-test", items)
                .w(px(280.))
                .default_expanded(["prompts"])
                .default_selected("system")
                .on_select(move |id, _, _, _| sel.borrow_mut().push(id.to_string()))
                .on_expanded_change(move |ids, _, _| {
                    exp.borrow_mut()
                        .push(ids.iter().map(|s| s.to_string()).collect());
                })
                .aria_label("Workspace"),
        )
    }
}

#[gpui_kit::test]
fn chevron_toggles_without_selecting_and_row_click_selects_and_toggles(cx: &mut TestAppContext) {
    cx.update(init);
    let selected_log = Rc::new(RefCell::new(Vec::new()));
    let expanded_log = Rc::new(RefCell::new(Vec::new()));
    let (_, cx) = cx.add_window_view({
        let selected_log = selected_log.clone();
        let expanded_log = expanded_log.clone();
        move |_, _| Harness {
            selected_log,
            expanded_log,
        }
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // Row 0 ("prompts") chevron center is at x = 8 + 8 = 16, y = 16.
    // Clicking chevron closes "prompts" without emitting on_select.
    cx.simulate_click(point(px(16.), px(16.)), Modifiers::default());
    assert!(selected_log.borrow().is_empty());
    assert_eq!(expanded_log.borrow().last().unwrap(), &Vec::<String>::new());

    // Clicking the body of row 0 ("prompts") at x = 100, y = 16 selects AND re-opens it.
    cx.simulate_click(point(px(100.), px(16.)), Modifiers::default());
    assert_eq!(selected_log.borrow().as_slice(), &["prompts"]);
    assert_eq!(
        expanded_log.borrow().last().unwrap(),
        &vec!["prompts".to_owned()]
    );

    // Row 2 ("tools", y = 64..96) is disabled: clicking does not select.
    cx.simulate_click(point(px(100.), px(80.)), Modifiers::default());
    assert_eq!(selected_log.borrow().as_slice(), &["prompts"]);
}
